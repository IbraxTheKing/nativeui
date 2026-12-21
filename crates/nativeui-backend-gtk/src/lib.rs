//! # nativeui-backend-gtk — couche d'accès natif Linux
//!
//! Traduit les [`Mutation`] de la couche métier en widgets GTK 4 /
//! libadwaita, et remonte les signaux GTK sous forme de [`UiEvent`].
//!
//! Conventions GNOME : aucun matériau système n'existe sous GNOME, le
//! backend n'en annonce donc aucun et rien n'est émulé — les intentions
//! `Glass`/`Sidebar` se résolvent en apparence Adwaita standard. La
//! structure de fenêtre (barre latérale, header bar, recherche) suit les HIG
//! (voir `window.rs`).

mod accessibility;
mod canvas;
mod dnd;
mod extra;
mod menus;
mod rich;
mod more;
mod system;
mod tree;
mod vector;
mod window;
mod workbench;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, glib, graphene};

use nativeui_platform::{
    Align, Appearance, Backend, ButtonStyle, Capabilities, Color, ColorScheme, Dialog, DialogResponse, Dispatcher, EventSink,
    FileDialog, Margins, Menu, Mutation, Orientation, OsVersion, Platform, Prop, Rect, SidebarCollapse, StackTransition, TextStyle,
    TimerToken, Tone, UiEvent, WidgetId, WidgetKind,
};
use nativeui_platform::{Capability as C, PlatformResult, Support, Validation};
use std::collections::BTreeMap;

use more::Extra;

use window::GtkWindow;

const STYLE: &str = include_str!("style.css");

struct ButtonParts {
    image: gtk::Image,
    label: gtk::Label,
    content: gtk::Box,
}

struct Entry {
    kind: WidgetKind,
    widget: gtk::Widget,
    window: Option<Rc<GtkWindow>>,
    /// Pages d'un `Stack`, dans l'ordre.
    pages: Vec<gtk::Widget>,
    button: Option<ButtonParts>,
    /// Classe CSS courante par « catégorie » (style de texte, ton…).
    classes: HashMap<&'static str, Vec<&'static str>>,
    grid_cell: (i32, i32, i32, i32),
    /// Les nouveaux enfants apparaissent en fondu (`Prop::AnimatedChildren`).
    animated: bool,
    /// Widget interne (TextView d'un TextEdit…).
    inner: Option<gtk::Widget>,
    /// Bloque les événements pendant une modification programmatique.
    suppress: Rc<Cell<bool>>,
    /// État d'un `Splitter`.
    split: Option<Rc<workbench::SplitState>>,
    /// État d'un `Canvas`.
    canvas: Option<Rc<canvas::CanvasState>>,
    /// Glisser-déposer installé (`Prop::AcceptDrops`).
    drops: bool,
    /// Suivi de la fin installé (`Prop::FollowEnd`).
    follows: bool,
    /// Signalement de la partie visible installé (`Prop::ReportViewport`).
    reports_viewport: bool,
    /// État des nouveaux types de widgets.
    extra: Extra,
    /// `AdwClamp` posé autour du widget (largeur maximale).
    outer: Option<adw::Clamp>,
    /// Menu d'un bouton à menu.
    menu: Rc<RefCell<Option<Menu>>>,
    /// Menu contextuel (installé au premier `ContextMenu`).
    context: Option<Rc<RefCell<Option<Menu>>>>,
    /// Fournisseur CSS propre au widget (transformations animées).
    transform: Option<(gtk::CssProvider, Transform)>,
    owner: Option<WidgetId>,
    anchor: Option<WidgetId>,
    clickable: bool,
}

#[derive(Clone, Copy)]
struct Transform {
    tx: f64,
    ty: f64,
    sx: f64,
    sy: f64,
    ox: f64,
    oy: f64,
}

impl Default for Transform {
    fn default() -> Self {
        Self { tx: 0.0, ty: 0.0, sx: 1.0, sy: 1.0, ox: 0.5, oy: 0.5 }
    }
}

impl Entry {
    fn new(kind: WidgetKind, widget: gtk::Widget) -> Self {
        Self {
            kind,
            widget,
            window: None,
            pages: Vec::new(),
            button: None,
            classes: HashMap::new(),
            grid_cell: (0, 0, 1, 1),
            animated: false,
            inner: None,
            suppress: Rc::new(Cell::new(false)),
            split: None,
            canvas: None,
            drops: false,
            follows: false,
            reports_viewport: false,
            extra: Extra::None,
            outer: None,
            menu: Rc::new(RefCell::new(None)),
            context: None,
            transform: None,
            owner: None,
            anchor: None,
            clickable: false,
        }
    }

    /// Le widget tel que vu par son parent (avec son éventuel `AdwClamp`).
    fn root(&self) -> gtk::Widget {
        self.outer.clone().map(|c| c.upcast()).unwrap_or_else(|| self.widget.clone())
    }

    /// Remplace les classes d'une catégorie (ex. « tone ») par `new`.
    fn set_classes(&mut self, category: &'static str, new: Vec<&'static str>) {
        if let Some(old) = self.classes.remove(category) {
            for c in old {
                self.widget.remove_css_class(c);
            }
        }
        for c in &new {
            self.widget.add_css_class(c);
        }
        self.classes.insert(category, new);
    }
}

pub struct GtkBackend {
    entries: RefCell<HashMap<WidgetId, Entry>>,
    sink: Rc<RefCell<Option<EventSink>>>,
    /// Strictement positif pendant `apply` : les événements émis par GTK
    /// pendant ce temps sont différés (pas de ré-entrance dans le métier).
    applying: Rc<Cell<u32>>,
    main_loop: glib::MainLoop,
    timers: Rc<RefCell<HashMap<u64, glib::SourceId>>>,
    next_timer: Cell<u64>,
    accent_provider: gtk::CssProvider,
    dynamic_provider: gtk::CssProvider,
    /// Déclarations CSS par widget (padding, teinte, rayon…).
    dynamic_rules: RefCell<HashMap<WidgetId, HashMap<&'static str, String>>>,
}

impl GtkBackend {
    pub fn new() -> Result<Rc<Self>, String> {
        gtk::init().map_err(|e| format!("GTK indisponible : {e}"))?;
        adw::init().map_err(|e| format!("libadwaita indisponible : {e}"))?;
        let display = gdk::Display::default().ok_or("aucun affichage")?;

        let base = gtk::CssProvider::new();
        base.load_from_string(STYLE);
        gtk::style_context_add_provider_for_display(&display, &base, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        system::install_fonts();
        system::install_icons(&display);

        let accent_provider = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &display,
            &accent_provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
        let dynamic_provider = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &display,
            &dynamic_provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
        );

        Ok(Rc::new(Self {
            entries: RefCell::new(HashMap::new()),
            sink: Rc::new(RefCell::new(None)),
            applying: Rc::new(Cell::new(0)),
            main_loop: glib::MainLoop::new(None, false),
            timers: Rc::new(RefCell::new(HashMap::new())),
            next_timer: Cell::new(1),
            accent_provider,
            dynamic_provider,
            dynamic_rules: RefCell::new(HashMap::new()),
        }))
    }

    fn emitter(&self) -> Rc<dyn Fn(UiEvent)> {
        let sink = self.sink.clone();
        let applying = self.applying.clone();
        Rc::new(move |ev| {
            let s = sink.borrow().clone();
            let Some(s) = s else { return };
            if applying.get() > 0 {
                glib::idle_add_local_once(move || s(ev));
            } else {
                s(ev);
            }
        })
    }

    /// Accès à la fenêtre GTK (démo, tests d'intégration).
    pub fn open_search(&self, window: WidgetId, text: &str) {
        if let Some(Entry { window: Some(w), .. }) = self.entries.borrow().get(&window) {
            w.open_search(text);
        }
    }

