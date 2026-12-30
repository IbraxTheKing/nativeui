//! Widgets d'atelier AppKit : volets scindés (`NSSplitView`, séparateur
//! fin comme Xcode) et onglets de documents (`NSTabView` sans onglets, sous
//! une barre d'onglets faite de boutons « recessed » avec bouton ×).
//!
//! La barre d'onglets native de macOS appartient aux **fenêtres**
//! (`NSWindowTabGroup`) ; un éditeur à onglets dans une fenêtre (Xcode, Nova)
//! dessine sa propre barre : on en reprend la forme avec des contrôles
//! standard.

use std::cell::Cell;

use objc2::rc::{Retained, Weak};
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::*;
use objc2_foundation::{NSSize, NSString};

use nativeui_platform::{Orientation, SplitPane, TabItem, UiEvent, WidgetId};

use crate::classes::Target;
use crate::util::{ns, symbol, Observer};

pub(crate) type Emit = std::rc::Rc<dyn Fn(UiEvent)>;

// ── Volets ──────────────────────────────────────────────────────────────

pub(crate) struct SplitIvars {
    /// Volet qui garde sa taille quand la fenêtre change.
    keep: Cell<SplitPane>,
    /// Taille demandée, pas encore applicable : vue sans taille, volet absent
    /// ou masqué. `NSSplitView` l'oublierait.
    pending: Cell<Option<i32>>,
    /// Essais restants, et essai déjà prévu ou en cours.
    tries: Cell<u8>,
    busy: Cell<bool>,
}

/// Tours de boucle laissés à la mise en page pour respecter la taille.
const TRIES: u8 = 10;

define_class!(
    /// `NSSplitView` qui place sa poignée dès que c'est possible.
    #[unsafe(super = NSSplitView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = SplitIvars]
    pub(crate) struct SplitView;

    impl SplitView {
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.place_later(true);
        }

        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let _: () = unsafe { msg_send![super(self), layout] };
            self.place_later(false);
        }
    }
);

