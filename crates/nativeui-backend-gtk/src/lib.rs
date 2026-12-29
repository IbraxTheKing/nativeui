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

/// Crates du toolkit, pour les extensions natives (mêmes versions que le
/// backend).
pub use {adw, gtk};

mod accessibility;
mod canvas;
mod dnd;
mod extra;
mod layouts;
mod menus;
mod more;
mod native;
mod platform;
mod rich;
mod system;
mod tree;
mod vector;
mod widgets;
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
    Align, Appearance, Backend, ButtonStyle, Capabilities, Color, ColorScheme, Dialog,
    DialogResponse, Dispatcher, EventSink, FileDialog, Margins, Menu, Mutation, Orientation,
    OsVersion, Platform, Prop, Rect, SidebarCollapse, StackTransition, TextStyle, TimerToken, Tone,
    UiEvent, WidgetId, WidgetKind,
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
        Self {
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
            ox: 0.5,
            oy: 0.5,
        }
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
        self.outer
            .clone()
            .map(|c| c.upcast())
            .unwrap_or_else(|| self.widget.clone())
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
        gtk::style_context_add_provider_for_display(
            &display,
            &base,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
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
        if let Some(Entry {
            window: Some(w), ..
        }) = self.entries.borrow().get(&window)
        {
            w.open_search(text);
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
            Mutation::Insert {
                parent,
                child,
                index,
            } => self.insert(parent, child, index),
            Mutation::Remove { parent, child } => self.remove(parent, child),
            Mutation::Destroy { id } => self.destroy(id),
            Mutation::Present { window } => {
                let entries = self.entries.borrow();
                let Some(e) = entries.get(&window) else {
                    return;
                };
                if let Some(w) = e.window.clone() {
                    drop(entries);
                    w.window.present();
                    return;
                }
                match &e.extra {
                    Extra::Dialog(d) => {
                        let owner = e
                            .owner
                            .and_then(|o| entries.get(&o))
                            .map(|o| o.widget.clone());
                        d.dialog.present(owner.as_ref());
                    }
                    Extra::Popover { popover, .. } => {
                        let anchor = e
                            .anchor
                            .and_then(|a| entries.get(&a))
                            .map(|a| a.widget.clone());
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
                let Some(e) = entries.get(&window) else {
                    return;
                };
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