    // ── Création ─────────────────────────────────────────────────────────

    fn create(&self, id: WidgetId, kind: WidgetKind) {
        let emit = self.emitter();
        let suppress = Rc::new(Cell::new(false));
        if let Some((w, x)) = more::create(kind, id, emit.clone(), suppress.clone()) {
            let mut e = Entry::new(kind, w);
            e.extra = x;
            e.suppress = suppress;
            e.widget.add_css_class(&format!("nui-w{}", id.0));
            self.entries.borrow_mut().insert(id, e);
            return;
        }
        if let Some((w, inner)) = extra::create(kind, id, emit.clone(), suppress.clone()) {
            let mut e = Entry::new(kind, w);
            e.inner = inner;
            e.suppress = suppress;
            e.widget.add_css_class(&format!("nui-w{}", id.0));
            self.entries.borrow_mut().insert(id, e);
            return;
        }
        let entry = match kind {
            WidgetKind::Canvas => {
                let (w, state) = canvas::canvas(id, emit.clone());
                let mut e = Entry::new(kind, w);
                e.canvas = Some(state);
                e
            }
            WidgetKind::Splitter(o) => {
                let (w, state) = workbench::splitter(o, id, emit.clone(), suppress.clone());
                let mut e = Entry::new(kind, w);
                e.split = Some(state);
                e.suppress = suppress.clone();
                e
            }
            WidgetKind::TabView => {
                let (w, inner) = workbench::tab_view(id, emit.clone(), suppress.clone());
                let mut e = Entry::new(kind, w);
                e.inner = Some(inner);
                e.suppress = suppress.clone();
                e
            }
            WidgetKind::Window => {
                let w = GtkWindow::new(id, emit.clone());
                let mut entry = Entry::new(kind, w.widget());
                entry.window = Some(w);
                entry
            }
            WidgetKind::Stack => {
                let s = gtk::Stack::new();
                s.set_transition_type(gtk::StackTransitionType::Crossfade);
                s.set_hhomogeneous(false);
                s.set_vhomogeneous(false);
                Entry::new(kind, s.upcast())
            }
            WidgetKind::Box(o) => {
                let b = gtk::Box::new(gtk_orientation(o), 0);
                Entry::new(kind, b.upcast())
            }
            WidgetKind::Grid => Entry::new(kind, gtk::Grid::new().upcast()),
            WidgetKind::Card => {
                let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
                b.add_css_class("card");
                Entry::new(kind, b.upcast())
            }
            WidgetKind::ScrollArea => {
                let s = gtk::ScrolledWindow::new();
                s.set_hscrollbar_policy(gtk::PolicyType::Never);
                s.set_propagate_natural_height(false);
                Entry::new(kind, s.upcast())
            }
            WidgetKind::Label => {
                let l = gtk::Label::new(None);
                l.set_xalign(0.0);
                Entry::new(kind, l.upcast())
            }
            WidgetKind::RichText => Entry::new(kind, rich::label().upcast()),
            WidgetKind::Badge => {
                let l = gtk::Label::new(None);
                l.add_css_class("nui-badge");
                l.set_halign(gtk::Align::Start);
                l.set_valign(gtk::Align::Center);
                let mut e = Entry::new(kind, l.upcast());
                e.set_classes("tone", vec!["nui-tone-neutral"]);
                e
            }
            WidgetKind::Button => {
                let button = gtk::Button::new();
                let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                content.set_halign(gtk::Align::Center);
                let image = gtk::Image::new();
                image.set_visible(false);
                let label = gtk::Label::new(None);
                label.set_visible(false);
                content.append(&image);
                content.append(&label);
                button.set_child(Some(&content));
                let e = emit.clone();
                let menu: Rc<RefCell<Option<Menu>>> = Rc::new(RefCell::new(None));
                let m = menu.clone();
                button.connect_clicked(move |b| {
                    let menu = m.borrow().clone();
                    match menu {
                        Some(menu) => system::popup_menu(b.upcast_ref(), id, e.clone(), &menu, -1.0, -1.0),
                        None => e(UiEvent::Clicked(id)),
                    }
                });
                let mut entry = Entry::new(kind, button.upcast());
                entry.button = Some(ButtonParts { image, label, content });
                entry.menu = menu;
                entry
            }
            WidgetKind::LineEdit => {
                let entry = gtk::Entry::new();
                let (e, s) = (emit.clone(), suppress.clone());
                entry.connect_changed(move |w| {
                    if !s.get() {
                        e(UiEvent::TextChanged(id, w.text().to_string()))
                    }
                });
                let e = emit.clone();
                entry.connect_activate(move |_| e(UiEvent::Activated(id)));
                let mut en = Entry::new(kind, entry.upcast());
                en.suppress = suppress.clone();
                en
            }
            WidgetKind::PasswordField => {
                let entry = gtk::PasswordEntry::new();
                entry.set_show_peek_icon(true);
                let (e, s) = (emit.clone(), suppress.clone());
                entry.connect_changed(move |w| {
                    if !s.get() {
                        e(UiEvent::TextChanged(id, w.text().to_string()))
                    }
                });
                let e = emit.clone();
                entry.connect_activate(move |_| e(UiEvent::Activated(id)));
                let mut en = Entry::new(kind, entry.upcast());
                en.suppress = suppress.clone();
                en
            }
            WidgetKind::SearchField => {
                let entry = gtk::SearchEntry::new();
                entry.set_search_delay(0);
                let (e, s) = (emit.clone(), suppress.clone());
                entry.connect_search_changed(move |w| {
                    if !s.get() {
                        e(UiEvent::TextChanged(id, w.text().to_string()))
                    }
                });
                let e = emit.clone();
                entry.connect_activate(move |_| e(UiEvent::Activated(id)));
                let mut en = Entry::new(kind, entry.upcast());
                en.suppress = suppress.clone();
                en
            }
            WidgetKind::Switch => {
                let s = gtk::Switch::new();
                s.set_valign(gtk::Align::Center);
                let (e, sup) = (emit.clone(), suppress.clone());
                s.connect_active_notify(move |w| {
                    if !sup.get() {
                        e(UiEvent::Toggled(id, w.is_active()))
                    }
                });
                let mut en = Entry::new(kind, s.upcast());
                en.suppress = suppress.clone();
                en
            }
            WidgetKind::ProgressBar => {
                let p = gtk::ProgressBar::new();
                
                p.set_valign(gtk::Align::Center);
                Entry::new(kind, p.upcast())
            }
            WidgetKind::Icon => {
                let i = gtk::Image::new();
                i.set_pixel_size(16);
                Entry::new(kind, i.upcast())
            }
            WidgetKind::Separator => {
                Entry::new(kind, gtk::Separator::new(gtk::Orientation::Horizontal).upcast())
            }
            WidgetKind::Spacer => Entry::new(kind, gtk::Box::new(gtk::Orientation::Horizontal, 0).upcast()),
            _ => unreachable!("géré par extra::create"),
        };
        entry.widget.add_css_class(&format!("nui-w{}", id.0));
        self.entries.borrow_mut().insert(id, entry);
    }

    // ── Propriétés ───────────────────────────────────────────────────────

