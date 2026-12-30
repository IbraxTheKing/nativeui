//! # nativeui-backend-appkit — couche d'accès natif macOS
//!
//! * **macOS 26** : barre latérale et barre d'outils en Liquid Glass
//!   (fournies par AppKit), `NSGlassEffectView` pour les surfaces flottantes,
//!   boutons `NSBezelStyle::Glass`.
//! * **macOS ≤ 15** : `NSVisualEffectView` (Vibrancy).
//! * Mise en page : `NSStackView` + Auto Layout, qui reproduit le modèle
//!   « remplir / étendre / aligner » du contrat NativeUI.
//! * Conventions : barre de menus standard (App, Édition, Présentation,
//!   Fenêtre), couleur d'accent de l'utilisateur respectée (jamais forcée).

#![cfg(any(target_os = "macos", feature = "gnustep-typecheck"))]

/// Crates Objective-C, pour les extensions natives (mêmes versions que le
/// backend).
pub use {objc2, objc2_app_kit, objc2_foundation};

mod accessibility;
mod look;
mod canvas;
mod classes;
mod drag;
mod extra;
mod focus;
mod hotkeys;
mod layouts;
mod menus;
mod more;
mod native;
mod pages;
mod platform;
mod rich;
mod util;
mod widgets;
mod window;
mod system;
mod workbench;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{sel, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::*;
use objc2_foundation::{NSDictionary, NSEdgeInsets, NSPoint, NSProcessInfo, NSSize, NSTimer};

use nativeui_platform::{
    Align, Backend, ButtonStyle, Capabilities, Color, ColorScheme, Dialog, DialogResponse, Dispatcher, EventSink, FileDialog, GlassStyle,
    Margins, Menu, MenuEntry, Mutation, NativeMaterial, Orientation, OsVersion, Platform, Prop, SidebarCollapse, Rect, TabItem, TextStyle,
    TimerToken, Tone, UiEvent, VibrancyKind, WidgetId, WidgetKind,
};
use nativeui_platform::{Capability as C, PlatformResult, Support, Validation};

use classes::{FlippedView, Target, TextDelegate};
use util::{activate, color, deactivate, macos_major, ns, pin_edges, tone_color};
use window::MacWindow;

/// Priorités de « hugging » volontairement **sous** 490
/// (`NSLayoutPriorityDragThatCannotResizeWindow`) et 500
/// (`WindowSizeStayPut`) : sinon Auto Layout rétrécit la fenêtre jusqu'à
/// la taille minimale du contenu.
const HUG_HIGH: f32 = 450.0;
const HUG_LOW: f32 = 1.0;

#[derive(Clone, Copy, Default)]
struct Hints {
    halign: Align,
    valign: Align,
    hexpand: bool,
    vexpand: bool,
    cell: (i32, i32, i32, i32),
}

struct Entry {
    kind: WidgetKind,
    /// Vue insérée chez le parent.
    view: Retained<NSView>,
    /// Vue qui reçoit les enfants (pile, document défilant, grille…).
    host: Option<Retained<NSView>>,
    window: Option<Rc<MacWindow>>,
    /// Libellé interne (badge).
    label: Option<Retained<NSTextField>>,
    /// Fond d'une carte (NSBox, NSGlassEffectView, NSVisualEffectView).
    bg: Option<Retained<NSView>>,
    bg_constraints: Vec<Retained<objc2_app_kit::NSLayoutConstraint>>,
    retain: Vec<Retained<NSObject>>,
    /// Notifications suivies tant que le widget existe.
    observers: Vec<util::Observer>,
    /// `Prop::FollowEnd` : suivi de la fin du document.
    follow_end: Option<util::Observer>,
    hints: Hints,
    parent: Option<WidgetId>,
    children: Vec<WidgetId>,
    parent_constraints: Vec<Retained<NSLayoutConstraint>>,
    size_constraints: Vec<Retained<NSLayoutConstraint>>,
    insets: Margins,
    current_page: usize,
    /// Les nouveaux enfants apparaissent en fondu (`Prop::AnimatedChildren`).
    animated: bool,
    /// `Prop::ReportViewport` installé.
    reports_viewport: bool,
    tone: Tone,
    material: NativeMaterial,
    radius: f64,
    tint: Option<Color>,
    /// Vue interne (NSTextView, NSTableView…) et source de données.
    inner: Option<Retained<NSView>>,
    source: Option<Retained<classes::SidebarSource>>,
    /// Onglets : vues, description et cibles des boutons.
    tabs: Option<workbench::Tabs>,
    tab_items: Vec<TabItem>,
    tab_targets: Vec<Retained<Target>>,
    /// Surface dessinée (`WidgetKind::Canvas`).
    canvas: Option<Retained<canvas::NuiCanvas>>,
    /// Widgets ajoutés (`more.rs`).
    more: Option<more::More>,
    file_drag: Option<Retained<drag::FileDrag>>,
    menu_targets: Vec<Retained<Target>>,
    /// Translation, échelle et origine (fraction de la taille).
    transform: ((f64, f64), (f64, f64), (f64, f64)),
    clickable: bool,
    max_width: Option<Retained<NSLayoutConstraint>>,
    /// Texte riche : morceaux et style (le texte attribué est refait quand
    /// l'un d'eux ou le ton change).
    spans: Vec<nativeui_platform::TextSpan>,
    text_style: TextStyle,
}

impl Entry {
    fn new(kind: WidgetKind, view: Retained<NSView>) -> Self {
        Self {
            kind,
            view,
            host: None,
            window: None,
            label: None,
            bg: None,
            bg_constraints: Vec::new(),
            retain: Vec::new(),
            observers: Vec::new(),
            follow_end: None,
            hints: Hints { cell: (0, 0, 1, 1), ..Default::default() },
            parent: None,
            children: Vec::new(),
            parent_constraints: Vec::new(),
            size_constraints: Vec::new(),
            insets: Margins::default(),
            current_page: 0,
            animated: false,
            reports_viewport: false,
            tone: Tone::Neutral,
            material: NativeMaterial::Solid,
            radius: 10.0,
            tint: None,
            inner: None,
            source: None,
            tabs: None,
            tab_items: Vec::new(),
            tab_targets: Vec::new(),
            canvas: None,
            more: None,
            file_drag: None,
            menu_targets: Vec::new(),
            transform: ((0.0, 0.0), (1.0, 1.0), (0.5, 0.5)),
            clickable: false,
            max_width: None,
            spans: Vec::new(),
            text_style: TextStyle::Body,
        }
    }

