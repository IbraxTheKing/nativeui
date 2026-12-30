//! Pile de pages (`WidgetKind::Stack`) avec les mouvements de macOS.
//!
//! Une page de détail entre par le bord et recouvre la précédente, qui recule
//! un peu ; une section choisie dans la barre latérale s'affiche aussitôt,
//! comme dans Réglages Système. Le balayage à deux doigts passe par
//! `trackSwipeEventWithOptions` : seuils, élan, annulation et réglage
//! « Balayer entre les pages » sont ceux du système, et la page suit les
//! doigts.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::Bool;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSAnimationContext, NSAppearanceCustomization, NSEvent, NSEventGestureAxis, NSEventPhase, NSEventSwipeTrackingOptions, NSLayoutConstraint,
    NSUserInterfaceLayoutDirection, NSView, NSWorkspace,
};

use nativeui_platform::{StackTransition, SwipeDirection, SwipePages, UiEvent, WidgetId};

use crate::util::{activate, deactivate};
use crate::workbench::Emit;

struct Page {
    view: Retained<NSView>,
    /// Début, fin, haut, bas : les deux premières portent le décalage.
    pins: Vec<Retained<NSLayoutConstraint>>,
}

/// `top` recouvre `under` : position 1 (en place) à 0 (hors du bord).
/// `under` manque quand une page se remplace elle-même.
#[derive(Clone, Copy)]
struct Motion {
    top: usize,
    under: Option<usize>,
}

pub struct PagesIvars {
    id: WidgetId,
    emit: Emit,
    pages: RefCell<Vec<Page>>,
    current: Cell<usize>,
    transition: Cell<StackTransition>,
    swipe: Cell<SwipePages>,
    motion: Cell<Option<Motion>>,
    /// Le mouvement a donné un fond à la page du dessus, à retirer ensuite.
    backed: Cell<bool>,
    /// Numéro du mouvement : la fin d'un mouvement interrompu est ignorée.
    turn: Cell<u64>,
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = PagesIvars]
    pub struct NuiPages;

    impl NuiPages {
        /// Une zone défilante laisse passer jusqu'ici le défilement
        /// horizontal dont elle n'a pas l'usage.
        #[unsafe(method(wantsScrollEventsForSwipeTrackingOnAxis:))]
        fn wants_swipe(&self, axis: NSEventGestureAxis) -> bool {
            axis == NSEventGestureAxis::Horizontal
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            if !self.track(event) {
                // SAFETY: méthode héritée, appelée avec les arguments reçus.
                let _: () = unsafe { msg_send![super(self), scrollWheel: event] };
            }
        }

        /// Le geste mené à son terme, sans pavé tactile (essais).
        #[unsafe(method(nuiSwipeForward:))]
        fn nui_swipe(&self, forward: bool) {
            self.travel(if forward { SwipeDirection::Forward } else { SwipeDirection::Back });
        }

        /// Balayage à trois doigts, si c'est lui que l'utilisateur a choisi.
        #[unsafe(method(swipeWithEvent:))]
        fn swipe(&self, event: &NSEvent) {
            let d = self.direction(event.deltaX());
            if event.deltaX() != 0.0 && self.ivars().swipe.get().target(d).is_some() {
                self.travel(d);
            } else {
                // SAFETY: méthode héritée, appelée avec les arguments reçus.
                let _: () = unsafe { msg_send![super(self), swipeWithEvent: event] };
            }
        }
    }
);