    /// Propriétés des nouveaux widgets et nouvelles propriétés ; renvoie
    /// `true` si elle a été traitée.
    fn set_prop_more(&self, id: WidgetId, prop: &Prop) -> bool {
        let mut entries = self.entries.borrow_mut();
        let Some(e) = entries.get_mut(&id) else { return true };
        let w = e.widget.clone();
        let sup = e.suppress.clone();
        // Variantes propres aux nouveaux types.
        match (&e.extra, prop) {
            (Extra::Tree(t), Prop::TreeItems(items)) => {
                let (t, items) = (t.clone(), items.clone());
                drop(entries);
                t.set_items(items);
                return true;
            }
            (Extra::Tree(t), Prop::SelectedItem(i)) => {
                t.select(*i);
                return true;
            }
            (Extra::Dialog(d), Prop::Title(t)) => {
                d.dialog.set_title(t);
                return true;
            }
            (Extra::Dialog(d), Prop::ContentButtons(b)) => {
                let (d, b) = (d.clone(), b.clone());
                drop(entries);
                more::set_dialog_buttons(&d, id, &b, self.emitter());
                return true;
            }
            (Extra::Dialog(d), Prop::MinSize { width, .. }) => {
                if *width > 0 {
                    d.dialog.set_content_width(*width);
                }
                return true;
            }
            (Extra::Expander { title, .. }, Prop::Title(t)) => {
                title.set_label(t);
                return true;
            }
            (Extra::Expander { subtitle, .. }, Prop::Subtitle(t)) => {
                subtitle.set_label(t);
                subtitle.set_visible(!t.is_empty());
                return true;
            }
            (Extra::Expander { expander, .. }, Prop::Expanded(v)) => {
                sup.set(true);
                expander.set_expanded(*v);
                sup.set(false);
                return true;
            }
            (Extra::InfoBar(p), Prop::Title(t)) => {
                p.title.set_label(t);
                p.title.set_visible(!t.is_empty());
                return true;
            }
            (Extra::InfoBar(p), Prop::Text(t)) => {
                p.text.set_label(t);
                p.text.set_visible(!t.is_empty());
                return true;
            }
            (Extra::InfoBar(p), Prop::Tone(t)) => {
                p.icon.set_icon_name(Some(more::tone_icon(*t)));
                for c in ["nui-tone-neutral", "nui-tone-accent", "nui-tone-success", "nui-tone-warning", "nui-tone-error", "nui-tone-dim"] {
                    w.remove_css_class(c);
                }
                w.add_css_class(more::tone_class(*t));
                return true;
            }
            (Extra::InfoBar(p), Prop::Closable(v)) => {
                p.close.set_visible(*v);
                return true;
            }
            (Extra::InfoBar(p), Prop::InfoAction(a)) => {
                match a {
                    Some((aid, title)) => {
                        *p.action_id.borrow_mut() = aid.clone();
                        p.action.set_label(title);
                        p.action.set_visible(true);
                    }
                    None => p.action.set_visible(false),
                }
                return true;
            }
            (Extra::Date { button, calendar }, Prop::Date(d)) => {
                sup.set(true);
                match d {
                    Some((y, m, day)) => {
                        if let Ok(dt) = glib::DateTime::from_local(*y, *m as i32, *day as i32, 0, 0, 0.0) {
                            calendar.select_day(&dt);
                            button.set_label(&dt.format("%x").map(|s| s.to_string()).unwrap_or_default());
                        }
                    }
                    None => button.set_label("—"),
                }
                sup.set(false);
                return true;
            }
            (Extra::Flow { item_width }, Prop::MinSize { width, .. }) => {
                item_width.set(*width);
                let mut c = w.first_child();
                while let Some(ch) = c {
                    ch.set_size_request(*width, -1);
                    c = ch.next_sibling();
                }
                return true;
            }
            (Extra::Flow { .. }, Prop::Spacing(sp)) => {
                if let Some(f) = w.downcast_ref::<gtk::FlowBox>() {
                    f.set_row_spacing(*sp as u32);
                    f.set_column_spacing(*sp as u32);
                }
                return true;
            }
            (Extra::Popover { .. }, Prop::Owner(a)) => {
                e.anchor = Some(*a);
                return true;
            }
            (Extra::Dialog(_), Prop::Owner(o)) => {
                e.owner = Some(*o);
                return true;
            }
            _ => {}
        }
        // Valeurs des contrôles simples ajoutés.
        match prop {
            Prop::Range { min, max, step } => {
                if let Some(r) = w.dynamic_cast_ref::<gtk::Range>() {
                    sup.set(true);
                    r.set_range(*min, *max);
                    r.set_increments(*step, *step * 10.0);
                    sup.set(false);
                } else if let Some(sb) = w.downcast_ref::<gtk::SpinButton>() {
                    sup.set(true);
                    sb.set_range(*min, *max);
                    sb.set_increments(*step, *step * 10.0);
                    sup.set(false);
                }
                true
            }
            Prop::Value(v) if e.kind == WidgetKind::Slider || e.kind == WidgetKind::NumberField => {
                sup.set(true);
                if let Some(r) = w.dynamic_cast_ref::<gtk::Range>() {
                    r.set_value(*v);
                } else if let Some(sb) = w.downcast_ref::<gtk::SpinButton>() {
                    sb.set_value(*v);
                }
                sup.set(false);
                true
            }
            Prop::Digits(d) => {
                if let Some(sb) = w.downcast_ref::<gtk::SpinButton>() {
                    sb.set_digits(*d);
                }
                true
            }
            Prop::Checked(c) if e.kind == WidgetKind::CheckBox => {
                if let Some(cb) = w.downcast_ref::<gtk::CheckButton>() {
                    sup.set(true);
                    cb.set_active(*c);
                    sup.set(false);
                }
                true
            }
            Prop::Text(t) if e.kind == WidgetKind::CheckBox => {
                if let Some(cb) = w.downcast_ref::<gtk::CheckButton>() {
                    cb.set_label(Some(t));
                }
                true
            }
            Prop::Checked(c) if e.kind == WidgetKind::Spinner => {
                if let Some(sp) = w.downcast_ref::<gtk::Spinner>() {
                    sp.set_spinning(*c);
                }
                true
            }
            Prop::MaxWidth(mw) => {
                if e.outer.is_none() && *mw > 0 {
                    let clamp = adw::Clamp::new();
                    clamp.set_tightening_threshold(*mw);
                    let parent = w.parent();
                    let pos_prev = w.prev_sibling();
                    if let Some(p) = &parent {
                        if let Some(b) = p.downcast_ref::<gtk::Box>() {
                            b.remove(&w);
                            clamp.set_child(Some(&w));
                            b.insert_child_after(&clamp, pos_prev.as_ref());
                        }
                    } else {
                        clamp.set_child(Some(&w));
                    }
                    clamp.set_hexpand(w.hexpands());
                    clamp.set_vexpand(w.vexpands());
                    e.outer = Some(clamp);
                }
                if let Some(c) = &e.outer {
                    c.set_maximum_size(if *mw > 0 { *mw } else { i32::MAX / 2 });
                }
                true
            }
            Prop::Opacity(o) => {
                w.set_opacity(o.clamp(0.0, 1.0));
                true
            }
            Prop::Translation { x, y } => {
                let mut t = e.transform.as_ref().map(|t| t.1).unwrap_or_default();
                t.tx = *x;
                t.ty = *y;
                Self::apply_transform(e, t);
                true
            }
            Prop::Scale { x, y } => {
                let mut t = e.transform.as_ref().map(|t| t.1).unwrap_or_default();
                t.sx = *x;
                t.sy = *y;
                Self::apply_transform(e, t);
                true
            }
            Prop::TransformOrigin { x, y } => {
                let mut t = e.transform.as_ref().map(|t| t.1).unwrap_or_default();
                t.ox = *x;
                t.oy = *y;
                Self::apply_transform(e, t);
                true
            }
            Prop::ContextMenu(menu) if e.canvas.is_some() => {
                *e.canvas.as_ref().unwrap().context.borrow_mut() = menu.clone();
                true
            }
            Prop::ContextMenu(menu) => {
                match &e.context {
                    Some(c) => *c.borrow_mut() = menu.clone(),
                    None => {
                        let c = Rc::new(RefCell::new(menu.clone()));
                        menus::install_context(&w, c.clone(), id, self.emitter());
                        e.context = Some(c);
                    }
                }
                true
            }
            Prop::ButtonMenu(menu) => {
                *e.menu.borrow_mut() = menu.clone();
                if let Some(b) = &e.button {
                    if b.content.last_child().and_then(|c| c.downcast::<gtk::Image>().ok()).map(|i| i.widget_name() != "nui-arrow").unwrap_or(true) {
                        let arrow = gtk::Image::from_icon_name("pan-down-symbolic");
                        arrow.set_widget_name("nui-arrow");
                        b.content.append(&arrow);
                    }
                }
                true
            }
            Prop::Foreground(c) => {
                let c = *c;
                drop(entries);
                match c {
                    Some(c) => self.set_rule(id, "fg", format!("color: {};", c.to_css())),
                    None => self.clear_rule(id, "fg"),
                }
                true
            }
            Prop::Border(b) => {
                let b = *b;
                drop(entries);
                match b {
                    Some((c, wd)) => self.set_rule(id, "border", format!("border: {wd}px solid {};", c.to_css())),
                    None => self.clear_rule(id, "border"),
                }
                true
            }
            Prop::Background(c) => {
                let c = *c;
                drop(entries);
                match c {
                    Some(c) => self.set_rule(id, "bg", format!("background: {};", c.to_css())),
                    None => self.clear_rule(id, "bg"),
                }
                true
            }
            Prop::Focus if e.canvas.is_none() => {
                let w = w.clone();
                more::later(move || {
                    w.grab_focus();
                });
                true
            }
            Prop::Clickable(v) => {
                if *v && !e.clickable && e.kind != WidgetKind::Button {
                    e.clickable = true;
                    w.add_css_class("nui-clickable");
                    w.set_cursor_from_name(Some("pointer"));
                    let g = gtk::GestureClick::new();
                    g.set_button(gtk::gdk::BUTTON_PRIMARY);
                    let emit = self.emitter();
                    g.connect_released(move |g, n, x, y| {
                        let inside = g.widget().is_some_and(|w| x >= 0.0 && y >= 0.0 && x <= w.width() as f64 && y <= w.height() as f64);
                        if n == 1 && inside {
                            emit(UiEvent::Clicked(id))
                        }
                    });
                    w.add_controller(g);
                }
                true
            }
            Prop::StackTransition(t) => {
                if let Some(st) = w.downcast_ref::<gtk::Stack>() {
                    st.set_transition_type(match t {
                        StackTransition::Platform | StackTransition::Crossfade => gtk::StackTransitionType::Crossfade,
                        StackTransition::None => gtk::StackTransitionType::None,
                        StackTransition::SlideForward => gtk::StackTransitionType::SlideLeft,
                        StackTransition::SlideBack => gtk::StackTransitionType::SlideRight,
                    });
                    st.set_transition_duration(match t {
                        StackTransition::SlideForward | StackTransition::SlideBack => 250,
                        _ => 200,
                    });
                }
                true
            }
            Prop::Toast { text, tone } => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.toast(text, *tone);
                }
                true
            }
            Prop::BackEnabled(v) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_back_enabled(*v);
                }
                true
            }
            Prop::WindowShortcuts(list) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_shortcuts(list);
                }
                true
            }
            Prop::Tint(c) if e.window.is_some() => {
                let win = e.window.clone().unwrap();
                let c = *c;
                drop(entries);
                win.set_tint(c);
                true
            }
            Prop::Owner(o) => {
                e.owner = Some(*o);
                true
            }
            Prop::ContentButtons(_)
            | Prop::Closable(_)
            | Prop::InfoAction(_)
            | Prop::TreeItems(_)
            | Prop::SelectedItem(_)
            | Prop::Date(_)
            | Prop::Expanded(_) => true,
            _ => false,
        }
    }

    fn apply_transform(e: &mut Entry, t: Transform) {
        let provider = match &e.transform {
            Some((p, _)) => p.clone(),
            None => {
                let p = gtk::CssProvider::new();
                #[allow(deprecated)]
                e.widget.style_context().add_provider(&p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 3);
                p
            }
        };
        provider.load_from_string(&format!(
            "* {{ transform: translate({:.2}px, {:.2}px) scale({:.4}, {:.4}); transform-origin: {:.1}% {:.1}%; }}",
            t.tx,
            t.ty,
            t.sx,
            t.sy,
            t.ox * 100.0,
            t.oy * 100.0
        ));
        e.transform = Some((provider, t));
    }

    fn set_prop(&self, id: WidgetId, prop: Prop) {
        if accessibility::handles(&prop) {
            let entries = self.entries.borrow();
            let Some(e) = entries.get(&id) else { return };
            let target = e.inner.clone().unwrap_or_else(|| e.widget.clone());
            let label = match &prop {
                Prop::AccessibleLabelledBy(Some(l)) => entries.get(l).map(|l| l.widget.clone()),
                _ => None,
            };
            let kind = e.kind;
            drop(entries);
            accessibility::apply(kind, &target, &prop, label.as_ref());
            return;
        }
        if self.set_prop_more(id, &prop) {
            return;
        }
        let mut entries = self.entries.borrow_mut();
        let Some(e) = entries.get_mut(&id) else { return };
        let w = e.widget.clone();

        match prop {
            Prop::Spans(spans) => {
                if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_markup(&rich::markup(&spans));
                }
            }
            Prop::Selectable(v) => {
                if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_selectable(v);
                }
            }
            Prop::Text(t) => {
                if let Some(b) = &e.button {
                    b.label.set_label(&t);
                    b.label.set_visible(!t.is_empty());
                } else if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_label(&t);
                } else if e.kind == WidgetKind::TextEdit {
                    if let Some(inner) = &e.inner {
                        extra::set_text_edit(inner, &t, &e.suppress);
                    }
                } else if let Some(ed) = w.dynamic_cast_ref::<gtk::Editable>() {
                    if ed.text() != t {
                        e.suppress.set(true);
                        ed.set_text(&t);
                        e.suppress.set(false);
                    }
                } else if let Some(p) = w.downcast_ref::<gtk::ProgressBar>() {
                    p.set_show_text(!t.is_empty());
                    p.set_text(Some(&t));
                }
            }
            Prop::Title(t) => {
                if let Some(win) = &e.window {
                    win.set_title(&t);
                }
            }
            Prop::Subtitle(t) => {
                if let Some(win) = &e.window {
                    win.set_subtitle(&t);
                }
            }
            Prop::PageTitle(t) => {
                if let Some(win) = &e.window {
                    win.set_page_title(&t);
                }
            }
            Prop::SidebarTitle(t) => {
                if let Some(win) = &e.window {
                    win.set_sidebar_title(&t);
                }
            }
            Prop::Navigation { items, footer } => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_navigation(&items, &footer);
                }
            }
            Prop::SelectedNavigation(page) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.select(&page);
                }
            }
            Prop::SidebarVisible(v) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_sidebar_visible(v);
                }
            }
            Prop::ToolbarActions(actions) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_actions(&actions);
                }
            }
            Prop::Search(placeholder) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_search(placeholder.as_deref());
                }
            }
            Prop::CurrentPage(i) if e.kind == WidgetKind::TabView => {
                workbench::select_tab(e.inner.as_ref(), i, &e.suppress);
            }
            Prop::Tabs(tabs) => workbench::set_tabs(e.inner.as_ref(), &tabs),
            Prop::SplitPosition(px) => {
                if let Some(st) = &e.split {
                    workbench::set_position(&w, st, px, &e.suppress);
                }
            }
            Prop::SplitKeep(keep) => {
                if let Some(st) = &e.split {
                    workbench::set_keep(&w, st, keep);
                }
            }
            Prop::MenuBar(menus) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_menu_bar(&menus);
                }
            }
            Prop::Framed(f) => {
                if e.kind == WidgetKind::TextEdit {
                    if f {
                        w.add_css_class("card");
                    } else {
                        w.remove_css_class("card");
                    }
                }
            }
            Prop::CurrentPage(i) => {
                if let (Some(s), Some(p)) = (w.downcast_ref::<gtk::Stack>(), e.pages.get(i)) {
                    s.set_visible_child(p);
                }
            }
            Prop::Placeholder(t) => {
                if let Some(en) = w.downcast_ref::<gtk::Entry>() {
                    en.set_placeholder_text(Some(&t));
                } else if let Some(s) = w.downcast_ref::<gtk::SearchEntry>() {
                    s.set_placeholder_text(Some(&t));
                } else if let Some(p) = w.downcast_ref::<gtk::PasswordEntry>() {
                    p.set_placeholder_text(Some(&t));
                }
            }
            Prop::Tooltip(t) => w.set_tooltip_text(if t.is_empty() { None } else { Some(&t) }),
            Prop::Icon(icon) => {
                let name = system::icon_name(icon);
                let name = name.as_ref();
                if let Some(b) = &e.button {
                    b.image.set_icon_name(Some(name));
                    b.image.set_visible(true);
                } else if let Some(i) = w.downcast_ref::<gtk::Image>() {
                    i.set_icon_name(Some(name));
                }
            }
            Prop::IconSize(px) => {
                if let Some(b) = &e.button {
                    b.image.set_pixel_size(px);
                } else if let Some(i) = w.downcast_ref::<gtk::Image>() {
                    i.set_pixel_size(px);
                }
            }
            Prop::Value(v) => {
                if let Some(p) = w.downcast_ref::<gtk::ProgressBar>() {
                    p.set_fraction(v.clamp(0.0, 1.0));
                }
            }
            Prop::Checked(c) => {
                if let Some(s) = w.downcast_ref::<gtk::Switch>() {
                    if s.is_active() != c {
                        e.suppress.set(true);
                        s.set_active(c);
                        e.suppress.set(false);
                    }
                } else if e.kind == WidgetKind::Button {
                    e.set_classes("checked", if c { vec!["nui-selected"] } else { vec![] });
                }
            }
            Prop::Visible(v) => w.set_visible(v),
            Prop::Enabled(v) => w.set_sensitive(v),
            Prop::Spacing(s) => {
                if let Some(b) = w.downcast_ref::<gtk::Box>() {
                    b.set_spacing(s);
                } else if let Some(g) = w.downcast_ref::<gtk::Grid>() {
                    g.set_row_spacing(s.max(0) as u32);
                    g.set_column_spacing(s.max(0) as u32);
                }
            }
            Prop::RowSpacing(s) => {
                if let Some(g) = w.downcast_ref::<gtk::Grid>() {
                    g.set_row_spacing(s.max(0) as u32);
                }
            }
            Prop::ColumnSpacing(s) => {
                if let Some(g) = w.downcast_ref::<gtk::Grid>() {
                    g.set_column_spacing(s.max(0) as u32);
                }
            }
            Prop::AnimatedChildren(a) => e.animated = a,
            Prop::Homogeneous(h) => {
                if let Some(b) = w.downcast_ref::<gtk::Box>() {
                    b.set_homogeneous(h);
                } else if let Some(g) = w.downcast_ref::<gtk::Grid>() {
                    g.set_row_homogeneous(h);
                    g.set_column_homogeneous(h);
                }
            }
            Prop::Margins(m) => {
                let target = e.window.as_ref().map(|p| p.content_host()).unwrap_or(w);
                apply_margins(&target, m);
            }
            Prop::Padding(m) => {
                drop(entries);
                self.set_rule(
                    id,
                    "padding",
                    format!("padding: {}px {}px {}px {}px;", m.top, m.right, m.bottom, m.left),
                );
            }
            Prop::HExpand(v) => w.set_hexpand(v),
            Prop::VExpand(v) => w.set_vexpand(v),
            Prop::HAlign(a) => {
                w.set_halign(gtk_align(a));
                if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_xalign(match a {
                        Align::Center => 0.5,
                        Align::End => 1.0,
                        _ => 0.0,
                    });
                }
            }
            Prop::VAlign(a) => w.set_valign(gtk_align(a)),
            Prop::MinSize { width, height } => w.set_size_request(width, height),
            Prop::DefaultSize { width, height } => {
                if let Some(win) = &e.window {
                    win.window.set_default_size(width, height);
                }
            }
            Prop::GridCell { row, column, row_span, column_span } => {
                e.grid_cell = (column, row, column_span.max(1), row_span.max(1));
                let w = e.root();
                if let Some(g) = w.parent().and_then(|p| p.downcast::<gtk::Grid>().ok()) {
                    g.remove(&w);
                    let (c, r, cs, rs) = e.grid_cell;
                    g.attach(&w, c, r, cs, rs);
                }
            }
            Prop::TextStyle(TextStyle::Monospace) if e.kind == WidgetKind::TextEdit => {
                if let Some(tv) = e.inner.as_ref().and_then(|i| i.downcast_ref::<gtk::TextView>()) {
                    tv.set_monospace(true);
                }
            }
            Prop::TextStyle(s) => {
                let classes = match s {
                    TextStyle::LargeTitle => vec!["nui-large-title"],
                    TextStyle::Title => vec!["title-2"],
                    TextStyle::Heading => vec!["heading"],
                    TextStyle::Body => vec!["body"],
                    TextStyle::Caption => vec!["caption"],
                    TextStyle::Numeric => vec!["numeric", "nui-numeric", "title-1"],
                    TextStyle::Monospace => vec!["monospace"],
                    TextStyle::Display => vec!["nui-display", "numeric"],
                    TextStyle::Strong => vec!["heading"],
                };
                e.set_classes("text-style", classes);
            }
            Prop::Tone(t) => {
                let class = match t {
                    Tone::Neutral => {
                        if e.kind == WidgetKind::Badge {
                            "nui-tone-neutral"
                        } else {
                            ""
                        }
                    }
                    Tone::Accent => "nui-tone-accent",
                    Tone::Success => "nui-tone-success",
                    Tone::Warning => "nui-tone-warning",
                    Tone::Error => "nui-tone-error",
                    Tone::Dim => "nui-tone-dim",
                };
                e.set_classes("tone", if class.is_empty() { vec![] } else { vec![class] });
            }
            Prop::ButtonStyle(s) => {
                let classes = match s {
                    ButtonStyle::Standard => vec![],
                    ButtonStyle::Accent => vec!["suggested-action"],
                    ButtonStyle::Flat => vec!["flat", "nui-nav"],
                    ButtonStyle::Destructive => vec!["destructive-action"],
                    // Pas de verre sous GNOME : bouton standard.
                    ButtonStyle::Glass => vec![],
                    ButtonStyle::Link => vec!["flat", "nui-link"],
                    ButtonStyle::Tonal => vec!["nui-tonal"],
                };
                if let Some(b) = &e.button {
                    b.content.set_halign(if s == ButtonStyle::Flat { gtk::Align::Start } else { gtk::Align::Center });
                }
                e.set_classes("button-style", classes);
            }
            // GNOME n'annonce aucun matériau : seul `Solid` peut arriver ici.
            Prop::Material(_) => {}
            Prop::Tint(c) => {
                drop(entries);
                match c {
                    Some(c) => self.set_rule(
                        id,
                        "tint",
                        format!("background-color: {};", c.to_css()),
                    ),
                    None => self.clear_rule(id, "tint"),
                }
            }
            Prop::CornerRadius(r) => {
                drop(entries);
                self.set_rule(id, "radius", format!("border-radius: {r}px;"));
            }
            Prop::Wrap(v) if e.kind == WidgetKind::TextEdit => {
                if let Some(tv) = e.inner.as_ref().and_then(|i| i.downcast_ref::<gtk::TextView>()) {
                    tv.set_wrap_mode(if v { gtk::WrapMode::WordChar } else { gtk::WrapMode::None });
                }
            }
            Prop::Wrap(v) => {
                if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_wrap(v);
                    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                }
            }
            Prop::StyleClass(c) => w.add_css_class(&c),
            Prop::Items(items) => {
                let emit = self.emitter();
                extra::set_items(e.kind, &w, &items, id, emit, e.suppress.clone());
            }
            Prop::ListItems(items) => extra::set_list_items(&w, &items, &e.suppress),
            Prop::ListItemsSplice { index, remove, insert } => extra::splice_list_items(&w, index, remove, &insert, &e.suppress),
            Prop::SelectedIndex(i) => extra::set_selected(e.kind, &w, i, &e.suppress),
            Prop::ImageData(img) => extra::set_image(&w, img.as_ref()),
            Prop::DrawOps(ops) => {
                if let Some(c) = &e.canvas {
                    canvas::set_ops(c, ops);
                }
            }
            Prop::CanvasFont(f) => {
                if let Some(c) = &e.canvas {
                    canvas::set_font(c, f);
                }
            }
            Prop::Cursor(shape) => {
                if let Some(c) = &e.canvas {
                    canvas::set_cursor(c, shape);
                }
            }
            Prop::CapturedShortcuts(list) => {
                if let Some(c) = &e.canvas {
                    canvas::set_captured(c, list);
                }
            }
            Prop::CaretRect(x, y, cw, ch) => {
                if let Some(c) = &e.canvas {
                    canvas::set_caret(c, x, y, cw, ch);
                }
            }
            Prop::PopupMenu { menu, x, y } => system::popup_menu(&w, id, self.emitter(), &menu, x, y),
            Prop::AcceptDrops(on) => {
                if on && !e.drops {
                    e.drops = true;
                    // Fenêtre : la cible couvre tout son contenu.
                    let emit = self.emitter();
                    drop(entries);
                    dnd::install(&w, id, emit);
                }
            }
            Prop::FollowEnd(on) => {
                if let (true, false, Some(s)) = (on, e.follows, w.downcast_ref::<gtk::ScrolledWindow>()) {
                    e.follows = true;
                    dnd::follow_end(s);
                }
            }
            Prop::ReportViewport(on) => {
                if let (true, false, Some(s)) = (on, e.reports_viewport, w.downcast_ref::<gtk::ScrolledWindow>()) {
                    e.reports_viewport = true;
                    dnd::report_viewport(s, id, self.emitter());
                }
            }
            Prop::ScrollOffset(y) => {
                if let Some(s) = w.downcast_ref::<gtk::ScrolledWindow>() {
                    let adj = s.vadjustment();
                    adj.set_value(y.clamp(adj.lower(), (adj.upper() - adj.page_size()).max(adj.lower())));
                }
            }
            Prop::Compact(on) => {
                if on {
                    w.add_css_class("nui-compact");
                } else {
                    w.remove_css_class("nui-compact");
                }
            }
            Prop::Focus => match &e.canvas {
                Some(c) => canvas::focus(c),
                None => {
                    w.grab_focus();
                }
            },
            other => nativeui_platform::report_unsupported_prop(Platform::Linux, e.kind, &other),
        }
    }

    fn set_rule(&self, id: WidgetId, key: &'static str, decl: String) {
        self.dynamic_rules.borrow_mut().entry(id).or_default().insert(key, decl);
        self.rebuild_dynamic_css();
    }

    fn clear_rule(&self, id: WidgetId, key: &'static str) {
        if let Some(r) = self.dynamic_rules.borrow_mut().get_mut(&id) {
            r.remove(key);
        }
        self.rebuild_dynamic_css();
    }

    fn rebuild_dynamic_css(&self) {
        let mut css = String::new();
        for (id, rules) in self.dynamic_rules.borrow().iter() {
            if rules.is_empty() {
                continue;
            }
            css.push_str(&format!(".nui-w{} {{ ", id.0));
            for d in rules.values() {
                css.push_str(d);
                css.push(' ');
            }
            css.push_str("}\n");
        }
        self.dynamic_provider.load_from_string(&css);
    }

    // ── Arbre ────────────────────────────────────────────────────────────

    fn insert(&self, parent: WidgetId, child: WidgetId, index: usize) {
        let entries = self.entries.borrow();
        let (Some(p), Some(c)) = (entries.get(&parent), entries.get(&child)) else { return };
        let cw = c.root();

        match &p.extra {
            Extra::Expander { expander, .. } => {
                expander.set_child(Some(&cw));
                return;
            }
            Extra::Flow { item_width } => {
                if item_width.get() > 0 {
                    cw.set_size_request(item_width.get(), -1);
                }
                if let Some(f) = p.widget.downcast_ref::<gtk::FlowBox>() {
                    f.insert(&cw, index as i32);
                    if let Some(fc) = cw.parent() {
                        fc.set_focusable(false);
                    }
                }
                return;
            }
            Extra::Overlay { has_base } => {
                if let Some(o) = p.widget.downcast_ref::<gtk::Overlay>() {
                    if !has_base.get() {
                        o.set_child(Some(&cw));
                        has_base.set(true);
                    } else {
                        o.add_overlay(&cw);
                    }
                }
                return;
            }
            Extra::Dialog(d) => {
                while let Some(ch) = d.holder.first_child() {
                    d.holder.remove(&ch);
                }
                d.holder.append(&cw);
                return;
            }
            Extra::Popover { popover, .. } => {
                popover.set_child(Some(&cw));
                return;
            }
            _ => {}
        }

        // Les espaceurs/séparateurs s'orientent selon leur parent.
        if let Some(pb) = p.widget.downcast_ref::<gtk::Box>() {
            let horizontal = pb.orientation() == gtk::Orientation::Horizontal;
            match c.kind {
                WidgetKind::Spacer => {
                    cw.set_hexpand(horizontal);
                    cw.set_vexpand(!horizontal);
                }
                WidgetKind::Separator => {
                    if let Some(s) = cw.downcast_ref::<gtk::Separator>() {
                        s.set_orientation(if horizontal {
                            gtk::Orientation::Vertical
                        } else {
                            gtk::Orientation::Horizontal
                        });
                    }
                }
                _ => {}
            }
        }

        if let Some(win) = &p.window {
            win.set_content(Some(&cw));
        } else if matches!(p.kind, WidgetKind::Splitter(_)) {
            workbench::insert_split(&p.widget, &cw, index);
        } else if p.kind == WidgetKind::TabView {
            workbench::insert_tab(p.inner.as_ref(), &cw, index, &p.suppress);
        } else if let Some(s) = p.widget.downcast_ref::<gtk::Stack>() {
            s.add_child(&cw);
            drop(entries);
            if let Some(p) = self.entries.borrow_mut().get_mut(&parent) {
                let i = index.min(p.pages.len());
                p.pages.insert(i, cw);
            }
        } else if let Some(s) = p.widget.downcast_ref::<gtk::ScrolledWindow>() {
            s.set_child(Some(&cw));
        } else if let Some(g) = p.widget.downcast_ref::<gtk::Grid>() {
            let (col, row, cs, rs) = c.grid_cell;
            g.attach(&cw, col, row, cs, rs);
        } else if let Some(b) = p.widget.downcast_ref::<gtk::Box>() {
            // Fondu court (animation CSS, coupée par GTK quand l'utilisateur
            // désactive les animations) pour une ligne ajoutée à l'écran.
            if p.animated && b.is_mapped() {
                cw.add_css_class("nui-appear");
                let weak = cw.downgrade();
                glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
                    if let Some(w) = weak.upgrade() {
                        w.remove_css_class("nui-appear");
                    }
                });
            }
            if index == 0 {
                b.prepend(&cw);
            } else {
                let mut sib = b.first_child();
                for _ in 1..index {
                    sib = sib.and_then(|s| s.next_sibling());
                }
                match sib {
                    Some(s) => b.insert_child_after(&cw, Some(&s)),
                    None => b.append(&cw),
                }
            }
        }
    }

    fn remove(&self, parent: WidgetId, child: WidgetId) {
        let entries = self.entries.borrow();
        let (Some(p), Some(c)) = (entries.get(&parent), entries.get(&child)) else { return };
        let cw = c.root();
        match &p.extra {
            Extra::Expander { expander, .. } => {
                expander.set_child(gtk::Widget::NONE);
                return;
            }
            Extra::Flow { .. } => {
                if let Some(f) = p.widget.downcast_ref::<gtk::FlowBox>() {
                    f.remove(&cw);
                }
                return;
            }
            Extra::Overlay { has_base } => {
                if let Some(o) = p.widget.downcast_ref::<gtk::Overlay>() {
                    if o.child().as_ref() == Some(&cw) {
                        o.set_child(gtk::Widget::NONE);
                        has_base.set(false);
                    } else {
                        o.remove_overlay(&cw);
                    }
                }
                return;
            }
            Extra::Dialog(d) => {
                if cw.parent().as_ref() == Some(d.holder.upcast_ref()) {
                    d.holder.remove(&cw);
                }
                return;
            }
            Extra::Popover { popover, .. } => {
                popover.set_child(gtk::Widget::NONE);
                return;
            }
            _ => {}
        }
        if let Some(win) = &p.window {
            win.set_content(None);
        } else if matches!(p.kind, WidgetKind::Splitter(_)) {
            workbench::remove_split(&p.widget, &c.widget);
        } else if p.kind == WidgetKind::TabView {
            workbench::remove_tab(p.inner.as_ref(), &c.widget, &p.suppress);
        } else if let Some(s) = p.widget.downcast_ref::<gtk::Stack>() {
            s.remove(&cw);
            drop(entries);
            if let Some(p) = self.entries.borrow_mut().get_mut(&parent) {
                p.pages.retain(|x| *x != cw);
            }
        } else if let Some(s) = p.widget.downcast_ref::<gtk::ScrolledWindow>() {
            s.set_child(gtk::Widget::NONE);
        } else if let Some(g) = p.widget.downcast_ref::<gtk::Grid>() {
            g.remove(&cw);
        } else if let Some(b) = p.widget.downcast_ref::<gtk::Box>() {
            b.remove(&cw);
        }
    }

    fn destroy(&self, id: WidgetId) {
        let removed = self.entries.borrow_mut().remove(&id);
        if self.dynamic_rules.borrow_mut().remove(&id).is_some() {
            self.rebuild_dynamic_css();
        }
        match removed {
            Some(Entry { window: Some(w), .. }) => w.window.destroy(),
            Some(Entry { extra: Extra::Popover { popover, closing }, .. }) => {
                closing.set(true);
                popover.popdown();
                if popover.parent().is_some() {
                    popover.unparent();
                }
            }
            Some(Entry { extra: Extra::Dialog(d), .. }) => {
                d.closing.set(true);
                d.dialog.force_close();
            }
            _ => {}
        }
    }
}

