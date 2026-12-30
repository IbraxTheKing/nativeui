//! Backend UIKit. Tout se passe sur le thread principal, sauf
//! [`Dispatcher::invoke`].
//!
//! Règle de réentrance : UIKit appelle parfois ses délégués pendant un appel
//! du backend (faire défiler, prendre le focus). Tant que le backend
//! travaille (`busy`), les événements attendent ; ils partent au tour de
//! boucle suivant.

mod app;
mod canvas;
mod classes;
mod glisser;
mod keys;
mod menus;
mod props;
mod rows;
mod saisie;
mod services;
mod style;
mod widgets;
mod window;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::{Rc, Weak};

use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{MainThreadMarker, Message};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSLocale, NSTimer};
use objc2_ui_kit::*;

use nativeui_platform::*;

use crate::layout::{Placed, Size, Tree, HANDLE};
pub use app::launch;
use classes::Delegate;
use widgets::{Look, Parts};

pub(crate) struct Entry {
    kind: WidgetKind,
    /// Vue insérée chez le parent, dont le cadre vient de la mise en page.
    view: Retained<UIView>,
    parts: Parts,
    look: Look,
    parent: Option<WidgetId>,
    children: Vec<WidgetId>,
    delegate: Option<Retained<Delegate>>,
    /// Fichiers glissés ou déposés.
    files: Option<Retained<glisser::Files>>,
    /// Références qu'UIKit ne retient pas (cibles, délégués).
    keep: Vec<Retained<NSObject>>,
    enabled: bool,
    context_menu: Option<Menu>,
    labelled_by: Option<WidgetId>,
    animated: bool,
    page: usize,
    transition: StackTransition,
}

pub struct UiKitBackend {
    mtm: MainThreadMarker,
    caps: Capabilities,
    entries: RefCell<HashMap<WidgetId, Entry>>,
    tree: RefCell<Tree>,
    sink: RefCell<Option<EventSink>>,
    busy: Cell<u32>,
    /// Dernier focus signalé (fenêtre, widget), et lecture déjà demandée.
    focus: Cell<Option<(WidgetId, Option<WidgetId>)>>,
    focus_asked: Cell<bool>,
    waiting: RefCell<VecDeque<UiEvent>>,
    layout_asked: Cell<bool>,
    timers: Rc<RefCell<HashMap<u64, Retained<NSTimer>>>>,
    next_timer: Cell<u64>,
    /// Fenêtres montrées, la plus récente à la fin.
    windows: RefCell<Vec<WidgetId>>,
    /// Cadre du clavier virtuel, dans le repère de l'écran.
    keyboard: Cell<CGRect>,
    /// Le clavier vient de changer : ramener le champ édité à l'écran.
    reveal: Cell<bool>,
    scheme: Cell<ColorScheme>,
    last_appearance: Cell<Option<Appearance>>,
    transitions: RefCell<Vec<(WidgetId, StackTransition)>>,
    picker: RefCell<Option<Retained<classes::Picker>>>,
    location: RefCell<Option<services::Location>>,
}

thread_local! {
    static BACKEND: RefCell<Weak<UiKitBackend>> = const { RefCell::new(Weak::new()) };
}

/// Backend en cours, depuis un délégué d'UIKit.
pub(crate) fn with<R>(f: impl FnOnce(&UiKitBackend) -> R) -> Option<R> {
    let b = BACKEND.with_borrow(Weak::upgrade)?;
    Some(f(&b))
}

/// Envoie un événement, ou le garde si le backend travaille.
pub(crate) fn emit(e: UiEvent) {
    with(|b| {
        if b.busy.get() > 0 {
            b.waiting.borrow_mut().push_back(e);
        } else {
            b.send(e);
        }
    });
}

/// Pour un délégué qui a besoin de la réponse de l'application sur-le-champ.
pub(crate) fn emit_now(e: UiEvent) {
    with(|b| b.send(e));
}

pub(crate) fn french() -> bool {
    NSLocale::preferredLanguages().firstObject().is_some_and(|l| l.to_string().starts_with("fr"))
}

/// Cette bibliothèque n'a pas de ressources traduites.
pub(crate) fn label(french: &str, english: &str) -> String {
    if self::french() { french.into() } else { english.into() }
}

/// Le backend travaille : voir l'en-tête du module.
struct Busy<'a>(&'a UiKitBackend);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        let left = self.0.busy.get() - 1;
        self.0.busy.set(left);
        if left == 0 && !self.0.waiting.borrow().is_empty() {
            DispatchQueue::main().exec_async(|| {
                with(|b| b.flush());
            });
        }
    }
}

