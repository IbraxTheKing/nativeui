//! Pile de pages (`WidgetKind::Stack`) avec les mouvements de GNOME.
//!
//! `GtkStack` ne montre pas deux pages au gré d'un geste, et
//! `AdwNavigationView` gère son propre historique, sans fondu entre sections.
//! Ce conteneur reprend les mouvements de la seconde : la page qui entre
//! recouvre la précédente, avec son ombre, et `AdwSwipeTracker` (seuils,
//! élan, annulation, sens de lecture : ceux de GNOME) mène la même animation
//! sous les doigts. Les sections se succèdent en fondu.

use std::cell::{Cell, RefCell};

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};
use nativeui_platform::{StackTransition, SwipeDirection, SwipePages};

/// Ce qui est à l'écran pendant un changement de page.
#[derive(Clone, PartialEq, Debug)]
enum Motion {
    /// `top` recouvre `under` : position 1 (en place) à 0 (hors du bord).
    /// `under` manque quand une page se remplace elle-même.
    Slide { top: gtk::Widget, under: Option<gtk::Widget> },
    /// `to` apparaît sur `from` : position 0 à 1.
    Fade { from: gtk::Widget, to: gtk::Widget },
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Pages {
        pub(super) pages: RefCell<Vec<gtk::Widget>>,
        pub(super) current: Cell<usize>,
        pub(super) transition: Cell<StackTransition>,
        pub(super) motion: RefCell<Option<Motion>>,
        pub(super) position: Cell<f64>,
        pub(super) animation: RefCell<Option<adw::Animation>>,
        /// Geste en cours, ou qui se termine.
        pub(super) gesture: Cell<Option<SwipeDirection>>,
        pub(super) swipe: Cell<SwipePages>,
        pub(super) tracker: RefCell<Option<adw::SwipeTracker>>,
        pub(super) on_swiped: RefCell<Option<Box<dyn Fn(SwipeDirection)>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Pages {
        const NAME: &'static str = "NuiPages";
        type Type = super::Pages;
        type ParentType = gtk::Widget;
        type Interfaces = (adw::Swipeable,);

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("nui-pages");
        }
    }

    impl ObjectImpl for Pages {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_overflow(gtk::Overflow::Hidden);
        }