impl GtkBackend {
    /// Fenêtre native de `id`, sinon la première fenêtre ouverte.
    fn parent_window(&self, id: Option<WidgetId>) -> Option<gtk::Window> {
        let entries = self.entries.borrow();
        id.and_then(|id| entries.get(&id))
            .and_then(|e| e.window.clone())
            .or_else(|| entries.values().find_map(|e| e.window.clone()))
            .map(|w| w.window.clone().upcast())
    }

    fn apply_inner(&self, mutation: Mutation) {
        match mutation {
            Mutation::Create { id, kind } => self.create(id, kind),
            Mutation::Set { id, prop } => self.set_prop(id, prop),
            Mutation::Insert { parent, child, index } => self.insert(parent, child, index),
            Mutation::Remove { parent, child } => self.remove(parent, child),
            Mutation::Destroy { id } => self.destroy(id),
            Mutation::Present { window } => {
                let entries = self.entries.borrow();
                let Some(e) = entries.get(&window) else { return };
                if let Some(w) = e.window.clone() {
                    drop(entries);
                    w.window.present();
                    return;
                }
                match &e.extra {
                    Extra::Dialog(d) => {
                        let owner = e.owner.and_then(|o| entries.get(&o)).map(|o| o.widget.clone());
                        d.dialog.present(owner.as_ref());
                    }
                    Extra::Popover { popover, .. } => {
                        let anchor = e.anchor.and_then(|a| entries.get(&a)).map(|a| a.widget.clone());
                        if let Some(a) = anchor {
                            if popover.parent().as_ref() != Some(&a) {
                                if popover.parent().is_some() {
                                    popover.unparent();
                                }
                                popover.set_parent(&a);
                            }
                            popover.popup();
                        }
                    }
                    _ => {}
                }
            }
            Mutation::Close { window } => {
                let entries = self.entries.borrow();
                let Some(e) = entries.get(&window) else { return };
                if let Some(w) = e.window.clone() {
                    drop(entries);
                    w.window.set_visible(false);
                    return;
                }
                match &e.extra {
                    Extra::Dialog(d) => {
                        d.closing.set(true);
                        d.dialog.force_close();
                    }
                    Extra::Popover { popover, closing } => {
                        if popover.is_visible() {
                            closing.set(true);
                            popover.popdown();
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

impl Backend for GtkBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            platform: Platform::Linux,
            os_version: OsVersion::new(gtk::major_version(), gtk::minor_version(), gtk::micro_version()),
            toolkit: format!(
                "GTK {}.{} / libadwaita {}.{}",
                gtk::major_version(),
                gtk::minor_version(),
                adw::major_version(),
                adw::minor_version()
            ),
            window_materials: vec![],
            surface_materials: vec![],
            sidebar_collapse: SidebarCollapse::Hide,
            features: BTreeMap::new(),
            validation: Validation::CoreFeatures,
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
            C::SystemNotifications,
            C::Trash,
            C::RevealInFileManager,
            C::WidgetBounds,
            C::WindowCapture,
            C::CanvasIme,
            C::NativeAnimations,
            C::AdaptiveSidebar,
            C::ContextMenus,
            C::FileDrop,
            C::RichText,
            C::ViewportEvents,
            C::IncrementalLists,
            C::Accessibility,
            C::AccessibilityAnnouncements,
        ])
        .with(C::NativeBlur, Support::unsupported("GNOME ne propose pas de matériau translucide"))
    }

    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
        // Thème du système et réglage « animations » suivis en direct.
        let emit = self.emitter();
        let sm = adw::StyleManager::default();
        let e = emit.clone();
        sm.connect_dark_notify(move |_| e(UiEvent::Appearance(current_appearance())));
        let e = emit.clone();
        sm.connect_high_contrast_notify(move |_| e(UiEvent::Appearance(current_appearance())));
        if let Some(settings) = gtk::Settings::default() {
            let e = emit;
            settings.connect_gtk_enable_animations_notify(move |_| e(UiEvent::Appearance(current_appearance())));
        }
    }

    fn appearance(&self) -> Appearance {
        current_appearance()
    }

    fn bounds(&self, id: WidgetId) -> PlatformResult<Option<Rect>> {
        let entries = self.entries.borrow();
        let rect = (|| {
            let w = entries.get(&id)?.root();
            let root = w.root()?;
            let b = w.compute_bounds(root.upcast_ref::<gtk::Widget>())?;
            Some(Rect::new(b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64))
        })();
        Ok(rect)
    }

    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        gtk::UriLauncher::new(uri).launch(gtk::Window::NONE, gtk::gio::Cancellable::NONE, |_| {});
        Ok(())
    }

    /// Envoi asynchrone : `Ok` signifie « demande transmise » ; un bureau
    /// sans service de notifications l'ignore (comportement du système).
    fn announce(&self, source: Option<WidgetId>, text: &str, politeness: nativeui_platform::Politeness) -> PlatformResult<()> {
        let widget = source.and_then(|id| self.entries.borrow().get(&id).map(|e| e.widget.clone())).or_else(|| {
            let tops = gtk::Window::list_toplevels();
            let active = tops.iter().find(|w| w.downcast_ref::<gtk::Window>().is_some_and(|w| w.is_active())).cloned();
            active.or_else(|| tops.into_iter().next())
        });
        match widget {
            Some(w) => {
                accessibility::announce(&w, text, politeness);
                Ok(())
            }
            None => Err(nativeui_platform::PlatformError::Failed("aucune fenêtre pour porter l'annonce".into())),
        }
    }

    fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        // Service de notifications du bureau (org.freedesktop.Notifications).
        let (title, body) = (title.to_string(), body.to_string());
        gtk::gio::bus_get(gtk::gio::BusType::Session, gtk::gio::Cancellable::NONE, move |c| {
            let Ok(c) = c else { return };
            let hints = glib::VariantDict::new(None);
            let args = (
                "",
                0u32,
                "preferences-system-notifications-symbolic",
                title.as_str(),
                body.as_str(),
                Vec::<String>::new(),
                hints.end(),
                -1i32,
            )
                .to_variant();
            c.call(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
                "Notify",
                Some(&args),
                None,
                gtk::gio::DBusCallFlags::NONE,
                -1,
                gtk::gio::Cancellable::NONE,
                |_| {},
            );
        });
        Ok(())
    }