impl UiKitBackend {
    /// À appeler dans la fonction donnée à [`launch`].
    pub fn new() -> Result<Rc<Self>, String> {
        let mtm = MainThreadMarker::new().ok_or("NativeUI doit être initialisé sur le thread principal")?;
        if app::scene().is_none() {
            return Err("aucune scène iOS : l'application doit être lancée par nativeui_mobile::launch, et son Info.plist déclarer \
                        UIApplicationSceneManifest (voir docs/architecture/ios.md)"
                .into());
        }
        app::register_fonts();
        let b = Rc::new(Self {
            mtm,
            caps: services::capabilities(mtm),
            entries: RefCell::default(),
            tree: RefCell::default(),
            sink: RefCell::default(),
            busy: Cell::new(0),
            focus: Cell::new(None),
            focus_asked: Cell::new(false),
            waiting: RefCell::default(),
            layout_asked: Cell::new(false),
            timers: Rc::default(),
            next_timer: Cell::new(1),
            windows: RefCell::default(),
            keyboard: Cell::new(CGRect::ZERO),
            reveal: Cell::new(false),
            scheme: Cell::new(ColorScheme::System),
            last_appearance: Cell::new(None),
            transitions: RefCell::default(),
            picker: RefCell::default(),
            location: RefCell::default(),
        });
        b.tree.borrow_mut().rtl = UIApplication::sharedApplication(mtm).userInterfaceLayoutDirection() == UIUserInterfaceLayoutDirection::RightToLeft;
        BACKEND.set(Rc::downgrade(&b));
        Ok(b)
    }

