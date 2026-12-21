//! Widgets d'atelier AppKit : volets scindés (`NSSplitView`, séparateur
//! fin comme Xcode) et onglets de documents (`NSTabView` sans onglets, sous
//! une barre d'onglets faite de boutons « recessed » avec bouton ×).
//!
//! La barre d'onglets native de macOS appartient aux **fenêtres**
//! (`NSWindowTabGroup`) ; un éditeur à onglets dans une fenêtre (Xcode, Nova)
//! dessine sa propre barre : on en reprend la forme avec des contrôles
//! standard.

use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::*;
use objc2_foundation::NSString;

use nativeui_platform::{Orientation, SplitPane, TabItem, UiEvent, WidgetId};

use crate::classes::Target;
use crate::util::{ns, symbol};

pub(crate) type Emit = std::rc::Rc<dyn Fn(UiEvent)>;

// ── Volets ──────────────────────────────────────────────────────────────

pub(crate) fn splitter(mtm: MainThreadMarker, o: Orientation) -> Retained<NSSplitView> {
    let s = NSSplitView::new(mtm);
    s.setTranslatesAutoresizingMaskIntoConstraints(false);
    // `vertical` = séparateur vertical = volets côte à côte.
    s.setVertical(o == Orientation::Horizontal);
    s.setDividerStyle(NSSplitViewDividerStyle::Thin);
    s
}

pub(crate) fn insert_split(s: &NSSplitView, child: &NSView, index: usize) {
    // NSSplitView place ses volets par leur cadre.
    child.setTranslatesAutoresizingMaskIntoConstraints(true);
    let n = s.arrangedSubviews().count();
    s.insertArrangedSubview_atIndex(child, index.min(n) as isize);
}

/// Le volet gardé résiste au redimensionnement (priorité de maintien plus
/// haute que l'autre).
pub(crate) fn set_keep(s: &NSSplitView, keep: SplitPane) {
    let n = s.arrangedSubviews().count() as isize;
    for i in 0..n.min(2) {
        let kept = (i == 0) == (keep == SplitPane::Start);
        s.setHoldingPriority_forSubviewAtIndex(if kept { 260.0 } else { 250.0 }, i);
    }
}

/// Place la poignée ; renvoie `false` tant que la vue n'a pas de taille.
pub(crate) fn place(s: &NSSplitView, keep: SplitPane, size: i32) -> bool {
    let b = s.bounds();
    let total = if s.isVertical() { b.size.width } else { b.size.height };
    let pos = match keep {
        SplitPane::Start => size as f64,
        SplitPane::End if total > 0.0 => total - size as f64 - s.dividerThickness(),
        SplitPane::End => return false,
    };
    s.setPosition_ofDividerAtIndex(pos.max(0.0), 0);
    true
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
pub(crate) fn follow_end(s: &objc2_app_kit::NSScrollView) {
    use objc2_foundation::NSNotificationCenter;
    let Some(doc) = s.documentView() else { return };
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
    let center = NSNotificationCenter::defaultCenter();
    let token = unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(objc2_app_kit::NSViewFrameDidChangeNotification), Some(&doc), None, &block)
    };
    // L'observateur vit aussi longtemps que l'application.
    std::mem::forget(token);
}

/// Signale la partie visible (`UiEvent::ViewportChanged`) au défilement et au
/// redimensionnement, seulement si elle change. La vue de document des
/// `ScrollArea` est retournée (`FlippedView`) : le décalage se lit tel quel.
pub(crate) fn report_viewport(s: &objc2_app_kit::NSScrollView, id: WidgetId, emit: std::rc::Rc<dyn Fn(UiEvent)>) {
    use objc2_foundation::NSNotificationCenter;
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
    let center = NSNotificationCenter::defaultCenter();
    for name in [unsafe { objc2_app_kit::NSViewBoundsDidChangeNotification }, unsafe { objc2_app_kit::NSViewFrameDidChangeNotification }] {
        let token = unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), Some(&clip), None, &block) };
        // L'observateur vit aussi longtemps que l'application.
        std::mem::forget(token);
    }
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

/// `UiEvent::Scrolled` : défilement (limites de la vue de découpe), taille
/// de la zone et taille du document.
pub(crate) fn watch_scroll(s: &objc2_app_kit::NSScrollView, id: nativeui_platform::WidgetId, emit: std::rc::Rc<dyn Fn(nativeui_platform::UiEvent)>) {
    use objc2_foundation::NSNotificationCenter;
    let clip = s.contentView();
    clip.setPostsBoundsChangedNotifications(true);
    clip.setPostsFrameChangedNotifications(true);
    let doc = s.documentView();
    if let Some(d) = &doc {
        d.setPostsFrameChangedNotifications(true);
    }
    let scroll = objc2::Message::retain(s);
    let block = block2::RcBlock::new(move |_n: std::ptr::NonNull<objc2_foundation::NSNotification>| {
        let clip = scroll.contentView();
        let visible = clip.documentVisibleRect();
        let extent = scroll.documentView().map(|d| d.frame().size.height).unwrap_or(0.0);
        emit(nativeui_platform::UiEvent::Scrolled {
            id,
            offset: visible.origin.y,
            viewport: visible.size.height,
            extent,
        });
    });
    let center = NSNotificationCenter::defaultCenter();
    let mut tokens = vec![
        unsafe { center.addObserverForName_object_queue_usingBlock(Some(objc2_app_kit::NSViewBoundsDidChangeNotification), Some(&clip), None, &block) },
        unsafe { center.addObserverForName_object_queue_usingBlock(Some(objc2_app_kit::NSViewFrameDidChangeNotification), Some(&clip), None, &block) },
    ];
    if let Some(d) = &doc {
        tokens.push(unsafe { center.addObserverForName_object_queue_usingBlock(Some(objc2_app_kit::NSViewFrameDidChangeNotification), Some(d), None, &block) });
    }
    // Les observateurs vivent aussi longtemps que l'application.
    std::mem::forget(tokens);
}
