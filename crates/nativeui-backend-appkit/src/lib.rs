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

mod accessibility;
mod look;
mod canvas;
mod classes;
mod extra;
mod more;
mod rich;
mod util;
mod window;
mod system;
mod workbench;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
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
    Margins, Menu, MenuEntry, Mutation, NativeMaterial, Orientation, OsVersion, Platform, Prop, SidebarCollapse, SplitPane, TabItem, TextStyle,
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
    /// Volet scindé : volet gardé et taille voulue (appliquée dès que la vue
    /// a une taille).
    split: Option<(SplitPane, Option<i32>)>,
    /// Onglets : vues, description et cibles des boutons.
    tabs: Option<workbench::Tabs>,
    tab_items: Vec<TabItem>,
    tab_targets: Vec<Retained<Target>>,
    /// Surface dessinée (`WidgetKind::Canvas`).
    canvas: Option<Retained<canvas::NuiCanvas>>,
    /// Widgets ajoutés (`more.rs`).
    more: Option<more::More>,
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
            split: None,
            tabs: None,
            tab_items: Vec::new(),
            tab_targets: Vec::new(),
            canvas: None,
            more: None,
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
    entries: RefCell<HashMap<WidgetId, Entry>>,
    sink: Rc<RefCell<Option<EventSink>>>,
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
            entries: RefCell::new(HashMap::new()),
            sink: Rc::new(RefCell::new(None)),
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
        Rc::new(move |ev| {
            let s = sink.borrow().clone();
            if let Some(s) = s {
                s(ev);
            }
        })
    }

    fn target(&self, cb: impl Fn(Option<&AnyObject>) + 'static) -> Retained<Target> {
        Target::new(self.mtm, cb)
    }

    // ── Création ─────────────────────────────────────────────────────────

    fn create(&self, id: WidgetId, kind: WidgetKind) {
        let mtm = self.mtm;
        let emit = self.emitter();
        let entry = match kind {
            WidgetKind::Slider
            | WidgetKind::NumberField
            | WidgetKind::CheckBox
            | WidgetKind::DatePicker
            | WidgetKind::Expander
            | WidgetKind::Tree
            | WidgetKind::Flow
            | WidgetKind::Overlay
            | WidgetKind::InfoBar
            | WidgetKind::Spinner
            | WidgetKind::Dialog
            | WidgetKind::Popover => more::create(mtm, id, kind, emit),
            WidgetKind::Window => {
                let w = MacWindow::new(mtm, id, emit);
                let mut e = Entry::new(kind, w.host.clone());
                e.window = Some(w);
                e
            }
            WidgetKind::Box(o) => {
                let s = new_stack(mtm, o);
                let mut e = Entry::new(kind, Retained::into_super(s.clone()));
                e.host = Some(Retained::into_super(s));
                e
            }
            WidgetKind::Grid => {
                let g = NSGridView::new(mtm);
                g.setTranslatesAutoresizingMaskIntoConstraints(false);
                let v: Retained<NSView> = Retained::into_super(g);
                let mut e = Entry::new(kind, v.clone());
                e.host = Some(v);
                e
            }
            WidgetKind::Card => {
                let root = NSView::new(mtm);
                root.setTranslatesAutoresizingMaskIntoConstraints(false);
                let inner = new_stack(mtm, Orientation::Vertical);
                let mut e = Entry::new(kind, root);
                e.host = Some(Retained::into_super(inner));
                self.install_card_background(&mut e);
                e
            }
            WidgetKind::Splitter(o) => {
                let sv = workbench::splitter(mtm, o);
                let v: Retained<NSView> = Retained::into_super(sv);
                let mut e = Entry::new(kind, v.clone());
                e.host = Some(v);
                e.split = Some((SplitPane::Start, None));
                e
            }
            WidgetKind::Canvas => {
                let c = canvas::NuiCanvas::new(mtm, id, emit.clone());
                c.setTranslatesAutoresizingMaskIntoConstraints(false);
                let mut e = Entry::new(kind, Retained::into_super(c.clone()));
                e.hints.hexpand = true;
                e.hints.vexpand = true;
                e.canvas = Some(c);
                e
            }
            WidgetKind::TabView => {
                let t = workbench::tab_view(mtm);
                let mut e = Entry::new(kind, Retained::into_super(t.outer.clone()));
                e.tabs = Some(t);
                e
            }
            WidgetKind::Stack => {
                let v = NSView::new(mtm);
                v.setTranslatesAutoresizingMaskIntoConstraints(false);
                let mut e = Entry::new(kind, v.clone());
                e.host = Some(v);
                e
            }
            WidgetKind::ScrollArea => {
                let scroll = NSScrollView::new(mtm);
                scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
                scroll.setHasVerticalScroller(true);
                scroll.setAutohidesScrollers(true);
                scroll.setDrawsBackground(false);
                let doc = FlippedView::new(mtm);
                doc.setTranslatesAutoresizingMaskIntoConstraints(false);
                scroll.setDocumentView(Some(&doc));
                let clip = scroll.contentView();
                activate(vec![
                    doc.leadingAnchor().constraintEqualToAnchor(&clip.leadingAnchor()),
                    doc.topAnchor().constraintEqualToAnchor(&clip.topAnchor()),
                    doc.widthAnchor().constraintEqualToAnchor(&clip.widthAnchor()),
                    doc.heightAnchor().constraintGreaterThanOrEqualToAnchor(&clip.heightAnchor()),
                ]);
                let mut e = Entry::new(kind, Retained::into_super(scroll));
                e.host = Some(Retained::into_super(doc));
                e
            }
            WidgetKind::Label => {
                let l = NSTextField::labelWithString(&ns(""), mtm);
                l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                Entry::new(kind, Retained::into_super(Retained::into_super(l)))
            }
            WidgetKind::RichText => Entry::new(kind, Retained::into_super(Retained::into_super(rich::field(mtm)))),
            WidgetKind::Badge => {
                let b = NSBox::new(mtm);
                b.setBoxType(NSBoxType::Custom);
                b.setTitlePosition(NSTitlePosition::NoTitle);
                b.setBorderWidth(0.0);
                b.setCornerRadius(9.0);
                b.setContentViewMargins(NSSize::new(8.0, 2.0));
                let l = NSTextField::labelWithString(&ns(""), mtm);
                l.setFont(Some(&NSFont::boldSystemFontOfSize(11.0)));
                l.setAlignment(NSTextAlignment::Center);
                b.setContentView(Some(&l));
                b.setTranslatesAutoresizingMaskIntoConstraints(false);
                let mut e = Entry::new(kind, Retained::into_super(b));
                e.label = Some(l);
                e.hints.halign = Align::Start;
                self.apply_tone(&mut e, Tone::Neutral);
                e
            }
            WidgetKind::Button => {
                let em = emit.clone();
                let t = self.target(move |_| em(UiEvent::Clicked(id)));
                let b = unsafe { NSButton::buttonWithTitle_target_action(&ns(""), Some(&t), Some(sel!(fire:)), mtm) };
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(b)));
                e.retain.push(Retained::into_super(t));
                e.hints.halign = Align::Start;
                e
            }
            WidgetKind::LineEdit => {
                let f = NSTextField::textFieldWithString(&ns(""), mtm);
                let em = emit.clone();
                let d = TextDelegate::new(mtm, move |s| em(UiEvent::TextChanged(id, s)));
                unsafe { f.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*d))) };
                let em = emit.clone();
                let t = self.target(move |_| em(UiEvent::Activated(id)));
                unsafe {
                    f.setTarget(Some(&t));
                    f.setAction(Some(sel!(fire:)));
                }
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(f)));
                e.retain.push(Retained::into_super(d));
                e.retain.push(Retained::into_super(t));
                e
            }
            WidgetKind::PasswordField => {
                let f = NSSecureTextField::new(mtm);
                let em = emit.clone();
                let d = TextDelegate::new(mtm, move |s| em(UiEvent::TextChanged(id, s)));
                unsafe { f.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*d))) };
                let em = emit.clone();
                let t = self.target(move |_| em(UiEvent::Activated(id)));
                unsafe {
                    f.setTarget(Some(&t));
                    f.setAction(Some(sel!(fire:)));
                }
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(Retained::into_super(f))));
                e.retain.push(Retained::into_super(d));
                e.retain.push(Retained::into_super(t));
                e
            }
            WidgetKind::SearchField => {
                let f = NSSearchField::new(mtm);
                f.setSendsSearchStringImmediately(true);
                let em = emit.clone();
                let t = self.target(move |sender| {
                    if let Some(f) = sender.and_then(|s| s.downcast_ref::<NSTextField>()) {
                        em(UiEvent::TextChanged(id, f.stringValue().to_string()));
                    }
                });
                unsafe {
                    f.setTarget(Some(&t));
                    f.setAction(Some(sel!(fire:)));
                }
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(Retained::into_super(f))));
                e.retain.push(Retained::into_super(t));
                e
            }
            WidgetKind::Switch => {
                let s = NSSwitch::new(mtm);
                let em = emit.clone();
                let t = self.target(move |sender| {
                    if let Some(s) = sender.and_then(|s| s.downcast_ref::<NSSwitch>()) {
                        em(UiEvent::Toggled(id, s.state() == NSControlStateValueOn));
                    }
                });
                unsafe {
                    s.setTarget(Some(&t));
                    s.setAction(Some(sel!(fire:)));
                }
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(s)));
                e.retain.push(Retained::into_super(t));
                e.hints.halign = Align::Start;
                e
            }
            WidgetKind::ProgressBar => {
                let p = NSProgressIndicator::new(mtm);
                p.setStyle(NSProgressIndicatorStyle::Bar);
                p.setIndeterminate(false);
                p.setMinValue(0.0);
                p.setMaxValue(1.0);
                Entry::new(kind, Retained::into_super(p))
            }
            WidgetKind::Icon => {
                let iv = NSImageView::new(mtm);
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(iv)));
                e.hints.halign = Align::Start;
                e
            }
            WidgetKind::Separator => {
                let b = NSBox::new(mtm);
                b.setBoxType(NSBoxType::Separator);
                Entry::new(kind, Retained::into_super(b))
            }
            WidgetKind::Spacer => Entry::new(kind, NSView::new(mtm)),
            WidgetKind::TextEdit
            | WidgetKind::Image
            | WidgetKind::ComboBox
            | WidgetKind::Segmented
            | WidgetKind::ItemList => {
                let b = match kind {
                    WidgetKind::TextEdit => extra::text_edit(mtm, id, emit),
                    WidgetKind::Image => extra::image(mtm),
                    WidgetKind::ComboBox => extra::combo(mtm, id, emit),
                    WidgetKind::Segmented => extra::segmented(mtm, id, emit),
                    _ => extra::item_list(mtm, id, emit),
                };
                let mut e = Entry::new(kind, b.view);
                e.inner = b.inner;
                e.retain = b.retain;
                e.source = b.source;
                if kind == WidgetKind::Segmented || kind == WidgetKind::ComboBox {
                    e.hints.halign = Align::Start;
                }
                e
            }
        };
        entry.view.setTranslatesAutoresizingMaskIntoConstraints(false);
        look::apply_ui_font(&entry.view);
        self.entries.borrow_mut().insert(id, entry);
    }

    // ── Cartes ───────────────────────────────────────────────────────────

    /// (Ré)installe le fond d'une carte selon son matériau.
    fn install_card_background(&self, e: &mut Entry) {
        let mtm = self.mtm;
        let inner = e.host.clone().unwrap();
        deactivate(&e.bg_constraints);
        e.bg_constraints.clear();
        inner.removeFromSuperview();
        if let Some(old) = e.bg.take() {
            old.removeFromSuperview();
        }
        let root = e.view.clone();
        let bg: Retained<NSView> = match e.material {
            NativeMaterial::LiquidGlass(style) if self.major >= 26 => {
                let g = NSGlassEffectView::new(mtm);
                g.setStyle(match style {
                    GlassStyle::Regular => NSGlassEffectViewStyle::Regular,
                    GlassStyle::Clear => NSGlassEffectViewStyle::Clear,
                });
                g.setCornerRadius(e.radius.max(16.0));
                if let Some(t) = e.tint {
                    g.setTintColor(Some(&color(t)));
                }
                g.setContentView(Some(&inner));
                Retained::into_super(g)
            }
            NativeMaterial::Vibrancy(kind) => {
                let v = NSVisualEffectView::new(mtm);
                v.setMaterial(match kind {
                    VibrancyKind::Sidebar => NSVisualEffectMaterial::Sidebar,
                    VibrancyKind::WindowBackground => NSVisualEffectMaterial::WindowBackground,
                    VibrancyKind::HudWindow => NSVisualEffectMaterial::HUDWindow,
                    VibrancyKind::Popover => NSVisualEffectMaterial::Popover,
                    VibrancyKind::Menu => NSVisualEffectMaterial::Menu,
                });
                v.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
                v.setState(NSVisualEffectState::FollowsWindowActiveState);
                v.setWantsLayer(true);
                #[cfg(target_os = "macos")]
                if let Some(layer) = v.layer() {
                    layer.setCornerRadius(e.radius);
                    layer.setMasksToBounds(true);
                }
                v.addSubview(&inner);
                Retained::into_super(v)
            }
            _ => {
                // Carte standard : boîte remplie, comme les groupes des Réglages.
                let b = NSBox::new(mtm);
                b.setBoxType(NSBoxType::Custom);
                b.setTitlePosition(NSTitlePosition::NoTitle);
                b.setBorderWidth(0.0);
                b.setCornerRadius(e.radius);
                let fill = match e.tint {
                    Some(t) => color(t),
                    None if self.major >= 14 => NSColor::quaternarySystemFillColor(),
                    None => NSColor::controlBackgroundColor(),
                };
                b.setFillColor(&fill);
                root.addSubview(&b);
                root.addSubview(&inner);
                e.bg_constraints.extend(pin_edges(&inner, &root));
                e.bg_constraints.extend(pin_edges(&b, &root));
                e.bg = Some(Retained::into_super(b));
                return;
            }
        };
        root.addSubview(&bg);
        e.bg_constraints.extend(pin_edges(&bg, &root));
        e.bg_constraints.extend(pin_edges(&inner, &bg));
        e.bg = Some(bg);
    }

    // ── Propriétés ───────────────────────────────────────────────────────

    fn apply_tone(&self, e: &mut Entry, t: Tone) {
        e.tone = t;
        let c = tone_color(t);
        match e.kind {
            WidgetKind::Badge => {
                if let Some(b) = e.view.downcast_ref::<NSBox>() {
                    let fill = if t == Tone::Neutral { NSColor::quaternaryLabelColor() } else { c.colorWithAlphaComponent(0.2) };
                    b.setFillColor(&fill);
                }
                if let Some(l) = &e.label {
                    l.setTextColor(Some(&c));
                }
            }
            WidgetKind::Label => {
                if let Some(l) = e.view.downcast_ref::<NSTextField>() {
                    l.setTextColor(Some(&c));
                }
            }
            WidgetKind::Icon => {
                if let Some(i) = e.view.downcast_ref::<NSImageView>() {
                    i.setContentTintColor(if t == Tone::Neutral { None } else { Some(&c) });
                }
            }
            // macOS : les jauges suivent toujours l'accent de l'utilisateur.
            _ => {}
        }
    }

    fn set_prop(&self, id: WidgetId, prop: Prop) {
        if accessibility::handles(&prop) {
            let entries = self.entries.borrow();
            let Some(e) = entries.get(&id) else { return };
            let view: Retained<NSView> = match (&e.canvas, &e.inner) {
                (Some(c), _) => Retained::into_super(c.clone()),
                (None, Some(i)) => i.clone(),
                _ => e.view.clone(),
            };
            let label = match &prop {
                Prop::AccessibleLabelledBy(Some(l)) => entries.get(l).map(|l| l.view.clone()),
                _ => None,
            };
            let kind = e.kind;
            drop(entries);
            accessibility::apply(kind, &view, &prop, label.as_deref());
            return;
        }
        let mut entries = self.entries.borrow_mut();
        let Some(e) = entries.get_mut(&id) else { return };
        let prop = if e.more.is_some() {
            match more::set_prop(self.mtm, e, id, prop, &self.emitter()) {
                Ok(()) => return,
                Err(p) => p,
            }
        } else {
            prop
        };
        if more::set_layer_prop(e, &prop) {
            return;
        }
        let v = e.view.clone();
        let win = e.window.clone();

        match prop {
            Prop::MaxWidth(px) => {
                if let Some(c) = e.max_width.take() {
                    deactivate(&[c]);
                }
                if px > 0 {
                    let c = v.widthAnchor().constraintLessThanOrEqualToConstant(px as f64);
                    e.max_width = activate(vec![c]).pop();
                }
            }
            Prop::ContextMenu(m) => more::set_context_menu(self.mtm, e, id, m, &self.emitter()),
            Prop::ButtonMenu(m) => more::set_button_menu(self.mtm, e, id, m, &self.emitter()),
            Prop::Clickable(true) if !e.clickable => {
                e.clickable = true;
                more::set_clickable(self.mtm, e, id, &self.emitter());
            }
            Prop::BackEnabled(on) => {
                if let Some(w) = win {
                    drop(entries);
                    w.set_back_enabled(on);
                }
            }
            Prop::WindowShortcuts(list) => {
                if let Some(w) = win {
                    w.set_shortcuts(list);
                }
            }
            Prop::Toast { text, tone } => {
                if let Some(w) = win {
                    drop(entries);
                    w.toast(&text, tone);
                }
            }
            Prop::StackTransition(_)
            | Prop::Clickable(_)
            | Prop::Opacity(_)
            | Prop::Translation { .. }
            | Prop::Scale { .. }
            | Prop::TransformOrigin { .. }
            | Prop::Foreground(_)
            | Prop::Background(_)
            | Prop::Border(_)
            | Prop::TreeItems(_)
            | Prop::SelectedItem(_)
            | Prop::Range { .. }
            | Prop::Digits(_)
            | Prop::Date(_)
            | Prop::Expanded(_)
            | Prop::Owner(_)
            | Prop::ContentButtons(_)
            | Prop::Closable(_)
            | Prop::InfoAction(_) => {}
            Prop::Text(t) if e.kind == WidgetKind::TextEdit => {
                if let Some(inner) = &e.inner {
                    extra::set_text_view(inner, &t);
                }
            }
            Prop::Text(t) => {
                if let Some(l) = &e.label {
                    l.setStringValue(&ns(&t));
                } else if let Some(b) = v.downcast_ref::<NSButton>() {
                    b.setTitle(&ns(&t));
                } else if let Some(f) = v.downcast_ref::<NSTextField>() {
                    if f.stringValue().to_string() != t {
                        f.setStringValue(&ns(&t));
                    }
                }
            }
            Prop::Title(t) => {
                if let Some(w) = win {
                    w.set_title(&t);
                }
            }
            Prop::Subtitle(t) => {
                if let Some(w) = win {
                    w.set_subtitle(&t);
                }
            }
            Prop::PageTitle(t) => {
                if let Some(w) = win {
                    w.set_page_title(&t);
                }
            }
            // macOS n'affiche pas de titre en tête de barre latérale.
            Prop::SidebarTitle(_) => {}
            Prop::Navigation { items, footer } => {
                drop(entries);
                if let Some(w) = win {
                    w.set_navigation(&items, &footer);
                }
            }
            Prop::SelectedNavigation(p) => {
                drop(entries);
                if let Some(w) = win {
                    w.select(&p);
                }
            }
            Prop::SidebarVisible(b) => {
                if let Some(w) = win {
                    w.set_sidebar_visible(b);
                }
            }
            Prop::ToolbarActions(a) => {
                if let Some(w) = win {
                    w.set_actions(&a);
                }
            }
            Prop::Search(p) => {
                if let Some(w) = win {
                    w.set_search(p.as_deref());
                }
            }
            Prop::CurrentPage(i) if e.kind == WidgetKind::TabView => {
                e.current_page = i;
                if let Some(t) = &e.tabs {
                    workbench::select(&t.view, &t.strip, i);
                }
            }
            Prop::Tabs(items) => {
                e.tab_items = items;
                if let Some(t) = &e.tabs {
                    let emit = self.emitter();
                    e.tab_targets = workbench::fill_strip(self.mtm, &t.strip, &e.tab_items, e.current_page, id, &emit);
                }
            }
            Prop::SplitKeep(keep) => {
                if let (Some((k, size)), Some(sv)) = (&mut e.split, v.downcast_ref::<NSSplitView>()) {
                    *k = keep;
                    workbench::set_keep(sv, keep);
                    if let Some(px) = *size {
                        if workbench::place(sv, keep, px) {
                            *size = None;
                        }
                    }
                }
            }
            Prop::SplitPosition(px) => {
                if let (Some((keep, size)), Some(sv)) = (&mut e.split, v.downcast_ref::<NSSplitView>()) {
                    *size = (!workbench::place(sv, *keep, px)).then_some(px);
                }
            }
            Prop::MenuBar(menus) => {
                *self.menus.borrow_mut() = Some((id, menus));
                drop(entries);
                self.install_menu();
            }
            Prop::Framed(f) => {
                if let (WidgetKind::TextEdit, Some(sc)) = (e.kind, v.downcast_ref::<NSScrollView>()) {
                    sc.setBorderType(if f { NSBorderType::BezelBorder } else { NSBorderType::NoBorder });
                }
            }
            Prop::Wrap(w) if e.kind == WidgetKind::TextEdit => {
                if let (Some(sc), Some(tv)) = (v.downcast_ref::<NSScrollView>(), e.inner.as_ref().and_then(|i| i.downcast_ref::<NSTextView>())) {
                    extra::set_text_wrap(sc, tv, w);
                }
            }
            Prop::CurrentPage(i) => {
                e.current_page = i;
                let pages = e.children.clone();
                drop(entries);
                let entries = self.entries.borrow();
                for (n, p) in pages.iter().enumerate() {
                    if let Some(pe) = entries.get(p) {
                        pe.view.setHidden(n != i);
                    }
                }
            }
            Prop::Placeholder(t) => {
                if let Some(f) = v.downcast_ref::<NSTextField>() {
                    f.setPlaceholderString(Some(&ns(&t)));
                }
            }
            Prop::Tooltip(t) => {
                let s = ns(&t);
                v.setToolTip(if t.is_empty() { None } else { Some(&s) });
            }
            Prop::Icon(icon) => {
                let img = look::icon_image(icon);
                if let Some(b) = v.downcast_ref::<NSButton>() {
                    b.setImage(img.as_deref());
                    b.setImagePosition(NSCellImagePosition::ImageLeading);
                } else if let Some(iv) = v.downcast_ref::<NSImageView>() {
                    iv.setImage(img.as_deref());
                }
            }
            Prop::IconSize(px) => {
                let cfg = NSImageSymbolConfiguration::configurationWithPointSize_weight(px as f64 * 0.8, unsafe { NSFontWeightRegular });
                if let Some(iv) = v.downcast_ref::<NSImageView>() {
                    iv.setSymbolConfiguration(Some(&cfg));
                    deactivate(&e.size_constraints);
                    e.size_constraints = activate(vec![
                        v.widthAnchor().constraintEqualToConstant(px as f64),
                        v.heightAnchor().constraintEqualToConstant(px as f64),
                    ]);
                } else if let Some(b) = v.downcast_ref::<NSButton>() {
                    b.setSymbolConfiguration(Some(&cfg));
                }
            }
            Prop::Value(x) => {
                if let Some(p) = v.downcast_ref::<NSProgressIndicator>() {
                    p.setDoubleValue(x.clamp(0.0, 1.0));
                }
            }
            Prop::Checked(c) => {
                let state = if c { NSControlStateValueOn } else { NSControlStateValueOff };
                if let Some(s) = v.downcast_ref::<NSSwitch>() {
                    s.setState(state);
                } else if let Some(b) = v.downcast_ref::<NSButton>() {
                    b.setState(state);
                }
            }
            Prop::Visible(b) => v.setHidden(!b),
            Prop::Enabled(b) => {
                if let Some(c) = v.downcast_ref::<NSControl>() {
                    c.setEnabled(b);
                }
            }
            Prop::Spacing(s) => {
                if let Some(st) = e.stack() {
                    st.setSpacing(s as f64);
                } else if let Some(g) = v.downcast_ref::<NSGridView>() {
                    g.setRowSpacing(s as f64);
                    g.setColumnSpacing(s as f64);
                }
            }
            Prop::RowSpacing(s) => {
                if let Some(g) = v.downcast_ref::<NSGridView>() {
                    g.setRowSpacing(s as f64);
                }
            }
            Prop::ColumnSpacing(s) => {
                if let Some(g) = v.downcast_ref::<NSGridView>() {
                    g.setColumnSpacing(s as f64);
                }
            }
            Prop::AnimatedChildren(a) => e.animated = a,
            Prop::Homogeneous(h) => {
                if let Some(st) = e.stack() {
                    st.setDistribution(if h { NSStackViewDistribution::FillEqually } else { NSStackViewDistribution::Fill });
                }
            }
            // Les marges d'un layout deviennent ses `edgeInsets`.
            Prop::Margins(m) | Prop::Padding(m) => {
                if let Some(st) = e.stack() {
                    st.setEdgeInsets(NSEdgeInsets { top: m.top as f64, left: m.left as f64, bottom: m.bottom as f64, right: m.right as f64 });
                    e.insets = m;
                    let children = e.children.clone();
                    drop(entries);
                    for c in children {
                        self.apply_fill(id, c);
                    }
                }
            }
            Prop::HExpand(b) => {
                e.hints.hexpand = b;
                drop(entries);
                self.refill(id);
            }
            Prop::VExpand(b) => {
                e.hints.vexpand = b;
                drop(entries);
                self.refill(id);
            }
            Prop::HAlign(a) => {
                e.hints.halign = a;
                if let Some(l) = v.downcast_ref::<NSTextField>() {
                    l.setAlignment(match a {
                        Align::Center => NSTextAlignment::Center,
                        Align::End => NSTextAlignment::Right,
                        _ => NSTextAlignment::Natural,
                    });
                }
                drop(entries);
                self.refill(id);
            }
            Prop::VAlign(a) => {
                e.hints.valign = a;
                drop(entries);
                self.refill(id);
            }
            Prop::MinSize { width, height } => {
                deactivate(&e.size_constraints);
                let mut c = Vec::new();
                if width > 0 {
                    c.push(v.widthAnchor().constraintGreaterThanOrEqualToConstant(width as f64));
                    let pref = v.widthAnchor().constraintEqualToConstant(width as f64);
                    pref.setPriority(500.0);
                    c.push(pref);
                }
                if height > 0 {
                    c.push(v.heightAnchor().constraintGreaterThanOrEqualToConstant(height as f64));
                }
                if let Some(w) = &win {
                    w.set_min_size(width as f64, height as f64);
                } else {
                    e.size_constraints = activate(c);
                }
            }
            Prop::DefaultSize { width, height } => {
                if let Some(w) = win {
                    w.set_default_size(width as f64, height as f64);
                }
            }
            Prop::GridCell { row, column, row_span, column_span } => {
                e.hints.cell = (column, row, column_span.max(1), row_span.max(1));
            }
            Prop::TextStyle(TextStyle::Monospace) if e.kind == WidgetKind::TextEdit => {
                if let Some(inner) = &e.inner {
                    extra::set_monospace(inner);
                }
            }
            Prop::TextStyle(s) => {
                e.text_style = s;
                if let Some(l) = v.downcast_ref::<NSTextField>() {
                    l.setFont(Some(&text_font(s)));
                }
                if e.kind == WidgetKind::RichText {
                    refresh_rich(e);
                }
            }
            Prop::Tone(t) => {
                self.apply_tone(e, t);
                if e.kind == WidgetKind::RichText {
                    refresh_rich(e);
                }
            }
            Prop::Spans(spans) => {
                e.spans = spans;
                refresh_rich(e);
            }
            Prop::Selectable(on) => {
                if let Some(l) = v.downcast_ref::<NSTextField>() {
                    l.setSelectable(on);
                }
            }
            Prop::ButtonStyle(s) => {
                if let Some(b) = v.downcast_ref::<NSButton>() {
                    match s {
                        ButtonStyle::Standard => {}
                        ButtonStyle::Accent => b.setBezelColor(Some(&NSColor::controlAccentColor())),
                        ButtonStyle::Flat => b.setBordered(false),
                        ButtonStyle::Link => {
                            b.setBordered(false);
                            b.setContentTintColor(Some(&NSColor::linkColor()));
                        }
                        ButtonStyle::Tonal => b.setBezelColor(Some(&NSColor::controlAccentColor().colorWithAlphaComponent(0.25))),
                        ButtonStyle::Destructive => b.setHasDestructiveAction(true),
                        ButtonStyle::Glass => {
                            if self.major >= 26 {
                                b.setBezelStyle(NSBezelStyle::Glass);
                            }
                        }
                    }
                }
            }
            Prop::Material(m) => {
                if e.kind == WidgetKind::Card && e.material != m {
                    e.material = m;
                    self.install_card_background(e);
                }
            }
            Prop::Tint(c) => {
                if e.kind == WidgetKind::Card {
                    e.tint = c;
                    self.install_card_background(e);
                }
            }
            Prop::CornerRadius(r) => {
                if e.kind == WidgetKind::Card {
                    e.radius = r as f64;
                    self.install_card_background(e);
                }
            }
            Prop::Wrap(w) => {
                if let Some(l) = v.downcast_ref::<NSTextField>() {
                    if w {
                        l.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
                        l.setUsesSingleLineMode(false);
                        l.setMaximumNumberOfLines(0);
                        l.setContentCompressionResistancePriority_forOrientation(250.0, NSLayoutConstraintOrientation::Horizontal);
                    } else {
                        l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                        l.setMaximumNumberOfLines(1);
                    }
                }
            }
            Prop::StyleClass(_) => {}
            // Traitées en tête de `set_prop` (accessibility.rs).
            Prop::AccessibleName(_) | Prop::AccessibleDescription(_) | Prop::AccessibleRole(_) | Prop::AccessibleLabelledBy(_) | Prop::AccessibleHidden(_) | Prop::AccessibleState(_) => {}
            Prop::Items(items) => extra::set_items(&v, &items),
            Prop::ListItems(items) => {
                if let (Some(inner), Some(src)) = (&e.inner, &e.source) {
                    extra::set_list_items(inner, src, &items);
                }
            }
            Prop::ListItemsSplice { index, remove, insert } => {
                if let (Some(inner), Some(src)) = (&e.inner, &e.source) {
                    extra::splice_list_items(inner, src, index, remove, &insert);
                }
            }
            Prop::SelectedIndex(i) => extra::set_selected(&v, e.inner.as_deref(), e.source.as_deref(), i),
            Prop::ImageData(img) => extra::set_image(self.mtm, &v, img.as_ref()),
            Prop::DrawOps(ops) => {
                if let Some(c) = &e.canvas {
                    c.set_ops(ops);
                }
            }
            Prop::CanvasFont(f) => {
                if let Some(c) = &e.canvas {
                    c.set_font(&f);
                }
            }
            Prop::Cursor(shape) => {
                if let Some(c) = &e.canvas {
                    c.set_cursor(shape);
                }
            }
            Prop::CapturedShortcuts(list) => {
                if let Some(c) = &e.canvas {
                    c.set_captured(list);
                }
            }
            Prop::CaretRect(..) => {}
            Prop::PopupMenu { menu, x, y } => {
                let target = e.inner.clone().unwrap_or_else(|| v.clone());
                drop(entries);
                self.popup_menu(id, &target, &menu, x, y);
                return;
            }
            Prop::AcceptDrops(true) => {
                let emit = self.emitter();
                if let Some(w) = &win {
                    w.accept_file_drops(Box::new(move |paths| emit(UiEvent::FilesDropped { id, row: None, paths })));
                } else if let (Some(src), Some(t)) = (&e.source, e.inner.as_deref().and_then(|i| i.downcast_ref::<NSTableView>())) {
                    *objc2::DefinedClass::ivars(&**src).on_drop.borrow_mut() = Some(Box::new(move |d| match d {
                        classes::Dropped::Row { from, to } => emit(UiEvent::RowDropped { id, from, to }),
                        classes::Dropped::Files { row, paths } => emit(UiEvent::FilesDropped { id, row, paths }),
                    }));
                    let types = objc2_foundation::NSArray::from_slice(&[unsafe { objc2_app_kit::NSPasteboardTypeFileURL }, unsafe { objc2_app_kit::NSPasteboardTypeString }]);
                    t.registerForDraggedTypes(&types);
                    t.setDraggingSourceOperationMask_forLocal(objc2_app_kit::NSDragOperation::Move, true);
                }
            }
            Prop::AcceptDrops(false) | Prop::FollowEnd(false) | Prop::ReportViewport(false) => {}
            Prop::ReportViewport(true) => {
                if let Some(s) = v.downcast_ref::<objc2_app_kit::NSScrollView>() {
                    if !e.reports_viewport {
                        e.reports_viewport = true;
                        workbench::report_viewport(s, id, self.emitter());
                    }
                }
            }
            Prop::ScrollOffset(y) => {
                if let Some(s) = v.downcast_ref::<objc2_app_kit::NSScrollView>() {
                    workbench::scroll_to(s, y);
                }
            }
            Prop::FollowEnd(true) => {
                if let Some(s) = v.downcast_ref::<objc2_app_kit::NSScrollView>() {
                    workbench::follow_end(s);
                }
            }
            Prop::Compact(on) => {
                if let Some(t) = e.inner.as_deref().and_then(|i| i.downcast_ref::<NSTableView>()) {
                    t.setRowHeight(if on { 22.0 } else { 26.0 });
                }
            }
            Prop::Focus => match &e.canvas {
                Some(c) => c.focus(),
                None => {
                    if let Some(w) = v.window() {
                        w.makeFirstResponder(Some(&v));
                    }
                }
            },
        }
    }

    // ── Mise en page ─────────────────────────────────────────────────────

    fn refill(&self, child: WidgetId) {
        let parent = self.entries.borrow().get(&child).and_then(|e| e.parent);
        if let Some(p) = parent {
            self.apply_fill(p, child);
        }
    }

    /// Traduit remplir/étendre/aligner en contraintes Auto Layout.
    fn apply_fill(&self, parent: WidgetId, child: WidgetId) {
        let mut entries = self.entries.borrow_mut();
        let Some(p) = entries.get(&parent) else { return };
        let Some(stack) = p.stack().map(|s| s.retain()) else { return };
        let ins = p.insets;
        let Some(c) = entries.get_mut(&child) else { return };
        deactivate(&c.parent_constraints);
        let v = c.view.clone();
        let h = c.hints;
        let spacer = c.kind == WidgetKind::Spacer;
        let container = is_container(c.kind);
        let mut cons = Vec::new();
        if stack.orientation() == NSUserInterfaceLayoutOrientation::Vertical {
            match h.halign {
                Align::Fill => cons.push(v.widthAnchor().constraintEqualToAnchor_constant(&stack.widthAnchor(), -((ins.left + ins.right) as f64))),
                Align::Start => cons.push(v.leadingAnchor().constraintEqualToAnchor_constant(&stack.leadingAnchor(), ins.left as f64)),
                Align::End => cons.push(v.trailingAnchor().constraintEqualToAnchor_constant(&stack.trailingAnchor(), -(ins.right as f64))),
                Align::Center => {}
            }
            let hug = if h.vexpand || spacer { HUG_LOW } else { HUG_HIGH };
            v.setContentHuggingPriority_forOrientation(hug, NSLayoutConstraintOrientation::Vertical);
        } else {
            match h.valign {
                Align::Fill if container => cons.push(v.heightAnchor().constraintEqualToAnchor_constant(&stack.heightAnchor(), -((ins.top + ins.bottom) as f64))),
                Align::Start => cons.push(v.topAnchor().constraintEqualToAnchor_constant(&stack.topAnchor(), ins.top as f64)),
                Align::End => cons.push(v.bottomAnchor().constraintEqualToAnchor_constant(&stack.bottomAnchor(), -(ins.bottom as f64))),
                _ => {}
            }
            let hug = if h.hexpand || spacer { HUG_LOW } else { HUG_HIGH };
            v.setContentHuggingPriority_forOrientation(hug, NSLayoutConstraintOrientation::Horizontal);
        }
        c.parent_constraints = activate(cons);
    }

    fn insert(&self, parent: WidgetId, child: WidgetId, index: usize) {
        let (pkind, host, win, cview, cell) = {
            let entries = self.entries.borrow();
            let (Some(p), Some(c)) = (entries.get(&parent), entries.get(&child)) else { return };
            (p.kind, p.host.clone(), p.window.clone(), c.view.clone(), c.hints.cell)
        };
        {
            let mut entries = self.entries.borrow_mut();
            if let Some(c) = entries.get_mut(&child) {
                c.parent = Some(parent);
            }
            if let Some(p) = entries.get_mut(&parent) {
                let i = index.min(p.children.len());
                p.children.insert(i, child);
            }
        }
        if let Some(w) = win {
            w.set_content(Some(&cview));
            return;
        }
        if pkind == WidgetKind::Flow {
            if let Some(p) = self.entries.borrow().get(&parent) {
                more::flow_insert(self.mtm, p, &cview, index);
            }
            return;
        }
        if pkind == WidgetKind::TabView {
            let tv = self.entries.borrow().get(&parent).and_then(|p| p.tabs.as_ref().map(|t| t.view.clone()));
            if let Some(tv) = tv {
                workbench::insert_tab(&tv, &cview, index);
            }
            return;
        }
        let Some(host) = host else { return };
        match pkind {
            WidgetKind::Overlay => {
                host.addSubview(&cview);
                let c = pin_edges(&cview, &host);
                if let Some(e) = self.entries.borrow_mut().get_mut(&child) {
                    e.parent_constraints = c;
                }
            }
            WidgetKind::Box(_) | WidgetKind::Card | WidgetKind::Expander | WidgetKind::Dialog | WidgetKind::Popover => {
                if let Some(s) = host.downcast_ref::<NSStackView>() {
                    s.insertArrangedSubview_atIndex(&cview, index as _);
                }
                self.apply_fill(parent, child);
                let animated = self.entries.borrow().get(&parent).map(|p| p.animated).unwrap_or(false);
                if animated && host.window().is_some() {
                    appear(&cview, &host);
                }
            }
            WidgetKind::Splitter(_) => {
                if let Some(sv) = host.downcast_ref::<NSSplitView>() {
                    workbench::insert_split(sv, &cview, index);
                    let split = self.entries.borrow().get(&parent).and_then(|p| p.split);
                    if let Some((keep, size)) = split {
                        workbench::set_keep(sv, keep);
                        if let Some(px) = size {
                            if workbench::place(sv, keep, px) {
                                if let Some(p) = self.entries.borrow_mut().get_mut(&parent) {
                                    p.split = Some((keep, None));
                                }
                            }
                        }
                    }
                }
            }
            WidgetKind::Stack => {
                host.addSubview(&cview);
                let c = pin_edges(&cview, &host);
                let current = self.entries.borrow().get(&parent).map(|p| p.current_page).unwrap_or(0);
                let n = self.entries.borrow().get(&parent).map(|p| p.children.iter().position(|x| *x == child).unwrap_or(0)).unwrap_or(0);
                cview.setHidden(n != current);
                if let Some(e) = self.entries.borrow_mut().get_mut(&child) {
                    e.parent_constraints = c;
                }
            }
            WidgetKind::ScrollArea => {
                for s in host.subviews().iter() {
                    s.removeFromSuperview();
                }
                host.addSubview(&cview);
                let c = pin_edges(&cview, &host);
                if let Some(e) = self.entries.borrow_mut().get_mut(&child) {
                    e.parent_constraints = c;
                }
            }
            WidgetKind::Grid => {
                if let Some(g) = host.downcast_ref::<NSGridView>() {
                    let (col, row, cs, rs) = cell;
                    while g.numberOfRows() <= (row + rs - 1) as isize {
                        g.addRowWithViews(&objc2_foundation::NSArray::new());
                    }
                    while g.numberOfColumns() <= (col + cs - 1) as isize {
                        g.addColumnWithViews(&objc2_foundation::NSArray::new());
                    }
                    g.cellAtColumnIndex_rowIndex(col as isize, row as isize).setContentView(Some(&cview));
                    if cs > 1 || rs > 1 {
                        g.mergeCellsInHorizontalRange_verticalRange(
                            objc2_foundation::NSRange::new(col as usize, cs as usize),
                            objc2_foundation::NSRange::new(row as usize, rs as usize),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn remove(&self, parent: WidgetId, child: WidgetId) {
        let flow = {
            let entries = self.entries.borrow();
            match (entries.get(&parent), entries.get(&child)) {
                (Some(p), Some(c)) if p.kind == WidgetKind::Flow => {
                    more::flow_remove(self.mtm, p, &c.view);
                    true
                }
                _ => false,
            }
        };
        if flow {
            let mut entries = self.entries.borrow_mut();
            if let Some(p) = entries.get_mut(&parent) {
                p.children.retain(|c| *c != child);
            }
            if let Some(c) = entries.get_mut(&child) {
                c.parent = None;
            }
            return;
        }
        let mut entries = self.entries.borrow_mut();
        let pwin = entries.get(&parent).and_then(|p| p.window.clone());
        let ptabs = entries.get(&parent).and_then(|p| p.tabs.as_ref().map(|t| t.view.clone()));
        if let Some(p) = entries.get_mut(&parent) {
            p.children.retain(|c| *c != child);
        }
        let Some(c) = entries.get_mut(&child) else { return };
        deactivate(&c.parent_constraints);
        c.parent_constraints.clear();
        c.parent = None;
        let v = c.view.clone();
        drop(entries);
        if let Some(w) = pwin {
            w.set_content(None);
        } else if let Some(tv) = ptabs {
            workbench::remove_tab(self.mtm, &tv, &v);
        } else if let Some(g) = unsafe { v.superview() }.and_then(|s| s.downcast::<NSGridView>().ok()) {
            if let Some(cell) = g.cellForView(&v) {
                cell.setContentView(None);
            }
        } else {
            v.removeFromSuperview();
        }
    }

    fn destroy(&self, id: WidgetId) {
        let e = self.entries.borrow_mut().remove(&id);
        if let Some(e) = e {
            more::hide(&e);
            if let Some(w) = &e.window {
                w.window.orderOut(None);
            }
        }
    }

    /// Remplit le menu contextuel en cours d'ouverture, ou ouvre `menu` au
    /// point `(x, y)` de `view` au tour suivant de la boucle (le suivi d'un
    /// menu est bloquant : pas pendant le traitement d'un évènement).
    fn popup_menu(&self, id: WidgetId, view: &NSView, menu: &Menu, x: f32, y: f32) {
        let mut targets = Vec::new();
        let opening = OPENING.with(|o| o.borrow().clone()).filter(|(w, _)| *w == id);
        match opening {
            Some((_, m)) => self.fill_menu(&m, &menu.entries, id, &mut targets),
            None => {
                let m = NSMenu::new(self.mtm);
                self.fill_menu(&m, &menu.entries, id, &mut targets);
                let view = view.retain();
                let block = RcBlock::new(move |_t: NonNull<NSTimer>| {
                    m.popUpMenuPositioningItem_atLocation_inView(None, NSPoint::new(x as f64, y as f64), Some(&view));
                });
                unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.0, false, &block) };
            }
        }
        *self.popup_targets.borrow_mut() = targets;
    }

    fn fill_menu(&self, menu: &NSMenu, entries: &[MenuEntry], window: WidgetId, targets: &mut Vec<Retained<Target>>) {
        let mtm = self.mtm;
        for e in entries {
            match e {
                MenuEntry::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
                MenuEntry::Submenu(m) => {
                    let sub = NSMenu::initWithTitle(NSMenu::alloc(mtm), &ns(&m.title));
                    self.fill_menu(&sub, &m.entries, window, targets);
                    let holder = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &ns(&m.title), None, &ns("")) };
                    holder.setSubmenu(Some(&sub));
                    menu.addItem(&holder);
                }
                MenuEntry::Item(it) => {
                    let emit = self.emitter();
                    let aid = it.id.clone();
                    let t = self.target(move |_| emit(UiEvent::ActionTriggered(window, aid.clone())));
                    let (key, mask) = it.shortcut.and_then(workbench::key_equivalent).unwrap_or((String::new(), NSEventModifierFlags::empty()));
                    let mi = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &ns(&it.title), Some(Target::action()), &ns(&key)) };
                    if !key.is_empty() {
                        mi.setKeyEquivalentModifierMask(mask);
                    }
                    unsafe { mi.setTarget(Some(&t)) };
                    mi.setEnabled(it.enabled);
                    menu.addItem(&mi);
                    targets.push(t);
                }
            }
        }
        // Les entrées grisées le restent : pas de validation automatique.
        menu.setAutoenablesItems(false);
    }

    /// Volets dont la poignée attendait une taille (volet gardé en fin).
    fn place_pending_splits(&self, w: &MacWindow) {
        if let Some(c) = w.window.contentView() {
            c.layoutSubtreeIfNeeded();
        }
        for e in self.entries.borrow_mut().values_mut() {
            if let (Some((keep, Some(px))), Some(sv)) = (e.split, e.view.downcast_ref::<NSSplitView>()) {
                if workbench::place(sv, keep, px) {
                    e.split = Some((keep, None));
                }
            }
        }
    }

    fn install_menu(&self) {
        let mtm = self.mtm;
        let name = NSProcessInfo::processInfo().processName().to_string();
        let bar = NSMenu::new(mtm);
        let item = |title: &str, action: Option<objc2::runtime::Sel>, key: &str| unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &ns(title), action, &ns(key))
        };
        let submenu = |title: &str, items: Vec<Retained<NSMenuItem>>| {
            let m = NSMenu::initWithTitle(NSMenu::alloc(mtm), &ns(title));
            for i in items {
                m.addItem(&i);
            }
            let holder = item(title, None, "");
            holder.setSubmenu(Some(&m));
            bar.addItem(&holder);
            m
        };
        let sep = || NSMenuItem::separatorItem(mtm);
        submenu(
            &name,
            vec![
                item(&format!("À propos de {name}"), Some(sel!(orderFrontStandardAboutPanel:)), ""),
                sep(),
                item(&format!("Masquer {name}"), Some(sel!(hide:)), "h"),
                sep(),
                item(&format!("Quitter {name}"), Some(sel!(terminate:)), "q"),
            ],
        );
        let edit = submenu(
            "Édition",
            vec![
                item("Annuler", Some(sel!(undo:)), "z"),
                item("Rétablir", Some(sel!(redo:)), "Z"),
                sep(),
                item("Couper", Some(sel!(cut:)), "x"),
                item("Copier", Some(sel!(copy:)), "c"),
                item("Coller", Some(sel!(paste:)), "v"),
                item("Tout sélectionner", Some(sel!(selectAll:)), "a"),
            ],
        );
        // Menus de l'application ; un menu « Édition » complète le menu
        // standard (Annuler, Copier… restent gérés par AppKit).
        let mut targets = Vec::new();
        if let Some((window, menus)) = self.menus.borrow().clone() {
            for m in &menus {
                if m.title == "Édition" || m.title == "Edit" {
                    edit.addItem(&sep());
                    self.fill_menu(&edit, &m.entries, window, &mut targets);
                } else {
                    let menu = submenu(&m.title, vec![]);
                    self.fill_menu(&menu, &m.entries, window, &mut targets);
                }
            }
        }
        *self.menu_targets.borrow_mut() = targets;
        let view = submenu("Présentation", vec![item("Afficher la barre latérale", Some(sel!(toggleSidebar:)), "s"), item("Plein écran", Some(sel!(toggleFullScreen:)), "f")]);
        for i in view.itemArray().iter() {
            i.setKeyEquivalentModifierMask(NSEventModifierFlags::Control | NSEventModifierFlags::Command);
        }
        let windows = submenu("Fenêtre", vec![item("Réduire", Some(sel!(performMiniaturize:)), "m"), item("Zoom", Some(sel!(performZoom:)), "")]);
        self.app.setMainMenu(Some(&bar));
        self.app.setWindowsMenu(Some(&windows));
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
        };
        NSFont::preferredFontForTextStyle_options(style, &NSDictionary::new())
    }
}