impl SplitView {
    pub fn new(mtm: MainThreadMarker, o: Orientation) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(SplitIvars { keep: Cell::new(SplitPane::Start), pending: Cell::new(None), tries: Cell::new(0), busy: Cell::new(false) });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        let s: Retained<Self> = unsafe { msg_send![super(this), init] };
        s.setTranslatesAutoresizingMaskIntoConstraints(false);
        // `vertical` = séparateur vertical = volets côte à côte.
        s.setVertical(o == Orientation::Horizontal);
        s.setDividerStyle(NSSplitViewDividerStyle::Thin);
        s
    }

    pub fn insert(&self, child: &NSView, index: usize) {
        // NSSplitView place ses volets par leur cadre.
        child.setTranslatesAutoresizingMaskIntoConstraints(true);
        let n = self.arrangedSubviews().count();
        self.insertArrangedSubview_atIndex(child, index.min(n) as isize);
        self.hold();
        self.place_pending();
    }

    pub fn set_keep(&self, keep: SplitPane) {
        self.ivars().keep.set(keep);
        self.hold();
    }

    /// Le volet gardé résiste au redimensionnement (priorité de maintien plus
    /// haute que l'autre).
    fn hold(&self) {
        let n = self.arrangedSubviews().count() as isize;
        for i in 0..n.min(2) {
            let kept = (i == 0) == (self.ivars().keep.get() == SplitPane::Start);
            self.setHoldingPriority_forSubviewAtIndex(if kept { 260.0 } else { 250.0 }, i);
        }
    }

    /// Taille du volet gardé, tout de suite ou dès que la vue le permet.
    pub fn set_position(&self, size: i32) {
        self.want(size);
        self.place_pending();
    }

    /// Un volet va changer de visibilité : sa taille d'avant est retenue.
    pub fn before_visibility(&self) {
        let panes = self.arrangedSubviews();
        if self.ivars().pending.get().is_some() || panes.count() != 2 || panes.iter().any(|v| v.isHidden()) {
            return;
        }
        let kept = panes.objectAtIndex(if self.ivars().keep.get() == SplitPane::Start { 0 } else { 1 }).frame().size;
        let size = if self.isVertical() { kept.width } else { kept.height };
        if size > 0.0 {
            self.want(size.round() as i32);
        }
    }

    /// Partage de nouveau la place : le volet resté seul la prend toute.
    pub fn after_visibility(&self) {
        self.adjustSubviews();
        self.place_pending();
    }

    fn want(&self, size: i32) {
        self.ivars().pending.set(Some(size));
        self.ivars().tries.set(TRIES);
    }

    /// Place la poignée si une taille attend, et relit le résultat.
    pub fn place_pending(&self) {
        let iv = self.ivars();
        if iv.pending.get().is_none() || iv.busy.replace(true) {
            return;
        }
        let done = self.try_place();
        iv.busy.set(false);
        if done {
            iv.pending.set(None);
        } else {
            self.place_later(false);
        }
    }

    /// Longueur à partager et volets, quand placer la poignée a un sens : la
    /// vue a une taille et ses deux volets sont visibles (sinon, la placer
    /// ferait réapparaître celui qui est masqué).
    fn ready(&self) -> Option<(f64, Retained<objc2_foundation::NSArray<NSView>>)> {
        let (b, panes) = (self.bounds(), self.arrangedSubviews());
        let total = if self.isVertical() { b.size.width } else { b.size.height };
        (total > 0.0 && panes.count() == 2 && !panes.iter().any(|v| v.isHidden())).then_some((total, panes))
    }

    fn try_place(&self) -> bool {
        let iv = self.ivars();
        let (Some(size), Some((total, panes))) = (iv.pending.get(), self.ready()) else { return false };
        let room = (total - self.dividerThickness()).max(0.0);
        let wanted = f64::from(size).clamp(0.0, room);
        let start = iv.keep.get() == SplitPane::Start;
        self.setPosition_ofDividerAtIndex(if start { wanted } else { room - wanted }, 0);
        self.layoutSubtreeIfNeeded();
        let got = panes.objectAtIndex(if start { 0 } else { 1 }).frame().size;
        let got = if self.isVertical() { got.width } else { got.height };
        // Une vue encore trop petite n'a pas sa taille définitive.
        (got - wanted).abs() < 1.5 && wanted >= f64::from(size)
    }

    /// Au tour de boucle suivant : pendant une mise en page, `NSSplitView`
    /// remettrait aussitôt les volets où il les avait calculés.
    ///
    /// Une vue plus petite que la taille demandée ne la satisfera qu'en
    /// grandissant (`resized`) : inutile d'essayer entre-temps.
    fn place_later(&self, resized: bool) {
        let iv = self.ivars();
        let (Some(size), Some((total, _)), false) = (iv.pending.get(), self.ready(), iv.busy.get()) else { return };
        if total < f64::from(size) + self.dividerThickness() {
            if !resized {
                return;
            }
        } else {
            let Some(left) = iv.tries.get().checked_sub(1) else {
                // Un contenu refuse cette taille.
                iv.pending.set(None);
                return;
            };
            iv.tries.set(left);
        }
        iv.busy.set(true);
        let me = Weak::from_retained(&self.retain());
        let block = block2::RcBlock::new(move |_: std::ptr::NonNull<objc2_foundation::NSTimer>| {
            if let Some(me) = me.load() {
                me.ivars().busy.set(false);
                me.place_pending();
            }
        });
        // SAFETY: le bloc est appelé sur ce thread, le principal.
        unsafe { objc2_foundation::NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.0, false, &block) };
    }
}

// ── Onglets ─────────────────────────────────────────────────────────────

pub(crate) struct Tabs {
    pub outer: Retained<NSStackView>,
    pub strip: Retained<NSStackView>,
    pub view: Retained<NSTabView>,
}

pub(crate) fn tab_view(mtm: MainThreadMarker) -> Tabs {
    let outer = NSStackView::new(mtm);
    outer.setTranslatesAutoresizingMaskIntoConstraints(false);
    outer.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    outer.setSpacing(0.0);
    outer.setAlignment(NSLayoutAttribute::Leading);
    let strip = NSStackView::new(mtm);
    strip.setTranslatesAutoresizingMaskIntoConstraints(false);
    strip.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    strip.setSpacing(2.0);
    strip.setEdgeInsets(objc2_foundation::NSEdgeInsets { top: 4.0, left: 6.0, bottom: 4.0, right: 6.0 });
    let view = NSTabView::new(mtm);
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    view.setTabViewType(NSTabViewType::NoTabsNoBorder);
    outer.addArrangedSubview(&strip);
    let sep = NSBox::new(mtm);
    sep.setBoxType(NSBoxType::Separator);
    outer.addArrangedSubview(&sep);
    outer.addArrangedSubview(&view);
    sep.widthAnchor().constraintEqualToAnchor(&outer.widthAnchor()).setActive(true);
    view.widthAnchor().constraintEqualToAnchor(&outer.widthAnchor()).setActive(true);
    view.setContentHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Vertical);
    Tabs { outer, strip, view }
}