    fn stack(&self) -> Option<&NSStackView> {
        self.host.as_ref().and_then(|h| h.downcast_ref::<NSStackView>())
    }
}

fn is_container(kind: WidgetKind) -> bool {
    kind.is_container()
}

pub struct AppKitBackend {
    mtm: MainThreadMarker,
    app: Retained<NSApplication>,
    entries: Rc<RefCell<HashMap<WidgetId, Entry>>>,
    focus: Rc<focus::Focus>,
    sink: Rc<RefCell<Option<EventSink>>>,
    /// Mutations en cours : leurs événements attendent le tour suivant.
    applying: Rc<Cell<u32>>,
    timers: Rc<RefCell<HashMap<u64, Retained<NSTimer>>>>,
    next_timer: Cell<u64>,
    major: u32,
    /// Menus de l'application (fenêtre qui reçoit les actions, menus) et
    /// cibles de leurs entrées (`NSMenuItem.target` est une référence faible).
    menus: RefCell<Option<(WidgetId, Vec<Menu>)>>,
    menu_targets: RefCell<Vec<Retained<Target>>>,
    /// Cibles du dernier menu contextuel.
    popup_targets: RefCell<Vec<Retained<Target>>>,
}

thread_local! {
    /// Menu contextuel en cours d'ouverture (`menuNeedsUpdate:`) : un
    /// `Prop::PopupMenu` reçu pendant ce temps le remplit au lieu d'ouvrir
    /// un second menu.
    static OPENING: RefCell<Option<(WidgetId, Retained<NSMenu>)>> = const { RefCell::new(None) };
    static SINK: RefCell<Option<Rc<dyn Fn(UiEvent)>>> = const { RefCell::new(None) };
    /// Événements nés d'une mutation (`windowDidResize:` après une nouvelle
    /// taille, par exemple), livrés au tour de boucle suivant.
    static WAITING: RefCell<VecDeque<(EventSink, UiEvent)>> = const { RefCell::new(VecDeque::new()) };
}

/// Livre les événements différés. Un seul passage est planifié par lot.
fn defer(sink: EventSink, event: UiEvent) {
    let first = WAITING.with(|w| {
        let mut w = w.borrow_mut();
        w.push_back((sink, event));
        w.len() == 1
    });
    if first {
        dispatch2::DispatchQueue::main().exec_async(|| {
            let batch = WAITING.with(|w| std::mem::take(&mut *w.borrow_mut()));
            for (sink, event) in batch {
                sink(event);
            }
        });
    }
}

/// Une mutation en cours, jusqu'à la fin de la portée.
pub(crate) struct Applying(Rc<Cell<u32>>);

impl Applying {
    pub(crate) fn enter(count: &Rc<Cell<u32>>) -> Self {
        count.set(count.get() + 1);
        Self(count.clone())
    }
}

impl Drop for Applying {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

/// Appelé par le délégué du menu d'une liste juste avant son affichage.
pub(crate) fn context_menu_opening(id: WidgetId, menu: &NSMenu, row: Option<usize>, x: f32, y: f32) {
    let Some(emit) = SINK.with(|s| s.borrow().clone()) else { return };
    OPENING.with(|o| *o.borrow_mut() = Some((id, menu.retain())));
    emit(UiEvent::ContextMenuRequested { id, row, x, y });
    OPENING.with(|o| *o.borrow_mut() = None);
}

impl AppKitBackend {
    pub fn new() -> Result<Rc<Self>, String> {
        let mtm = MainThreadMarker::new().ok_or("NativeUI doit être initialisé sur le thread principal")?;
        let app = NSApplication::sharedApplication(mtm);
        look::register_fonts();
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        Ok(Rc::new(Self {
            mtm,
            app,
            entries: Rc::default(),
            focus: Rc::default(),
            sink: Rc::new(RefCell::new(None)),
            applying: Rc::new(Cell::new(0)),
            timers: Rc::new(RefCell::new(HashMap::new())),
            next_timer: Cell::new(1),
            major: macos_major(),
            menus: RefCell::new(None),
            menu_targets: RefCell::new(Vec::new()),
            popup_targets: RefCell::new(Vec::new()),
        }))
    }