        fn dispose(&self) {
            if let Some(a) = self.animation.take() {
                a.pause();
            }
            self.motion.take();
            for p in self.pages.take() {
                p.unparent();
            }
        }
    }

    impl WidgetImpl for Pages {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let mut size = (0, 0);
            for p in self.pages.borrow().iter().filter(|p| p.is_child_visible()) {
                let (min, nat, _, _) = p.measure(orientation, for_size);
                size = (size.0.max(min), size.1.max(nat));
            }
            (size.0, size.1, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            let offset = match &*self.motion.borrow() {
                Some(Motion::Slide { top, .. }) => Some((top.clone(), self.offset(width))),
                _ => None,
            };
            for p in self.pages.borrow().iter().filter(|p| p.is_child_visible()) {
                let x = offset.as_ref().filter(|(top, _)| top == p).map(|(_, x)| *x).unwrap_or(0.0);
                let t = (x != 0.0).then(|| gsk::Transform::new().translate(&graphene::Point::new(x, 0.0)));
                p.allocate(width, height, baseline, t);
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let obj = self.obj();
            let (w, h) = (obj.width() as f32, obj.height() as f32);
            let position = self.position.get();
            match &*self.motion.borrow() {
                Some(Motion::Slide { top, under }) => {
                    // La page du dessous s'arrête au bord de l'autre : celle-ci
                    // garde le vrai fond de la fenêtre, teinte comprise.
                    let x = self.offset(w as i32);
                    let rtl = obj.direction() == gtk::TextDirection::Rtl;
                    let (left, edge) = if rtl { (w + x, w + x) } else { (0.0, x) };
                    snapshot.push_clip(&graphene::Rect::new(left, 0.0, x.abs(), h));
                    if let Some(u) = under {
                        obj.snapshot_child(u, snapshot);
                    }
                    shadow(snapshot, edge, rtl, w, h, position as f32);
                    snapshot.pop();
                    obj.snapshot_child(top, snapshot);
                }
                Some(Motion::Fade { from, to }) => {
                    snapshot.push_cross_fade(position.clamp(0.0, 1.0));
                    obj.snapshot_child(from, snapshot);
                    snapshot.pop();
                    obj.snapshot_child(to, snapshot);
                    snapshot.pop();
                }
                None => {
                    if let Some(p) = self.pages.borrow().get(self.current.get()) {
                        obj.snapshot_child(p, snapshot);
                    }
                }
            }
        }
    }

    impl SwipeableImpl for Pages {
        fn distance(&self) -> f64 {
            self.obj().width().max(1) as f64
        }

        fn snap_points(&self) -> Vec<f64> {
            vec![0.0, 1.0]
        }

        fn progress(&self) -> f64 {
            self.position.get()
        }

        fn cancel_progress(&self) -> f64 {
            if self.gesture.get() == Some(SwipeDirection::Forward) { 0.0 } else { 1.0 }
        }

        fn swipe_area(&self, _direction: adw::NavigationDirection, _is_drag: bool) -> gdk::Rectangle {
            gdk::Rectangle::new(0, 0, self.obj().width(), self.obj().height())
        }
    }

    impl Pages {
        /// Décalage de la page du dessus, selon le sens de lecture.
        fn offset(&self, width: i32) -> f32 {
            let x = (width as f64 * (1.0 - self.position.get().clamp(0.0, 1.0))).round() as f32;
            if self.obj().direction() == gtk::TextDirection::Rtl { -x } else { x }
        }
    }

    /// Page du dessous assombrie, et ombre le long du bord qui la couvre.
    fn shadow(snapshot: &gtk::Snapshot, edge: f32, rtl: bool, w: f32, h: f32, position: f32) {
        const WIDTH: f32 = 28.0;
        let black = |a: f32| gdk::RGBA::new(0.0, 0.0, 0.0, a);
        snapshot.append_color(&black(0.08 * position), &graphene::Rect::new(0.0, 0.0, w, h));
        let away = if rtl { edge + WIDTH } else { edge - WIDTH };
        let stops = [gsk::ColorStop::new(0.0, black(0.14)), gsk::ColorStop::new(0.4, black(0.04)), gsk::ColorStop::new(1.0, black(0.0))];
        snapshot.append_linear_gradient(
            &graphene::Rect::new(edge.min(away), 0.0, WIDTH, h),
            &graphene::Point::new(edge, 0.0),
            &graphene::Point::new(away, 0.0),
            &stops,
        );
    }
}