    fn work(&self) -> Busy<'_> {
        self.busy.set(self.busy.get() + 1);
        Busy(self)
    }

    fn send(&self, e: UiEvent) {
        let sink = self.sink.borrow().clone();
        if let Some(s) = sink {
            s(e);
        }
    }

    fn flush(&self) {
        while self.busy.get() == 0 {
            let Some(e) = self.waiting.borrow_mut().pop_front() else { return };
            self.send(e);
        }
    }

    // ── Extensions natives (`nativeui::native::uikit`) ─────────────────

    /// Vue native d'un widget.
    pub fn view(&self, id: WidgetId) -> Option<Retained<UIView>> {
        self.entries.borrow().get(&id).map(|e| e.view.clone())
    }

    /// Place une vue de l'application dans un `WidgetKind::Native`.
    pub fn embed(&self, id: WidgetId, view: &UIView) -> PlatformResult<()> {
        let host = self.view(id).ok_or("emplacement inexistant")?;
        if view.superview().is_some() {
            return Err("cette vue UIKit a déjà un parent".into());
        }
        view.setFrame(host.bounds());
        view.setAutoresizingMask(UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight);
        host.addSubview(view);
        self.invalidate();
        Ok(())
    }

    /// Le premier répondeur a pu changer : relu au tour suivant.
    pub(crate) fn focus_may_move(&self) {
        if self.focus_asked.replace(true) {
            return;
        }
        DispatchQueue::main().exec_async(|| {
            with(|b| {
                b.focus_asked.set(false);
                let found = b.entries.borrow().iter().find(|(_, e)| widgets::focus_view(e).isFirstResponder()).map(|(id, _)| *id);
                let Some(window) = b.windows.borrow().last().copied() else { return };
                if b.focus.replace(Some((window, found))) != Some((window, found)) {
                    emit(UiEvent::KeyboardFocus { window, widget: found });
                }
            });
        });
    }

    /// Fenêtre native de `id`, sinon la fenêtre au premier plan.
    pub fn window(&self, id: Option<WidgetId>) -> Option<Retained<UIWindow>> {
        let id = id.or_else(|| self.windows.borrow().last().copied())?;
        match &self.entries.borrow().get(&id)?.parts {
            Parts::Window(w) => Some(w.window.clone()),
            _ => None,
        }
    }

    /// Contrôleur au premier plan, d'où présenter un autre contrôleur.
    pub fn top_controller(&self) -> Option<Retained<UIViewController>> {
        let mut c = self.window(None)?.rootViewController()?;
        while let Some(next) = c.presentedViewController().filter(|n| !n.isBeingDismissed()) {
            c = next;
        }
        Some(c)
    }

    pub(crate) fn present_on_top(&self, c: &UIViewController) {
        if let Some(top) = self.top_controller() {
            top.presentViewController_animated_completion(c, true, None);
        }
    }

    pub(crate) fn context_menu(&self, id: WidgetId) -> Option<Menu> {
        self.entries.borrow().get(&id).and_then(|e| e.context_menu.clone())
    }

    pub(crate) fn forget_picker(&self) {
        // Appelé par le sélecteur lui-même : ne le libérer qu'après.
        let p = self.picker.borrow_mut().take();
        if let Some(p) = p {
            let _ = Retained::autorelease_ptr(p);
        }
    }

    // ── Mise en page ────────────────────────────────────────────────────

    /// Une seule mise en page par tour de boucle.
    pub(crate) fn invalidate(&self) {
        if !self.layout_asked.replace(true) {
            DispatchQueue::main().exec_async(|| {
                with(|b| b.layout_all());
            });
        }
    }

    /// La vue d'une fenêtre ou d'un dialogue a changé de taille.
    pub(crate) fn page_resized(&self, _id: WidgetId) {
        if self.busy.get() > 0 {
            self.invalidate();
        } else {
            // Sans attendre : une rotation anime ce qui est posé ici.
            self.layout_all();
        }
    }

    fn layout_all(&self) {
        if self.busy.get() > 0 {
            // Rare : UIKit a relancé la boucle pendant un appel.
            self.layout_asked.set(false);
            return self.invalidate();
        }
        let _busy = self.work();
        self.layout_asked.set(false);
        let entries = self.entries.borrow();
        let tree = self.tree.borrow();
        let measure = |id: u64, room: Size| entries.get(&WidgetId(id)).map_or(Size::default(), |e| widgets::measure(e, room));
        for (id, e) in entries.iter() {
            let size = match &e.parts {
                Parts::Window(w) if self.windows.borrow().contains(id) => w.arrange(*id, self.keyboard.get()),
                Parts::Popup(p) => {
                    p.fit(|room| tree.natural(id.0, room, &measure));
                    p.arrange()
                }
                _ => continue,
            };
            let window = match &e.parts {
                Parts::Window(w) => Some(w),
                _ => None,
            };
            let mut followed: Option<Retained<UIScrollView>> = None;
            for p in tree.layout(id.0, size, &measure).into_iter().skip(1) {
                if let Some(e) = entries.get(&WidgetId(p.id)) {
                    put(e, &p);
                    if let (Some(w), true) = (window, e.look.edge) {
                        if let Some(s) = e.view.downcast_ref::<UIScrollView>() {
                            let mut safe = w.insets();
                            if e.look.bleed {
                                safe.top = 0.0;
                            }
                            under_bars(s, &w.root(), safe);
                            followed.get_or_insert_with(|| s.retain());
                        }
                    }
                    if e.kind.is_split() {
                        self.put_handle(e, &tree, &p, &measure);
                    }
                }
            }
            if let Some(w) = window.filter(|w| w.has_tabs()) {
                w.follow(followed.as_deref());
            }
        }
        for (id, kind) in self.transitions.borrow_mut().drain(..) {
            if let Some(e) = entries.get(&id) {
                widgets::appear(&e.view, kind, tree.rtl);
            }
        }
        if self.reveal.replace(false) {
            self.reveal_focus(&entries);
        }
    }

    fn put_handle(&self, e: &Entry, tree: &Tree, p: &Placed, measure: crate::layout::Measure) {
        let Parts::Split { handle, horizontal } = &e.parts else { return };
        let middle = tree.handle_middle(p.id, Size::new(p.w, p.h), measure);
        handle.setHidden(middle.is_none());
        let Some(m) = middle else { return };
        let frame = if *horizontal {
            let m = if tree.rtl { p.w - m } else { m };
            CGRect::new(CGPoint::new(m - HANDLE / 2.0, 0.0), CGSize::new(HANDLE, p.h))
        } else {
            CGRect::new(CGPoint::new(0.0, m - HANDLE / 2.0), CGSize::new(p.w, HANDLE))
        };
        handle.setFrame(frame);
        if let Some(line) = handle.subviews().firstObject() {
            let s = frame.size;
            line.setFrame(if *horizontal {
                CGRect::new(CGPoint::new(HANDLE / 2.0, 0.0), CGSize::new(0.5, s.height))
            } else {
                CGRect::new(CGPoint::new(0.0, HANDLE / 2.0), CGSize::new(s.width, 0.5))
            });
        }
        e.view.bringSubviewToFront(handle);
    }

    /// Fait défiler jusqu'au champ que le clavier cacherait.
    fn reveal_focus(&self, entries: &HashMap<WidgetId, Entry>) {
        let Some((id, e)) = entries.iter().find(|(_, e)| widgets::focus_view(e).isFirstResponder()) else { return };
        let mut at = entries.get(id).and_then(|e| e.parent);
        while let Some(p) = at.and_then(|p| entries.get(&p)) {
            if let (WidgetKind::ScrollArea, Some(s)) = (p.kind, p.view.downcast_ref::<UIScrollView>()) {
                let r = e.view.convertRect_toView(e.view.bounds(), Some(s));
                // Un éditeur plus haut que la place : son début.
                let height = r.size.height.min(UIView::bounds(s).size.height);
                s.scrollRectToVisible_animated(CGRect::new(r.origin, CGSize::new(r.size.width, height)), true);
                return;
            }
            at = p.parent;
        }
    }

    pub(crate) fn split_dragged(&self, id: WidgetId, g: &UIPanGestureRecognizer) {
        let moved = {
            let entries = self.entries.borrow();
            let Some(e) = entries.get(&id) else { return };
            let Parts::Split { horizontal, .. } = &e.parts else { return };
            let mut tree = self.tree.borrow_mut();
            let rtl = tree.rtl;
            let Some(n) = tree.nodes.get_mut(&id.0) else { return };
            let (p, size) = (g.locationInView(Some(&e.view)), e.view.bounds().size);
            let (at, main) = if *horizontal { (if rtl { size.width - p.x } else { p.x }, size.width) } else { (p.y, size.height) };
            let first = at - HANDLE / 2.0;
            let kept = if n.keep_end { main - HANDLE - first } else { first }.clamp(0.0, (main - HANDLE).max(0.0));
            n.split = Some(kept);
            kept
        };
        self.layout_all();
        emit(UiEvent::SplitMoved(id, moved.round() as i32));
    }

    // ── Apparence ───────────────────────────────────────────────────────

    /// Thème, taille des polices ou contraste : tout se remesure.
    pub(crate) fn traits_changed(&self) {
        self.invalidate();
        let now = self.current_appearance();
        if self.last_appearance.replace(Some(now)).is_some_and(|old| old != now) {
            emit(UiEvent::Appearance(now));
        }
    }

    fn current_appearance(&self) -> Appearance {
        let traits = match self.window(None) {
            Some(w) => w.traitCollection(),
            // SAFETY: lu sur le thread principal.
            None => app::scene().map_or_else(|| unsafe { UITraitCollection::currentTraitCollection() }, |s| s.traitCollection()),
        };
        let dark = match self.scheme.get() {
            ColorScheme::Dark => true,
            ColorScheme::Light => false,
            ColorScheme::System => style::dark(&traits),
        };
        Appearance {
            dark,
            accent: style::resolve(&style::accent().resolvedColorWithTraitCollection(&traits)),
            reduced_motion: UIAccessibilityIsReduceMotionEnabled(),
            high_contrast: UIAccessibilityDarkerSystemColorsEnabled(),
        }
    }

    pub(crate) fn keyboard_moved(&self, frame: CGRect) {
        self.keyboard.set(frame);
        self.reveal.set(true);
        self.invalidate();
    }
}