    /// Fenêtre de `id`, sinon la première fenêtre ouverte.
    fn parent_window(&self, id: Option<WidgetId>) -> Option<Retained<NSWindow>> {
        let entries = self.entries.borrow();
        id.and_then(|id| entries.get(&id))
            .and_then(|e| e.window.clone())
            .or_else(|| entries.values().find_map(|e| e.window.clone()))
            .map(|w| w.window.retain())
    }

    fn is_popup(&self, id: WidgetId) -> bool {
        matches!(self.entries.borrow().get(&id).map(|e| e.kind), Some(WidgetKind::Dialog | WidgetKind::Popover))
    }

    fn emitter(&self) -> Rc<dyn Fn(UiEvent)> {
        let sink = self.sink.clone();
        let applying = self.applying.clone();
        Rc::new(move |ev| {
            let s = sink.borrow().clone();
            let Some(s) = s else { return };
            if applying.get() > 0 {
                defer(s, ev);
            } else {
                s(ev);
            }
        })
    }

    fn target(&self, cb: impl Fn(Option<&AnyObject>) + 'static) -> Retained<Target> {
        Target::new(self.mtm, cb)
    }

}

fn new_stack(mtm: MainThreadMarker, o: Orientation) -> Retained<NSStackView> {
    let s = NSStackView::new(mtm);
    s.setTranslatesAutoresizingMaskIntoConstraints(false);
    s.setSpacing(0.0);
    s.setDetachesHiddenViews(true);
    s.setDistribution(NSStackViewDistribution::Fill);
    match o {
        Orientation::Vertical => {
            s.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
            s.setAlignment(NSLayoutAttribute::CenterX);
        }
        Orientation::Horizontal => {
            s.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
            s.setAlignment(NSLayoutAttribute::CenterY);
        }
    }
    s
}

/// Texte attribué d'un `RichText` (morceaux, style, ton).
fn refresh_rich(e: &Entry) {
    let Some(l) = e.view.downcast_ref::<NSTextField>() else { return };
    let color = if e.tone == Tone::Neutral { NSColor::labelColor() } else { tone_color(e.tone) };
    l.setAttributedStringValue(&rich::attributed(&e.spans, &text_font(e.text_style), &color));
}

fn text_font(s: TextStyle) -> Retained<NSFont> {
    // Police de l'application : mêmes tailles que les styles du système.
    if nativeui_platform::look().ui_font.is_some() && !matches!(s, TextStyle::Numeric | TextStyle::Monospace) {
        let base = NSFont::systemFontSize();
        let (size, bold) = match s {
            TextStyle::LargeTitle => (26.0, true),
            TextStyle::Title => (17.0, true),
            TextStyle::Heading => (base, true),
            TextStyle::Caption => (NSFont::smallSystemFontSize(), false),
            TextStyle::Display => (40.0, true),
            TextStyle::Strong => (base, true),
            _ => (base, false),
        };
        if let Some(f) = look::ui_font(size, bold) {
            return f;
        }
    }
    // SAFETY: constante du système, toujours définie.
    unsafe {
        let style = match s {
            TextStyle::LargeTitle => NSFontTextStyleLargeTitle,
            TextStyle::Title => NSFontTextStyleTitle2,
            TextStyle::Heading => NSFontTextStyleHeadline,
            TextStyle::Body => NSFontTextStyleBody,
            TextStyle::Caption => NSFontTextStyleCaption1,
            TextStyle::Display => return NSFont::systemFontOfSize_weight(40.0, NSFontWeightSemibold),
            TextStyle::Strong => return NSFont::systemFontOfSize_weight(NSFont::systemFontSize(), NSFontWeightSemibold),
            TextStyle::Numeric => return NSFont::monospacedDigitSystemFontOfSize_weight(26.0, NSFontWeightSemibold),
            TextStyle::Monospace => return NSFont::monospacedSystemFontOfSize_weight(12.0, NSFontWeightRegular),
            _ => NSFontTextStyleBody,
        };
        NSFont::preferredFontForTextStyle_options(style, &NSDictionary::new())
    }
}

/// Apparition d'une ligne dans une liste vivante, à la manière d'AppKit :
/// fondu et voisins qui glissent (animations implicites de mise en page).
/// Rien quand « Réduire les animations » est activé.
fn appear(view: &NSView, host: &NSView) {
    if NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() {
        return;
    }
    view.setAlphaValue(0.0);
    let (view, host) = (view.retain(), host.retain());
    let block = RcBlock::new(move |ctx: NonNull<NSAnimationContext>| {
        // SAFETY: AppKit donne un pointeur valide pendant l'appel du bloc.
        let ctx = unsafe { ctx.as_ref() };
        ctx.setDuration(0.25);
        ctx.setAllowsImplicitAnimation(true);
        view.animator().setAlphaValue(1.0);
        host.layoutSubtreeIfNeeded();
    });
    NSAnimationContext::runAnimationGroup(&block);
}