    fn locale(&self) -> String {
        glib::language_names().first().map(|s| s.to_string()).unwrap_or_else(|| "en".into())
    }

    fn apply(&self, mutation: Mutation) {
        self.applying.set(self.applying.get() + 1);
        self.apply_inner(mutation);
        self.applying.set(self.applying.get() - 1);
    }

    fn set_color_scheme(&self, scheme: ColorScheme) {
        adw::StyleManager::default().set_color_scheme(match scheme {
            ColorScheme::System => adw::ColorScheme::Default,
            ColorScheme::Light => adw::ColorScheme::ForceLight,
            ColorScheme::Dark => adw::ColorScheme::ForceDark,
        });
    }

    fn set_accent_color(&self, color: Option<Color>) {
        let css = match color {
            Some(c) => format!(
                "@define-color accent_bg_color {0};\n@define-color accent_color {0};\n@define-color accent_fg_color #ffffff;\n",
                c.to_hex()
            ),
            None => String::new(),
        };
        self.accent_provider.load_from_string(&css);
    }

    fn run(&self) {
        self.main_loop.run();
    }

    fn quit(&self) {
        self.main_loop.quit();
    }

    fn start_timer(&self, interval_ms: u64, mut callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        let key = self.next_timer.get();
        self.next_timer.set(key + 1);
        let timers = self.timers.clone();
        let sid = glib::timeout_add_local(Duration::from_millis(interval_ms.max(1)), move || {
            if callback() {
                glib::ControlFlow::Continue
            } else {
                timers.borrow_mut().remove(&key);
                glib::ControlFlow::Break
            }
        });
        self.timers.borrow_mut().insert(key, sid);
        TimerToken(key)
    }

