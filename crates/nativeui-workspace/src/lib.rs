//! Espace de travail pour NativeUI : documents en onglets, panneaux sur les
//! côtés, disposition enregistrable.
//!
//! ```no_run
//! use nativeui::prelude::*;
//! use nativeui_workspace::{Side, Workspace};
//!
//! let workspace = Workspace::new();
//! workspace.add_panel(Side::Left, "files", "Fichiers", &Label::new("…"));
//! workspace.open("notes.md", "notes.md", TextEdit::new);
//! ```

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod layout;

use std::cell::{Cell, RefCell};

use nativeui::prelude::*;

pub use layout::{Layout, LayoutError, PanelLayout};

/// Côté où se range un panneau.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    /// À gauche, sur toute la hauteur.
    Left,
    /// À droite, sur toute la hauteur.
    Right,
    /// En bas, sous les documents.
    Bottom,
}

impl Side {
    const ALL: [Side; 3] = [Side::Left, Side::Right, Side::Bottom];
}

/// Les panneaux d'un côté : un titre, ou un sélecteur s'ils sont plusieurs.
struct Dock {
    root: VBoxLayout,
    title: Label,
    tabs: SegmentedControl,
    pages: StackedWidget,
    panels: RefCell<Vec<(String, String)>>,
    split: Splitter,
    size: Cell<i32>,
    visible: Property<bool>,
}

impl Dock {
    fn new(split: Splitter, size: i32) -> Self {
        let (root, title, tabs, pages) = (VBoxLayout::with_spacing(6), Label::styled("", TextStyle::Strong), SegmentedControl::new(&[]), StackedWidget::new());
        title.set_elided(true);
        title.set_contents_margins(10, 8, 10, 0);
        tabs.set_contents_margins(8, 6, 8, 0);
        tabs.hide();
        pages.set_vexpand(true);
        root.add_widget(&title);
        root.add_widget(&tabs);
        root.add_widget(&pages);
        root.hide();
        split.set_position(size);
        Self { root, title, tabs, pages, panels: RefCell::default(), split, size: Cell::new(size), visible: Property::new(false) }
    }

    fn show(&self, i: usize) {
        if let Some((_, title)) = self.panels.borrow().get(i) {
            self.title.set_text(title.as_str());
        }
        self.pages.set_current_index(i);
        if self.tabs.current_index() != Some(i) {
            self.tabs.set_current_index(Some(i));
        }
    }
}

struct Doc {
    id: String,
    title: String,
    modified: bool,
    delete: Box<dyn Fn()>,
}

struct State {
    tabs: TabWidget,
    docks: [Dock; 3],
    docs: RefCell<Vec<Doc>>,
    current: Property<Option<String>>,
    close_requested: Signal<String>,
    closed: Signal<String>,
}

/// Espace de travail ; se place comme tout widget, en général au centre de la
/// fenêtre.
///
/// Chaque document et chaque panneau a un identifiant choisi par
/// l'application : le chemin d'un fichier, le nom d'un outil. C'est lui que la
/// disposition enregistre.
#[derive(Clone)]
pub struct Workspace(Component<State>);