pub(crate) fn insert_tab(t: &NSTabView, child: &NSView, index: usize) {
    child.setTranslatesAutoresizingMaskIntoConstraints(true);
    let item = NSTabViewItem::new();
    item.setView(Some(child));
    let n = t.numberOfTabViewItems();
    t.insertTabViewItem_atIndex(&item, (index as isize).min(n));
}

pub(crate) fn remove_tab(mtm: MainThreadMarker, t: &NSTabView, child: &NSView) {
    for item in t.tabViewItems().iter() {
        if item.view(mtm).as_deref() == Some(child) {
            t.removeTabViewItem(&item);
            return;
        }
    }
}

/// Reconstruit la barre d'onglets ; renvoie les cibles à garder en vie.
pub(crate) fn fill_strip(
    mtm: MainThreadMarker,
    strip: &NSStackView,
    tabs: &[TabItem],
    current: usize,
    id: WidgetId,
    emit: &Emit,
) -> Vec<Retained<Target>> {
    for v in strip.arrangedSubviews().iter() {
        strip.removeArrangedSubview(&v);
        v.removeFromSuperview();
    }
    let mut targets = Vec::new();
    for (i, t) in tabs.iter().enumerate() {
        let group = NSStackView::new(mtm);
        group.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
        group.setSpacing(0.0);
        let e = emit.clone();
        let select = Target::new(mtm, move |_| e(UiEvent::SelectionChanged(id, Some(i))));
        // Document modifié : point devant le titre, comme Xcode.
        let title: Retained<NSString> = ns(&if t.modified { format!("● {}", t.title) } else { t.title.clone() });
        // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
        // référence faible, est gardée avec le contrôle.
        let b = unsafe { NSButton::buttonWithTitle_target_action(&title, Some(&select), Some(Target::action()), mtm) };
        b.setBezelStyle(NSBezelStyle::AccessoryBarAction);
        b.setButtonType(NSButtonType::PushOnPushOff);
        b.setState(if i == current { NSControlStateValueOn } else { NSControlStateValueOff });
        if let Some(img) = t.icon.and_then(|icon| crate::look::icon_image(icon)) {
            b.setImage(Some(&img));
            b.setImagePosition(NSCellImagePosition::ImageLeading);
        }
        if let Some(tip) = &t.tooltip {
            b.setToolTip(Some(&ns(tip)));
        }
        group.addArrangedSubview(&b);
        targets.push(select);
        if t.closable {
            let e = emit.clone();
            let close = Target::new(mtm, move |_| e(UiEvent::TabCloseRequested(id, i)));
            if let Some(img) = symbol("xmark") {
                // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
                // référence faible, est gardée avec le contrôle.
                let c = unsafe { NSButton::buttonWithImage_target_action(&img, Some(&close), Some(Target::action()), mtm) };
                c.setBordered(false);
                c.setToolTip(Some(&ns("Fermer")));
                group.addArrangedSubview(&c);
            }
            targets.push(close);
        }
        strip.addArrangedSubview(&group);
    }
    targets
}

pub(crate) fn select(t: &NSTabView, strip: &NSStackView, index: usize) {
    if (index as isize) < t.numberOfTabViewItems() {
        t.selectTabViewItemAtIndex(index as isize);
    }
    for (i, g) in strip.arrangedSubviews().iter().enumerate() {
        if let Some(b) = g.subviews().iter().next().and_then(|v| v.downcast::<NSButton>().ok()) {
            b.setState(if i == index { NSControlStateValueOn } else { NSControlStateValueOff });
        }
    }
}

// ── Menus ───────────────────────────────────────────────────────────────

/// `keyEquivalent` et masque de modificateurs d'un raccourci (⌘ pour
/// `primary`).
pub(crate) fn key_equivalent(sc: nativeui_platform::Shortcut) -> Option<(String, NSEventModifierFlags)> {
    use nativeui_platform::Key;
    let key = match sc.key {
        Key::Char(c) => c.to_lowercase().to_string(),
        Key::F(n) if (1..=24).contains(&n) => char::from_u32(0xF704 + n as u32 - 1)?.to_string(),
        Key::F(_) => return None,
        Key::Enter => "\r".into(),
        Key::Escape => "\u{1b}".into(),
        Key::Tab => "\t".into(),
        Key::Delete => char::from_u32(0xF728)?.to_string(),
        Key::Backspace => "\u{8}".into(),
        Key::Space => " ".into(),
        Key::Left => char::from_u32(0xF702)?.to_string(),
        Key::Right => char::from_u32(0xF703)?.to_string(),
        Key::Up => char::from_u32(0xF700)?.to_string(),
        Key::Down => char::from_u32(0xF701)?.to_string(),
        Key::Home => char::from_u32(0xF729)?.to_string(),
        Key::End => char::from_u32(0xF72B)?.to_string(),
        Key::PageUp => char::from_u32(0xF72C)?.to_string(),
        Key::PageDown => char::from_u32(0xF72D)?.to_string(),
        Key::Insert => char::from_u32(0xF727)?.to_string(),
        _ => return None,
    };
    let mut m = NSEventModifierFlags::empty();
    if sc.primary {
        m |= NSEventModifierFlags::Command;
    }
    if sc.shift {
        m |= NSEventModifierFlags::Shift;
    }
    if sc.alt {
        m |= NSEventModifierFlags::Option;
    }
    Some((key, m))
}