impl NuiPages {
    pub fn new(mtm: MainThreadMarker, id: WidgetId, emit: Emit) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PagesIvars {
            id,
            emit,
            pages: RefCell::default(),
            current: Cell::new(0),
            transition: Cell::default(),
            swipe: Cell::default(),
            motion: Cell::new(None),
            backed: Cell::new(false),
            turn: Cell::new(0),
        });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        let v: Retained<Self> = unsafe { msg_send![super(this), init] };
        v.setTranslatesAutoresizingMaskIntoConstraints(false);
        v.setWantsLayer(true);
        v.setClipsToBounds(true);
        v
    }

    pub fn insert(&self, index: usize, view: &NSView) {
        let iv = self.ivars();
        self.settle();
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        view.setWantsLayer(true);
        self.addSubview(view);
        let pins = activate(vec![
            view.leadingAnchor().constraintEqualToAnchor(&self.leadingAnchor()),
            view.trailingAnchor().constraintEqualToAnchor(&self.trailingAnchor()),
            view.topAnchor().constraintEqualToAnchor(&self.topAnchor()),
            view.bottomAnchor().constraintEqualToAnchor(&self.bottomAnchor()),
        ]);
        {
            let mut pages = iv.pages.borrow_mut();
            let i = index.min(pages.len());
            if !pages.is_empty() && i <= iv.current.get() {
                iv.current.set(iv.current.get() + 1);
            }
            pages.insert(i, Page { view: view.retain(), pins });
        }
        self.settle();
    }

    pub fn remove(&self, view: &NSView) {
        let iv = self.ivars();
        self.settle();
        let Some(i) = iv.pages.borrow().iter().position(|p| std::ptr::eq(&*p.view, view)) else { return };
        let page = iv.pages.borrow_mut().remove(i);
        deactivate(&page.pins);
        page.view.removeFromSuperview();
        page.view.setHidden(false);
        let n = iv.pages.borrow().len();
        if i < iv.current.get() || iv.current.get() >= n {
            iv.current.set(iv.current.get().saturating_sub(1));
        }
        self.settle();
    }

    pub fn set_transition(&self, t: StackTransition) {
        self.ivars().transition.set(t);
    }

    pub fn set_swipe(&self, s: SwipePages) {
        self.ivars().swipe.set(s);
    }

    /// Affiche la page `i` avec la transition choisie.
    pub fn show(&self, i: usize) {
        let iv = self.ivars();
        if i >= iv.pages.borrow().len() {
            return;
        }
        self.settle();
        let from = iv.current.replace(i);
        if from == i {
            return;
        }
        let (motion, end) = match iv.transition.get() {
            StackTransition::SlideForward => (Motion { top: i, under: Some(from) }, 1.0),
            StackTransition::SlideBack => (Motion { top: from, under: Some(i) }, 0.0),
            // Réglages Système, Finder, Mail : pas de mouvement.
            _ => return self.settle(),
        };
        if self.window().is_none() || reduced() {
            return self.settle();
        }
        self.begin(motion, 1.0 - end);
        self.animate(end, None);
    }

    /// Sens d'un balayage : vers la droite (`dx` positif), on revient ;
    /// l'inverse dans une langue écrite de droite à gauche.
    fn direction(&self, dx: f64) -> SwipeDirection {
        let rtl = self.userInterfaceLayoutDirection() == NSUserInterfaceLayoutDirection::RightToLeft;
        if (dx > 0.0) != rtl { SwipeDirection::Back } else { SwipeDirection::Forward }
    }

    /// Suit le geste qui commence ; `false` si l'événement n'en est pas un.
    fn track(&self, event: &NSEvent) -> bool {
        let iv = self.ivars();
        let dx = event.scrollingDeltaX();
        // Molette, défilement vertical, élan d'un défilement déjà fini.
        if event.phase() == NSEventPhase::None || dx.abs() <= event.scrollingDeltaY().abs() || !NSEvent::isSwipeTrackingFromScrollEventsEnabled() {
            return false;
        }
        let d = self.direction(dx);
        let Some(motion) = self.motion_for(d) else { return false };
        self.settle();
        let start = if d == SwipeDirection::Back { 1.0 } else { 0.0 };
        self.begin(motion, start);
        let turn = iv.turn.get();
        let me = Weak::from_retained(&self.retain());
        let handler = RcBlock::new(move |amount: f64, _phase: NSEventPhase, complete: Bool, stop: NonNull<Bool>| {
            let me = me.load().filter(|m| m.ivars().turn.get() == turn);
            let Some(me) = me else {
                // Un autre changement de page est passé devant.
                // SAFETY: AppKit donne un pointeur valide pendant l'appel du bloc.
                unsafe { stop.write(Bool::YES) };
                return;
            };
            let done = amount.abs().clamp(0.0, 1.0);
            me.set_position(if d == SwipeDirection::Back { 1.0 - done } else { done });
            if complete.as_bool() {
                me.end_swipe(d, done > 0.5);
            }
        });
        // Une seule direction par geste, sans dépasser la page voisine.
        let (min, max) = if dx > 0.0 { (0.0, 1.0) } else { (-1.0, 0.0) };
        let options = NSEventSwipeTrackingOptions::LockDirection | NSEventSwipeTrackingOptions::ClampGestureAmount;
        event.trackSwipeEventWithOptions_dampenAmountThresholdMin_max_usingHandler(options, min, max, &handler);
        true
    }

    fn motion_for(&self, d: SwipeDirection) -> Option<Motion> {
        let iv = self.ivars();
        let target = iv.swipe.get().target(d).filter(|t| *t < iv.pages.borrow().len())?;
        let current = iv.current.get();
        let other = |i: usize| (i != current).then_some(i);
        Some(match d {
            SwipeDirection::Back => Motion { top: current, under: other(target) },
            SwipeDirection::Forward => Motion { top: target, under: other(target).map(|_| current) },
        })
    }

    /// Même chemin que le geste, sans les doigts.
    fn travel(&self, d: SwipeDirection) {
        let Some(motion) = self.motion_for(d) else { return };
        self.settle();
        let end = if d == SwipeDirection::Back { 0.0 } else { 1.0 };
        self.begin(motion, 1.0 - end);
        self.animate(end, Some(d));
    }

    /// Geste terminé : la page visée devient la page courante.
    fn end_swipe(&self, d: SwipeDirection, done: bool) {
        let iv = self.ivars();
        let target = iv.swipe.get().target(d).filter(|_| done);
        if let Some(t) = target {
            iv.current.set(t);
        }
        self.settle();
        if target.is_some() {
            (iv.emit)(UiEvent::PageSwiped(iv.id, d));
        }
    }

    fn begin(&self, m: Motion, position: f64) {
        let iv = self.ivars();
        iv.turn.set(iv.turn.get() + 1);
        iv.motion.set(Some(m));
        for (i, p) in iv.pages.borrow().iter().enumerate() {
            p.view.setHidden(i != m.top && Some(i) != m.under);
            if i != m.top {
                continue;
            }
            // La page du dessus est opaque et porte une ombre.
            if let Some(l) = p.view.layer() {
                l.setZPosition(1.0);
                // Une page qui a son propre fond le garde.
                if let Some(w) = self.window().filter(|_| l.backgroundColor().is_none()) {
                    iv.backed.set(true);
                    let (l, c) = (l.clone(), w.backgroundColor());
                    self.effectiveAppearance().performAsCurrentDrawingAppearance(&RcBlock::new(move || {
                        l.setBackgroundColor(Some(&c.CGColor()));
                    }));
                }
                l.setShadowRadius(12.0);
                l.setShadowOpacity(0.22);
            }
        }
        self.set_position(position);
    }

    /// Décalages et opacité de la page du dessous pour une position.
    fn offsets(&self, position: f64) -> (f64, f64, f64) {
        let w = self.bounds().size.width;
        (w * (1.0 - position), -w * 0.25 * position, 1.0 - 0.3 * position)
    }

    fn set_position(&self, position: f64) {
        let iv = self.ivars();
        let Some(m) = iv.motion.get() else { return };
        let (top, under, alpha) = self.offsets(position);
        let pages = iv.pages.borrow();
        shift(&pages[m.top], top);
        if let Some(u) = m.under {
            shift(&pages[u], under);
            pages[u].view.setAlphaValue(alpha);
        }
    }

    fn animate(&self, to: f64, swiped: Option<SwipeDirection>) {
        let iv = self.ivars();
        let Some(m) = iv.motion.get() else { return };
        // La position de départ est mise en page avant d'animer.
        self.layoutSubtreeIfNeeded();
        let turn = iv.turn.get();
        let (top, under, alpha) = self.offsets(to);
        let pages = iv.pages.borrow();
        let mut moves: Vec<(Retained<NSLayoutConstraint>, f64)> = pages[m.top].pins[..2].iter().map(|c| (c.clone(), top)).collect();
        let fade = m.under.map(|u| {
            moves.extend(pages[u].pins[..2].iter().map(|c| (c.clone(), under)));
            pages[u].view.clone()
        });
        drop(pages);
        let changes = RcBlock::new(move |ctx: NonNull<NSAnimationContext>| {
            // SAFETY: AppKit donne un pointeur valide pendant l'appel du bloc.
            let ctx = unsafe { ctx.as_ref() };
            ctx.setDuration(0.3);
            for (c, x) in &moves {
                c.animator().setConstant(*x);
            }
            if let Some(v) = &fade {
                v.animator().setAlphaValue(alpha);
            }
        });
        let me = Weak::from_retained(&self.retain());
        let done = RcBlock::new(move || {
            let Some(me) = me.load().filter(|m| m.ivars().turn.get() == turn) else { return };
            match swiped {
                Some(d) => me.end_swipe(d, true),
                None => me.settle(),
            }
        });
        NSAnimationContext::runAnimationGroup_completionHandler(&changes, Some(&done));
    }

    /// Seule la page courante, à sa place ; interrompt un mouvement en cours.
    fn settle(&self) {
        let iv = self.ivars();
        let moving = iv.motion.take().is_some();
        let backed = iv.backed.take();
        if moving {
            iv.turn.set(iv.turn.get() + 1);
        }
        for (i, p) in iv.pages.borrow().iter().enumerate() {
            p.view.setHidden(i != iv.current.get());
            if !moving {
                continue;
            }
            // Une valeur posée par `animator` sans durée arrête l'animation.
            let (pins, view) = (p.pins[..2].to_vec(), p.view.clone());
            NSAnimationContext::runAnimationGroup(&RcBlock::new(move |ctx: NonNull<NSAnimationContext>| {
                // SAFETY: AppKit donne un pointeur valide pendant l'appel du bloc.
                unsafe { ctx.as_ref() }.setDuration(0.0);
                for c in &pins {
                    c.animator().setConstant(0.0);
                }
                view.animator().setAlphaValue(1.0);
            }));
            shift(p, 0.0);
            p.view.setAlphaValue(1.0);
            if let Some(l) = p.view.layer() {
                if backed && l.zPosition() > 0.0 {
                    l.setBackgroundColor(None);
                }
                l.setZPosition(0.0);
                l.setShadowOpacity(0.0);
            }
        }
    }
}

/// Décale une page vers la fin (positif) ou le début de la ligne.
fn shift(p: &Page, x: f64) {
    for c in &p.pins[..2] {
        c.setConstant(x);
    }
}

fn reduced() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