impl Widget for Workspace {
    fn widget_id(&self) -> WidgetId {
        self.0.widget_id()
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    /// Espace vide.
    pub fn new() -> Self {
        // gauche │ (documents ─ bas) │ droite
        let (outer, inner, middle) = (Splitter::new(Orientation::Horizontal), Splitter::new(Orientation::Horizontal), Splitter::new(Orientation::Vertical));
        inner.set_keep(SplitPane::End);
        middle.set_keep(SplitPane::End);
        let docks = [Dock::new(outer.clone(), 240), Dock::new(inner.clone(), 280), Dock::new(middle.clone(), 200)];
        let tabs = TabWidget::new();
        middle.set_start(&tabs);
        middle.set_end(&docks[2].root);
        inner.set_start(&middle);
        inner.set_end(&docks[1].root);
        outer.set_start(&docks[0].root);
        outer.set_end(&inner);
        for w in [&outer, &inner, &middle] {
            w.set_hexpand(true);
            w.set_vexpand(true);
        }

        let state = State { tabs, docks, docs: RefCell::default(), current: Property::new(None), close_requested: Signal::new(), closed: Signal::new() };
        let me = Component::new(&outer, state);
        me.on(me.tabs.current_changed(), |me, _| Self(me.clone()).follow());
        me.on(me.tabs.close_requested(), |me, i| {
            let id = me.docs.borrow().get(*i).map(|d| d.id.clone());
            if let Some(id) = id {
                Self(me.clone()).request_close(&id);
            }
        });
        for side in Side::ALL {
            let dock = &me.docks[side as usize];
            me.on(dock.split.moved(), move |me, px| me.docks[side as usize].size.set(*px));
            me.on(dock.tabs.current_index_changed(), move |me, i| {
                if let Some(i) = i {
                    me.docks[side as usize].show(*i);
                }
            });
            me.observe(&dock.visible, move |me, on| {
                let d = &me.docks[side as usize];
                let on = *on && !d.panels.borrow().is_empty();
                if on {
                    d.split.set_position(d.size.get());
                }
                d.root.set_visible(on);
            });
        }
        Self(me)
    }

    fn follow(&self) {
        let id = self.0.tabs.current_index().and_then(|i| self.0.docs.borrow().get(i).map(|d| d.id.clone()));
        self.0.current.set(id);
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.0.docs.borrow().iter().position(|d| d.id == id)
    }

    // ── Documents ───────────────────────────────────────────────────────

    /// Montre le document `id`. S'il n'est pas ouvert, `make` crée sa page dans
    /// un nouvel onglet.
    pub fn open<W: Widget + Clone + 'static>(&self, id: &str, title: &str, make: impl FnOnce() -> W) {
        if let Some(i) = self.index(id) {
            self.0.tabs.set_current_index(i);
            return;
        }
        let page = make();
        // `make` a pu ouvrir d'autres documents, voire celui-ci.
        if let Some(i) = self.index(id) {
            page.delete_later();
            self.0.tabs.set_current_index(i);
            return;
        }
        let kept = page.clone();
        self.0.docs.borrow_mut().push(Doc { id: id.into(), title: title.into(), modified: false, delete: Box::new(move || kept.delete_later()) });
        let i = self.0.tabs.add_tab(&page, title);
        self.0.tabs.set_current_index(i);
        self.follow();
    }

    /// Identifiants des documents ouverts, dans l'ordre des onglets.
    pub fn documents(&self) -> Vec<String> {
        self.0.docs.borrow().iter().map(|d| d.id.clone()).collect()
    }

    /// Document affiché.
    pub fn current(&self) -> &Property<Option<String>> {
        &self.0.current
    }

    /// Change le titre d'un document ouvert.
    pub fn set_title(&self, id: &str, title: &str) {
        if let Some(i) = self.index(id) {
            self.0.docs.borrow_mut()[i].title = title.into();
            self.0.tabs.set_tab_title(i, title);
        }
    }

    /// Titre d'un document ouvert.
    pub fn title(&self, id: &str) -> Option<String> {
        self.index(id).map(|i| self.0.docs.borrow()[i].title.clone())
    }

    /// Marque un document comme modifié : son onglet le montre, et le fermer
    /// demande l'accord de l'application.
    pub fn set_modified(&self, id: &str, modified: bool) {
        if let Some(i) = self.index(id) {
            self.0.docs.borrow_mut()[i].modified = modified;
            self.0.tabs.set_tab_modified(i, modified);
        }
    }

    /// Le document est-il marqué comme modifié ?
    pub fn is_modified(&self, id: &str) -> bool {
        self.index(id).is_some_and(|i| self.0.docs.borrow()[i].modified)
    }

    /// Ferme un document comme le fait la croix de son onglet : tout de suite
    /// s'il est intact, sinon par [`Workspace::close_requested`].
    pub fn request_close(&self, id: &str) {
        if self.is_modified(id) {
            self.0.close_requested.emit(&id.to_string());
        } else {
            self.close(id);
        }
    }