    fn stop_timer(&self, token: TimerToken) {
        if let Some(sid) = self.timers.borrow_mut().remove(&token.0) {
            sid.remove();
        }
    }

    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        Arc::new(GlibDispatcher)
    }

    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        let d = gdk::Display::default().ok_or("aucun écran GDK")?;
        d.clipboard().set_text(text);
        Ok(())
    }

    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        let d = gdk::Display::default().ok_or("aucun écran GDK")?;
        d.clipboard().read_text_async(None::<&gtk::gio::Cancellable>, move |r| {
            callback(r.ok().flatten().map(|t| t.to_string()));
        });
        Ok(())
    }

    fn show_dialog(&self, parent: Option<WidgetId>, dialog: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        let w = self.parent_window(parent).map(|w| w.upcast::<gtk::Widget>());
        system::show_dialog(w, dialog, done);
        Ok(())
    }

    fn show_file_dialog(&self, parent: Option<WidgetId>, dialog: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        system::show_file_dialog(self.parent_window(parent), dialog, done);
        Ok(())
    }

    fn move_to_trash(&self, path: &Path) -> PlatformResult<()> {
        Ok(system::move_to_trash(path)?)
    }

    fn reveal_in_file_manager(&self, path: &Path) -> PlatformResult<()> {
        Ok(system::reveal(self.parent_window(None), path)?)
    }

    fn grab_to_png(&self, window: WidgetId, path: &Path) -> PlatformResult<()> {
        let entries = self.entries.borrow();
        let parts = entries.get(&window).and_then(|e| e.window.as_ref()).ok_or("fenêtre inconnue")?;
        let w = parts.widget();
        let (width, height) = (w.width(), w.height());
        if width <= 0 || height <= 0 {
            return Err("fenêtre non affichée".into());
        }
        let paintable = gtk::WidgetPaintable::new(Some(&w));
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(&snapshot, width as f64, height as f64);
        let node = snapshot.to_node().ok_or("rendu vide")?;
        let renderer = w.native().and_then(|n| n.renderer()).ok_or("aucun renderer")?;
        let texture =
            renderer.render_texture(&node, Some(&graphene::Rect::new(0.0, 0.0, width as f32, height as f32)));
        texture.save_to_png(path).map_err(|e| e.to_string().into())
    }
}