/// Donne son cadre à une vue, sans toucher à son défilement ni à sa
/// transformation (d'où `bounds` et `center`, pas `frame`).
fn put(e: &Entry, p: &Placed) {
    let v = &e.view;
    let size = CGSize::new(p.w, p.h);
    let bounds = v.bounds();
    if bounds.size != size {
        v.setBounds(CGRect::new(bounds.origin, size));
    }
    let anchor = v.layer().anchorPoint();
    v.setCenter(CGPoint::new(p.x + p.w * anchor.x, p.y + p.h * anchor.y));
    if let (Some(content), Some(s)) = (p.content, v.downcast_ref::<UIScrollView>()) {
        // Sous les barres, le contenu va de `-top` à la fin, `bottom` compris.
        let i = s.contentInset();
        let end = |h: f64| (h + i.bottom - p.h).max(-i.top);
        let at_end = s.contentOffset().y >= end(s.contentSize().height) - 2.0;
        let grown = content > s.contentSize().height;
        s.setContentSize(CGSize::new(p.w, content));
        if (e.look.follow_end && at_end && grown) || (s.contentOffset().y > end(content) && !s.isTracking() && !s.isDecelerating()) {
            s.setContentOffset(CGPoint::new(0.0, end(content)));
        }
    }
    widgets::placed(e, size);
}

/// Le contenu passe sous la barre du haut et les onglets, et s'arrête à leur
/// bord en bout de course.
fn under_bars(s: &UIScrollView, root: &UIView, safe: UIEdgeInsets) {
    let at = s.convertRect_toView(UIView::bounds(s), Some(root));
    let height = root.bounds().size.height;
    let top = (safe.top - at.origin.y).max(0.0);
    let bottom = (at.origin.y + at.size.height - (height - safe.bottom)).max(0.0);
    let old = s.contentInset();
    if (old.top, old.bottom) == (top, bottom) {
        return;
    }
    let first = s.contentOffset().y <= -old.top + 0.5;
    let new = UIEdgeInsets { top, bottom, ..old };
    s.setContentInset(new);
    s.setVerticalScrollIndicatorInsets(new);
    if first {
        s.setContentOffset(CGPoint::new(0.0, -top));
    }
}

trait Kind {
    fn is_split(&self) -> bool;
}

impl Kind for WidgetKind {
    fn is_split(&self) -> bool {
        matches!(self, WidgetKind::Splitter(_))
    }
}

pub(crate) fn retain<T: Message>(v: &T) -> Retained<T> {
    v.retain()
}