impl Backend for AppKitBackend {
    fn appearance(&self) -> nativeui_platform::Appearance {
        more::appearance(&self.app)
    }

    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        Ok(more::open_uri(uri)?)
    }

    fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        Ok(more::notify(title, body)?)
    }

    fn announce(&self, source: Option<WidgetId>, text: &str, politeness: nativeui_platform::Politeness) -> PlatformResult<()> {
        let view = source.and_then(|id| self.entries.borrow().get(&id).map(|e| e.view.clone()));
        accessibility::announce(self.mtm, view.as_deref(), text, politeness);
        Ok(())
    }

    fn locale(&self) -> String {
        more::locale()
    }

    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        canvas::clipboard_set(text);
        Ok(())
    }

    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        callback(canvas::clipboard_get());
        Ok(())
    }

    fn capabilities(&self) -> Capabilities {
        use NativeMaterial as N;
        let mut surface = vec![
            N::Vibrancy(VibrancyKind::Sidebar),
            N::Vibrancy(VibrancyKind::WindowBackground),
            N::Vibrancy(VibrancyKind::HudWindow),
            N::Vibrancy(VibrancyKind::Popover),
            N::Vibrancy(VibrancyKind::Menu),
        ];
        if self.major >= 26 {
            surface.insert(0, N::LiquidGlass(GlassStyle::Regular));
            surface.insert(1, N::LiquidGlass(GlassStyle::Clear));
        }
        let v = NSProcessInfo::processInfo().operatingSystemVersion();
        Capabilities {
            platform: Platform::MacOS,
            os_version: OsVersion::new(v.majorVersion as u32, v.minorVersion as u32, v.patchVersion as u32),
            toolkit: format!("AppKit (macOS {}.{})", v.majorVersion, v.minorVersion),
            // Le fond de fenêtre standard est celui du système ; la barre
            // latérale reçoit son matériau d'AppKit directement.
            window_materials: vec![],
            surface_materials: surface,
            sidebar_collapse: SidebarCollapse::Hide,
            features: Default::default(),
            // Compilé en CI ; pas encore lancé sur un Mac.
            validation: Validation::Compiles,
        }
        .with_supported(&[
            C::Widgets,
            C::Windows,
            C::MessageDialogs,
            C::FileDialogs,
            C::ClipboardWrite,
            C::ClipboardRead,
            C::OpenUri,
            C::SystemAppearance,
            C::Timers,
            C::Canvas,
            C::NativeBlur,
            C::SystemNotifications,
            C::Trash,
            C::RevealInFileManager,
            C::WindowCapture,
            C::AdaptiveSidebar,
            C::ContextMenus,
            C::FileDrop,
            C::RichText,
            C::ViewportEvents,
            C::IncrementalLists,
            C::AccessibilityAnnouncements,
        ])
        .with(C::Accessibility, Support::partial("AccessibleHidden ne retire que la vue (pas son sous-arbre) ; états occupé et invalide non exposés"))
        .with(C::CanvasIme, Support::partial("texte final seulement : NSTextInputClient non implémenté"))
        .with(C::NativeAnimations, Support::partial("changement de page instantané (choix volontaire)"))
        .with(C::WidgetBounds, Support::unsupported("Backend::bounds pas encore implémenté pour AppKit"))
    }

    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
        SINK.with(|s| *s.borrow_mut() = Some(self.emitter()));
    }

    fn apply(&self, mutation: Mutation) {
        match mutation {
            Mutation::Create { id, kind } => self.create(id, kind),
            Mutation::Set { id, prop } => self.set_prop(id, prop),
            Mutation::Insert { parent, child, index } => self.insert(parent, child, index),
            Mutation::Remove { parent, child } => self.remove(parent, child),
            Mutation::Destroy { id } => self.destroy(id),
            Mutation::Present { window } if self.is_popup(window) => {
                let entries = self.entries.borrow();
                let Some(e) = entries.get(&window) else { return };
                let owner = more::owner(e);
                let anchor = owner.and_then(|o| entries.get(&o)).map(|o| o.view.clone());
                let owner_window = anchor.as_ref().and_then(|a| a.window()).or_else(|| {
                    entries.values().find_map(|x| x.window.as_ref().map(|w| w.window.clone()))
                });
                more::present(e, owner_window, anchor);
            }
            Mutation::Close { window } if self.is_popup(window) => {
                if let Some(e) = self.entries.borrow().get(&window) {
                    more::hide(e);
                }
            }
            Mutation::Present { window } => {
                let w = self.entries.borrow().get(&window).and_then(|e| e.window.clone());
                if let Some(w) = w {
                    w.present();
                    self.place_pending_splits(&w);
                }
            }
            Mutation::Close { window } => {
                let w = self.entries.borrow().get(&window).and_then(|e| e.window.clone());
                if let Some(w) = w {
                    w.window.orderOut(None);
                }
            }
        }
    }

    fn set_color_scheme(&self, scheme: ColorScheme) {
        let name = match scheme {
            ColorScheme::System => None,
            ColorScheme::Light => Some(unsafe { NSAppearanceNameAqua }),
            ColorScheme::Dark => Some(unsafe { NSAppearanceNameDarkAqua }),
        };
        let appearance = name.and_then(NSAppearance::appearanceNamed);
        self.app.setAppearance(appearance.as_deref());
        (self.emitter())(UiEvent::Appearance(more::appearance(&self.app)));
    }

    /// Convention macOS : l'accent est choisi par l'utilisateur dans les
    /// Réglages Système ; une app ne le remplace pas à l'exécution.
    fn set_accent_color(&self, _color: Option<Color>) {}

    fn run(&self) {
        self.install_menu();
        #[allow(deprecated)]
        self.app.activateIgnoringOtherApps(true);
        self.app.run();
    }

    fn quit(&self) {
        self.app.stop(None);
        // `stop:` n'agit qu'au prochain événement : on en poste un.
        if let Some(ev) = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined,
            NSPoint::new(0.0, 0.0),
            NSEventModifierFlags::empty(),
            0.0,
            0,
            None,
            0,
            0,
            0,
        ) {
            self.app.postEvent_atStart(&ev, true);
        }
    }

    fn show_dialog(&self, parent: Option<WidgetId>, dialog: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        system::show_dialog(self.mtm, self.parent_window(parent), dialog, done);
        Ok(())
    }

    fn show_file_dialog(&self, parent: Option<WidgetId>, dialog: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        system::show_file_dialog(self.mtm, self.parent_window(parent), dialog, done);
        Ok(())
    }

    fn move_to_trash(&self, path: &Path) -> PlatformResult<()> {
        Ok(system::move_to_trash(path)?)
    }

    fn reveal_in_file_manager(&self, path: &Path) -> PlatformResult<()> {
        Ok(system::reveal(path)?)
    }

    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        let key = self.next_timer.get();
        self.next_timer.set(key + 1);
        let cb = RefCell::new(callback);
        let timers = self.timers.clone();
        let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
            let keep = (cb.borrow_mut())();
            if !keep {
                unsafe { timer.as_ref().invalidate() };
                timers.borrow_mut().remove(&key);
            }
        });
        let timer = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_repeats_block(interval_ms.max(1) as f64 / 1000.0, true, &block)
        };
        self.timers.borrow_mut().insert(key, timer);
        TimerToken(key)
    }

    fn stop_timer(&self, token: TimerToken) {
        if let Some(t) = self.timers.borrow_mut().remove(&token.0) {
            t.invalidate();
        }
    }

    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        Arc::new(MainQueue)
    }

    fn grab_to_png(&self, window: WidgetId, path: &Path) -> PlatformResult<()> {
        let w = self.entries.borrow().get(&window).and_then(|e| e.window.clone()).ok_or("fenêtre inconnue")?;
        let content = w.window.contentView().ok_or("pas de contenu")?;
        // La vue de cadre inclut la barre de titre et la toolbar.
        let frame = unsafe { content.superview() }.unwrap_or(content);
        let bounds = frame.bounds();
        let rep = frame.bitmapImageRepForCachingDisplayInRect(bounds).ok_or("rendu impossible")?;
        frame.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
        let data = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }
            .ok_or("encodage PNG impossible")?;
        Ok(std::fs::write(path, data.to_vec())?)
    }
}

struct MainQueue;

impl Dispatcher for MainQueue {
    fn invoke(&self, f: Box<dyn FnOnce() + Send + 'static>) {
        dispatch2::DispatchQueue::main().exec_async(f);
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
        let ctx = unsafe { ctx.as_ref() };
        ctx.setDuration(0.25);
        ctx.setAllowsImplicitAnimation(true);
        view.animator().setAlphaValue(1.0);
        host.layoutSubtreeIfNeeded();
    });
    NSAnimationContext::runAnimationGroup(&block);
}