/// La zone défilante revient en bas quand son contenu grandit, tant que
/// l'utilisateur n'est pas remonté : observée à chaque changement de taille
/// du document (notification `NSViewFrameDidChangeNotification`).
pub(crate) fn follow_end(s: &objc2_app_kit::NSScrollView) -> Option<Observer> {
    let doc = s.documentView()?;
    doc.setPostsFrameChangedNotifications(true);
    let scroll = objc2::Message::retain(s);
    let block = block2::RcBlock::new(move |_n: std::ptr::NonNull<objc2_foundation::NSNotification>| {
        let clip = scroll.contentView();
        let Some(doc) = scroll.documentView() else { return };
        let visible = clip.documentVisibleRect();
        let height = doc.frame().size.height;
        // « En bas » si le bas visible était à moins d'une ligne de la fin
        // avant l'agrandissement.
        let previous_end = visible.origin.y + visible.size.height;
        if height - previous_end < 80.0 || visible.origin.y <= 0.0 {
            let y = if doc.isFlipped() { (height - visible.size.height).max(0.0) } else { 0.0 };
            clip.scrollToPoint(objc2_foundation::NSPoint::new(0.0, y));
            scroll.reflectScrolledClipView(&clip);
        }
    });
    // SAFETY: constante d'AppKit, toujours définie.
    Some(Observer::new(unsafe { objc2_app_kit::NSViewFrameDidChangeNotification }, &doc, &block))
}

/// Signale la partie visible (`UiEvent::ViewportChanged`) au défilement et au
/// redimensionnement, seulement si elle change. La vue de document des
/// `ScrollArea` est retournée (`FlippedView`) : le décalage se lit tel quel.
pub(crate) fn report_viewport(s: &objc2_app_kit::NSScrollView, id: WidgetId, emit: std::rc::Rc<dyn Fn(UiEvent)>) -> [Observer; 2] {
    let clip = s.contentView();
    clip.setPostsBoundsChangedNotifications(true);
    clip.setPostsFrameChangedNotifications(true);
    let last = std::cell::Cell::new((f64::NAN, f64::NAN));
    let watched = clip.clone();
    let block = block2::RcBlock::new(move |_n: std::ptr::NonNull<objc2_foundation::NSNotification>| {
        let r = watched.documentVisibleRect();
        let now = (r.origin.y.max(0.0), r.size.height);
        if now != last.get() && now.1 > 0.0 {
            last.set(now);
            emit(UiEvent::ViewportChanged { id, offset: now.0, height: now.1 });
        }
    });
    // SAFETY: constantes d'AppKit, toujours définies.
    let names = unsafe { [objc2_app_kit::NSViewBoundsDidChangeNotification, objc2_app_kit::NSViewFrameDidChangeNotification] };
    names.map(|name| Observer::new(name, &clip, &block))
}

/// Fait défiler la vue de document jusqu'à `y` (vue retournée).
pub(crate) fn scroll_to(s: &objc2_app_kit::NSScrollView, y: f64) {
    scroll_to_retry(objc2::Message::retain(s), y, 60);
}

/// Tant que le document n'est pas assez haut (pas encore mis en page), la
/// demande est reprise aux tours de boucle suivants (`tries` fois au plus) :
/// un `ScrollOffset` envoyé juste après la création n'est pas perdu.
fn scroll_to_retry(s: objc2::rc::Retained<objc2_app_kit::NSScrollView>, y: f64, tries: u32) {
    let clip = s.contentView();
    let max = s.documentView().map(|d| (d.frame().size.height - clip.bounds().size.height).max(0.0)).unwrap_or(0.0);
    clip.scrollToPoint(objc2_foundation::NSPoint::new(0.0, y.clamp(0.0, max)));
    s.reflectScrolledClipView(&clip);
    if tries > 0 && max + 0.5 < y {
        let s = crate::util::MainOnly(s);
        dispatch2::DispatchQueue::main().exec_async(move || {
            let s = s;
            scroll_to_retry(s.0, y, tries - 1);
        });
    }
}