fn current_appearance() -> Appearance {
    let sm = adw::StyleManager::default();
    let animations = gtk::Settings::default().map(|s| s.is_gtk_enable_animations()).unwrap_or(true);
    Appearance { dark: sm.is_dark(), accent: None, reduced_motion: !animations, high_contrast: sm.is_high_contrast() }
}

struct GlibDispatcher;

impl Dispatcher for GlibDispatcher {
    fn invoke(&self, f: Box<dyn FnOnce() + Send + 'static>) {
        glib::MainContext::default().invoke(f);
    }
}

fn gtk_orientation(o: Orientation) -> gtk::Orientation {
    match o {
        Orientation::Horizontal => gtk::Orientation::Horizontal,
        Orientation::Vertical => gtk::Orientation::Vertical,
    }
}

fn gtk_align(a: Align) -> gtk::Align {
    match a {
        Align::Fill => gtk::Align::Fill,
        Align::Start => gtk::Align::Start,
        Align::Center => gtk::Align::Center,
        Align::End => gtk::Align::End,
    }
}

fn apply_margins(w: &gtk::Widget, m: Margins) {
    w.set_margin_top(m.top);
    w.set_margin_end(m.right);
    w.set_margin_bottom(m.bottom);
    w.set_margin_start(m.left);
}