    /// Ferme un document sans rien demander, et détruit sa page.
    pub fn close(&self, id: &str) {
        let Some(i) = self.index(id) else { return };
        // La liste d'abord : retirer l'onglet annonce déjà le suivant.
        let doc = self.0.docs.borrow_mut().remove(i);
        self.0.tabs.remove_tab(i);
        (doc.delete)();
        self.follow();
        self.0.closed.emit(&doc.id);
    }

    /// L'utilisateur veut fermer un document modifié. Proposer d'enregistrer,
    /// puis appeler [`Workspace::close`] ; ne rien faire le garde ouvert.
    pub fn close_requested(&self) -> &Signal<String> {
        &self.0.close_requested
    }

    /// Émis après la fermeture d'un document.
    pub fn closed(&self) -> &Signal<String> {
        &self.0.closed
    }

    // ── Panneaux ────────────────────────────────────────────────────────

    /// Ajoute un panneau sur un côté et le rend visible. Plusieurs panneaux du
    /// même côté partagent la place, avec un sélecteur.
    pub fn add_panel(&self, side: Side, id: &str, title: &str, panel: &impl Widget) {
        let d = &self.0.docks[side as usize];
        d.pages.add_widget(panel);
        d.panels.borrow_mut().push((id.into(), title.into()));
        let titles: Vec<String> = d.panels.borrow().iter().map(|p| p.1.clone()).collect();
        if titles.len() > 1 {
            d.tabs.set_items(&titles.iter().map(String::as_str).collect::<Vec<_>>());
        }
        d.tabs.set_visible(titles.len() > 1);
        d.title.set_visible(titles.len() == 1);
        d.show(d.pages.current_index());
        d.visible.set(true);
    }

    /// Montre le panneau `id`, et son côté. `false` : il n'existe pas.
    pub fn show_panel(&self, id: &str) -> bool {
        for d in &self.0.docks {
            let i = d.panels.borrow().iter().position(|p| p.0 == id);
            if let Some(i) = i {
                d.show(i);
                d.visible.set(true);
                return true;
            }
        }
        false
    }

    /// Visibilité d'un côté, à relier à un bouton ou à un menu. Un côté sans
    /// panneau reste caché.
    pub fn side_visible(&self, side: Side) -> &Property<bool> {
        &self.0.docks[side as usize].visible
    }

    // ── Disposition ─────────────────────────────────────────────────────

    /// La disposition actuelle : documents ouverts, panneaux, tailles.
    pub fn layout(&self) -> Layout {
        let dock = |side: Side| {
            let d = &self.0.docks[side as usize];
            let current = d.panels.borrow().get(d.pages.current_index()).map(|p| p.0.clone());
            PanelLayout { size: d.size.get(), visible: d.visible.get(), current }
        };
        Layout { left: dock(Side::Left), right: dock(Side::Right), bottom: dock(Side::Bottom), documents: self.documents(), current: self.0.current.get() }
    }

    /// Remet une disposition enregistrée. `make` recrée un document : son titre
    /// et sa page, ou `None` s'il n'existe plus. Les panneaux doivent avoir été
    /// ajoutés avant ; un panneau disparu est ignoré. Les documents déjà ouverts
    /// le restent.
    pub fn restore<W: Widget + Clone + 'static>(&self, layout: &Layout, mut make: impl FnMut(&str) -> Option<(String, W)>) {
        for (side, l) in [(Side::Left, &layout.left), (Side::Right, &layout.right), (Side::Bottom, &layout.bottom)] {
            let d = &self.0.docks[side as usize];
            if l.size > 0 {
                d.size.set(l.size);
                d.split.set_position(l.size);
            }
            let i = d.panels.borrow().iter().position(|p| Some(&p.0) == l.current.as_ref());
            if let Some(i) = i {
                d.show(i);
            }
            d.visible.set(l.visible);
        }
        for id in &layout.documents {
            if self.index(id).is_none() {
                if let Some((title, page)) = make(id) {
                    self.open(id, &title, || page);
                }
            }
        }
        if let Some(i) = layout.current.as_ref().and_then(|id| self.index(id)) {
            self.0.tabs.set_current_index(i);
        }
    }
}