glib::wrapper! {
    pub struct Pages(ObjectSubclass<imp::Pages>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, adw::Swipeable;
}

impl Pages {
    pub fn new() -> Self {
        glib::Object::new()
    }

    /// Appelé quand un geste est mené à son terme, page en place.
    pub fn connect_swiped(&self, f: impl Fn(SwipeDirection) + 'static) {
        *self.imp().on_swiped.borrow_mut() = Some(Box::new(f));
    }

    pub fn insert(&self, index: usize, page: &gtk::Widget) {
        let imp = self.imp();
        self.finish();
        page.set_parent(self);
        let mut pages = imp.pages.borrow_mut();
        let i = index.min(pages.len());
        if !pages.is_empty() && i <= imp.current.get() {
            imp.current.set(imp.current.get() + 1);
        }
        pages.insert(i, page.clone());
        page.set_child_visible(i == imp.current.get());
        drop(pages);
        self.queue_resize();
    }

    pub fn remove(&self, page: &gtk::Widget) {
        let imp = self.imp();
        self.finish();
        let Some(i) = imp.pages.borrow().iter().position(|p| p == page) else { return };
        imp.pages.borrow_mut().remove(i);
        page.unparent();
        let n = imp.pages.borrow().len();
        if i < imp.current.get() || imp.current.get() >= n {
            imp.current.set(imp.current.get().saturating_sub(1));
        }
        self.settle();
    }

    pub fn set_transition(&self, t: StackTransition) {
        self.imp().transition.set(t);
    }

    /// Affiche la page `i` avec la transition choisie.
    pub fn show(&self, i: usize) {
        let imp = self.imp();
        if i >= imp.pages.borrow().len() {
            return;
        }
        self.finish();
        let from = imp.current.replace(i);
        if from == i {
            return;
        }
        let (old, new) = {
            let p = imp.pages.borrow();
            (p[from].clone(), p[i].clone())
        };
        self.leave_focus(&old);
        let slide = |top: gtk::Widget, under| Some(Motion::Slide { top, under: Some(under) });
        let (motion, start, end) = match imp.transition.get() {
            _ if !self.is_mapped() || !self.settings().is_gtk_enable_animations() => (None, 0.0, 0.0),
            StackTransition::None => (None, 0.0, 0.0),
            StackTransition::SlideForward => (slide(new, old), 0.0, 1.0),
            StackTransition::SlideBack => (slide(old, new), 1.0, 0.0),
            _ => (Some(Motion::Fade { from: old, to: new }), 0.0, 1.0),
        };
        if motion.is_none() {
            return self.settle();
        }
        self.begin(motion, start);
        self.animate(end, 0.0);
    }

    /// Pages atteintes par le geste.
    pub fn set_swipe(&self, s: SwipePages) {
        let imp = self.imp();
        imp.swipe.set(s);
        if imp.tracker.borrow().is_none() && s != SwipePages::default() {
            self.install_tracker();
        }
        // Un geste en cours va à son terme avec les pages qu'il montre.
        if imp.gesture.get().is_none() {
            if let Some(t) = &*imp.tracker.borrow() {
                t.set_enabled(s != SwipePages::default());
            }
        }
    }

    fn install_tracker(&self) {
        let t = adw::SwipeTracker::new(self);
        // Position 1 : la page du dessus en place. La faire partir vers la
        // droite (retour) fait descendre la position.
        t.set_reversed(self.direction() == gtk::TextDirection::Rtl);
        t.set_allow_mouse_drag(false);
        // Boutons « précédent » et « suivant » d'une souris.
        for (button, d) in [(8, SwipeDirection::Back), (9, SwipeDirection::Forward)] {
            let g = gtk::GestureClick::new();
            g.set_button(button);
            let weak = self.downgrade();
            g.connect_pressed(move |g, _, _, _| {
                g.set_state(gtk::EventSequenceState::Claimed);
                let weak = weak.clone();
                // Après l'événement : GTK suit encore les widgets pressés.
                crate::more::later(move || {
                    if let Some(me) = weak.upgrade() {
                        me.travel(d);
                    }
                });
            });
            self.add_controller(g);
        }
        let weak = self.downgrade();
        t.connect_prepare(move |_, d| {
            let Some(me) = weak.upgrade() else { return };
            me.prepare(match d {
                adw::NavigationDirection::Back => SwipeDirection::Back,
                _ => SwipeDirection::Forward,
            });
        });
        let weak = self.downgrade();
        t.connect_update_swipe(move |_, p| {
            let Some(me) = weak.upgrade() else { return };
            if me.imp().gesture.get().is_some() {
                me.set_position(p);
            }
        });
        let weak = self.downgrade();
        t.connect_end_swipe(move |_, velocity, to| {
            let Some(me) = weak.upgrade() else { return };
            if me.imp().gesture.get().is_some() {
                me.animate(to, velocity);
            }
        });
        *self.imp().tracker.borrow_mut() = Some(t);
        self.connect_direction_changed(|me, _| {
            if let Some(t) = &*me.imp().tracker.borrow() {
                t.set_reversed(me.direction() == gtk::TextDirection::Rtl);
            }
        });
    }

    /// Le geste part dans ce sens : les deux pages en présence.
    fn prepare(&self, d: SwipeDirection) {
        let imp = self.imp();
        self.finish();
        let Some(target) = imp.swipe.get().target(d) else { return };
        let (Some(page), Some(other)) = ({
            let p = imp.pages.borrow();
            (p.get(imp.current.get()).cloned(), p.get(target).cloned())
        }) else {
            return;
        };
        let same = page == other;
        let motion = match d {
            SwipeDirection::Back => Motion::Slide { top: page, under: (!same).then_some(other) },
            // La même page ne peut pas se couvrir elle-même : elle entre
            // seule, sur un fond vide.
            SwipeDirection::Forward if same => Motion::Slide { top: page, under: None },
            SwipeDirection::Forward => Motion::Slide { top: other, under: Some(page) },
        };
        imp.gesture.set(Some(d));
        self.begin(Some(motion), if d == SwipeDirection::Back { 1.0 } else { 0.0 });
    }

    /// Même chemin que le geste, sans les doigts.
    fn travel(&self, d: SwipeDirection) {
        self.prepare(d);
        if self.imp().gesture.get().is_some() {
            self.animate(if d == SwipeDirection::Back { 0.0 } else { 1.0 }, 0.0);
        }
    }

    fn begin(&self, motion: Option<Motion>, position: f64) {
        let imp = self.imp();
        imp.position.set(position);
        *imp.motion.borrow_mut() = motion;
        for p in imp.pages.borrow().iter() {
            p.set_child_visible(self.shown(p));
        }
        self.queue_resize();
    }

    /// La page fait partie de ce qui est montré.
    fn shown(&self, p: &gtk::Widget) -> bool {
        let imp = self.imp();
        let r = match &*imp.motion.borrow() {
            Some(Motion::Slide { top, under }) => top == p || under.as_ref() == Some(p),
            Some(Motion::Fade { from, to }) => from == p || to == p,
            None => imp.pages.borrow().get(imp.current.get()) == Some(p),
        };
        r
    }

    fn set_position(&self, p: f64) {
        let imp = self.imp();
        imp.position.set(p);
        if matches!(*imp.motion.borrow(), Some(Motion::Slide { .. })) {
            self.queue_allocate();
        }
        self.queue_draw();
    }

    fn animate(&self, to: f64, velocity: f64) {
        let imp = self.imp();
        let weak = self.downgrade();
        let target = adw::CallbackAnimationTarget::new(move |p| {
            if let Some(me) = weak.upgrade() {
                me.set_position(p);
            }
        });
        let a: adw::Animation = if matches!(*imp.motion.borrow(), Some(Motion::Fade { .. })) {
            adw::TimedAnimation::new(self, imp.position.get(), to, 200, target).upcast()
        } else {
            // Ressort d'`AdwNavigationView`.
            let s = adw::SpringAnimation::new(self, imp.position.get(), to, adw::SpringParams::new(1.0, 0.5, 500.0), target);
            s.set_clamp(true);
            s.set_epsilon(0.01);
            s.set_initial_velocity(velocity);
            s.upcast()
        };
        let weak = self.downgrade();
        a.connect_done(move |_| {
            if let Some(me) = weak.upgrade() {
                me.finish();
            }
        });
        *imp.animation.borrow_mut() = Some(a.clone());
        a.play();
    }

    /// Termine tout de suite le mouvement en cours ; annonce le geste s'il
    /// est allé au bout.
    fn finish(&self) {
        let imp = self.imp();
        let playing = imp.animation.take();
        let end = playing.as_ref().map(|a| match a.downcast_ref::<adw::SpringAnimation>() {
            Some(s) => s.value_to(),
            None => 1.0,
        });
        if let Some(a) = playing {
            a.pause();
        }
        let done = imp.gesture.take().filter(|d| match d {
            SwipeDirection::Back => end == Some(0.0),
            SwipeDirection::Forward => end == Some(1.0),
        });
        if imp.motion.borrow().is_none() {
            return;
        }
        if let Some(i) = done.and_then(|d| imp.swipe.get().target(d)) {
            let old = imp.pages.borrow().get(imp.current.get()).cloned();
            imp.current.set(i);
            if let Some(o) = old {
                self.leave_focus(&o);
            }
        }
        self.settle();
        if let Some(d) = done {
            if let Some(f) = &*imp.on_swiped.borrow() {
                f(d);
            }
        }
    }

    /// Une page qui s'en va ne garde pas le clavier.
    fn leave_focus(&self, page: &gtk::Widget) {
        if let Some(root) = self.root() {
            if root.focus().is_some_and(|f| f.is_ancestor(page)) {
                root.set_focus(gtk::Widget::NONE);
            }
        }
    }

    /// Seule la page courante, à sa place.
    fn settle(&self) {
        let imp = self.imp();
        imp.motion.take();
        for p in imp.pages.borrow().iter() {
            p.set_child_visible(self.shown(p));
        }
        self.queue_resize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    fn wait(until: impl Fn() -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(5);
        while !until() && Instant::now() < end {
            glib::MainContext::default().iteration(false);
            std::thread::sleep(Duration::from_millis(2));
        }
        until()
    }

    /// Un seul test : GTK ne s'utilise que depuis le fil qui l'a initialisé.
    /// Demande un affichage (`xvfb-run` en CI), rien sinon.
    #[test]
    fn gestures_and_transitions() {
        if gtk::init().is_err() || adw::init().is_err() {
            eprintln!("pas d'affichage : test ignoré");
            return;
        }
        let p = Pages::new();
        let pages: Vec<gtk::Widget> = (0..3).map(|i| gtk::Label::new(Some(&i.to_string())).upcast()).collect();
        for (i, w) in pages.iter().enumerate() {
            p.insert(i, w);
        }
        let win = gtk::Window::builder().default_width(400).default_height(300).child(&p).build();
        win.present();
        assert!(wait(|| p.is_mapped() && p.width() > 0));
        let swiped = Rc::new(RefCell::new(Vec::new()));
        let seen = swiped.clone();
        p.connect_swiped(move |d| seen.borrow_mut().push(d));
        let visible = || pages.iter().map(|w| w.is_child_visible()).collect::<Vec<_>>();
        let still = || p.imp().motion.borrow().is_none();

        // Section, puis page de détail : la page courante reste seule.
        p.show(1);
        assert!(wait(still));
        assert_eq!(visible(), [false, true, false]);
        p.set_transition(StackTransition::SlideForward);
        p.show(2);
        assert_eq!(visible(), [false, true, true], "la page quittée reste dessous");
        assert!(wait(still));
        assert_eq!(visible(), [false, false, true]);

        // Aucun geste possible tant qu'aucune page n'est annoncée.
        assert!(p.imp().tracker.borrow().is_none());
        p.set_swipe(SwipePages { back: Some(1), forward: None });
        let tracker = p.imp().tracker.borrow().clone().unwrap();
        assert!(tracker.is_enabled());
        let prepare = |d: adw::NavigationDirection| tracker.emit_by_name::<()>("prepare", &[&d]);
        let update = |x: f64| tracker.emit_by_name::<()>("update-swipe", &[&x]);
        let end = |to: f64| tracker.emit_by_name::<()>("end-swipe", &[&0.0f64, &to]);

        // Rien de ce côté.
        prepare(adw::NavigationDirection::Forward);
        assert!(still());

        // Annulé : on reste, sans rien annoncer.
        prepare(adw::NavigationDirection::Back);
        update(0.7);
        assert_eq!(visible(), [false, true, true]);
        end(1.0);
        assert!(wait(still));
        assert_eq!((visible(), swiped.borrow().len()), (vec![false, false, true], 0));

        // Mené à son terme.
        prepare(adw::NavigationDirection::Back);
        update(0.3);
        end(0.0);
        assert!(wait(still));
        assert_eq!(visible(), [false, true, false]);
        assert_eq!(*swiped.borrow(), [SwipeDirection::Back]);
        // L'application répond en redonnant la même page : aucun mouvement.
        p.show(1);
        assert!(still());

        // Et retour en avant.
        p.set_swipe(SwipePages { back: None, forward: Some(2) });
        prepare(adw::NavigationDirection::Forward);
        update(0.6);
        end(1.0);
        assert!(wait(still));
        assert_eq!(visible(), [false, false, true]);
        assert_eq!(*swiped.borrow(), [SwipeDirection::Back, SwipeDirection::Forward]);

        // Une page de détail qui en remplace une autre : même widget.
        p.set_swipe(SwipePages { back: Some(2), forward: None });
        prepare(adw::NavigationDirection::Back);
        end(0.0);
        assert!(wait(|| swiped.borrow().len() == 3 && still()));
        assert_eq!(visible(), [false, false, true]);

        // Retrait d'une page pendant un mouvement.
        p.show(0);
        p.remove(&pages[1]);
        assert!(still());
        assert!(pages[0].is_child_visible());
        p.set_swipe(SwipePages::default());
        assert!(!tracker.is_enabled());
        win.destroy();
    }
}
