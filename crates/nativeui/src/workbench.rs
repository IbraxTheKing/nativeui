//! Briques d'atelier (IDE, éditeurs) : volets scindés, onglets de documents
//! et menus d'application.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui_core::Signal;
use nativeui_platform::{
    MenuEntry, MenuItem, Orientation, Prop, SplitPane, StandardIcon, TabItem, UiEvent, WidgetId,
    WidgetKind,
};

use crate::containers::Action;
use crate::widget::{ctx, impl_widget, Widget};

// ── Splitter ────────────────────────────────────────────────────────────

/// Deux volets séparés par une poignée déplaçable (`QSplitter` à deux
/// volets) : `GtkPaned`, `NSSplitView`, grille WinUI avec poignée.
///
/// ```ignore
/// let split = Splitter::new(Orientation::Horizontal);
/// split.set_start(&explorer);
/// split.set_end(&editors);
/// split.set_position(260); // largeur de l'explorateur
/// ```
#[derive(Clone)]
pub struct Splitter {
    id: WidgetId,
    position: Rc<Cell<i32>>,
    moved: Signal<i32>,
}

impl Splitter {
    /// Deux volets, côte à côte ou l'un sur l'autre.
    pub fn new(orientation: Orientation) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Splitter(orientation));
        let position = Rc::new(Cell::new(-1));
        let moved = Signal::new();
        let (p, m) = (position.clone(), moved.clone());
        c.on_event(
            id,
            Rc::new(move |e| {
                if let UiEvent::SplitMoved(_, px) = e {
                    p.set(*px);
                    m.emit(px);
                }
            }),
        );
        Self {
            id,
            position,
            moved,
        }
    }

    fn set_slot(&self, w: &impl Widget, index: usize) {
        let c = ctx();
        let children = c.children(self.id);
        if let Some(old) = children.get(index) {
            c.remove(self.id, *old);
        }
        c.insert(self.id, w.widget_id(), index.min(c.children(self.id).len()));
    }

    /// Volet de début (gauche ou haut).
    pub fn set_start(&self, w: &impl Widget) {
        self.set_slot(w, 0);
    }

    /// Volet de fin (droite ou bas).
    pub fn set_end(&self, w: &impl Widget) {
        self.set_slot(w, 1);
    }

    /// Volet qui garde sa taille quand le `Splitter` grandit (début par
    /// défaut ; `End` pour un panneau du bas).
    pub fn set_keep(&self, pane: SplitPane) {
        ctx().set(self.id, Prop::SplitKeep(pane));
    }

    /// Taille du volet gardé, en pixels logiques.
    pub fn set_position(&self, px: i32) {
        self.position.set(px);
        ctx().set(self.id, Prop::SplitPosition(px));
    }

    /// Dernière taille connue du volet gardé (-1 tant qu'elle est inconnue).
    pub fn position(&self) -> i32 {
        self.position.get()
    }

    /// Émis quand l'utilisateur déplace la poignée.
    pub fn moved(&self) -> &Signal<i32> {
        &self.moved
    }
}

// ── TabWidget ───────────────────────────────────────────────────────────

/// Onglets de documents (`QTabWidget` à onglets fermables) :
/// `AdwTabBar` sous GNOME, `TabView` sous Windows, barre d'onglets AppKit.
///
/// La fermeture est **demandée** ([`TabWidget::close_requested`]) : c'est
/// l'application qui retire l'onglet, après avoir proposé d'enregistrer.
#[derive(Clone)]
pub struct TabWidget {
    id: WidgetId,
    tabs: Rc<RefCell<Vec<(WidgetId, TabItem)>>>,
    current: Rc<Cell<Option<usize>>>,
    current_changed: Signal<Option<usize>>,
    close_requested: Signal<usize>,
}

impl TabWidget {
    /// Onglets, sans page.
    pub fn new() -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::TabView);
        let w = Self {
            id,
            tabs: Rc::new(RefCell::new(Vec::new())),
            current: Rc::new(Cell::new(None)),
            current_changed: Signal::new(),
            close_requested: Signal::new(),
        };
        let me = w.clone();
        c.on_event(
            id,
            Rc::new(move |e| match e {
                UiEvent::SelectionChanged(_, i) => {
                    if me.current.get() != *i {
                        me.current.set(*i);
                        me.current_changed.emit(i);
                    }
                }
                UiEvent::TabCloseRequested(_, i) => me.close_requested.emit(i),
                _ => {}
            }),
        );
        w
    }

    /// Ajoute un onglet fermable à la fin ; renvoie son index.
    pub fn add_tab(&self, page: &impl Widget, title: &str) -> usize {
        self.insert_tab(
            usize::MAX,
            page,
            TabItem {
                title: title.into(),
                closable: true,
                ..Default::default()
            },
        )
    }

    /// Ajoute un onglet décrit par `item` à `index` (borné) ; renvoie son
    /// index. Le premier onglet devient l'onglet actif.
    pub fn insert_tab(&self, index: usize, page: &impl Widget, item: TabItem) -> usize {
        let i = {
            let mut tabs = self.tabs.borrow_mut();
            let i = index.min(tabs.len());
            tabs.insert(i, (page.widget_id(), item));
            i
        };
        ctx().insert(self.id, page.widget_id(), i);
        self.push();
        match self.current.get() {
            None => self.set_current_index(i),
            Some(cur) if cur >= i && self.count() > 1 => self.set_current_index(cur + 1),
            _ => {}
        }
        i
    }

    /// Retire l'onglet `index` (sans détruire la page).
    pub fn remove_tab(&self, index: usize) {
        let removed = {
            let mut tabs = self.tabs.borrow_mut();
            (index < tabs.len()).then(|| tabs.remove(index))
        };
        let Some((page, _)) = removed else { return };
        ctx().remove(self.id, page);
        self.push();
        let n = self.count();
        let cur = self.current.get();
        let next = match cur {
            _ if n == 0 => None,
            Some(c) if c > index => Some(c - 1),
            Some(c) if c == index => Some(index.min(n - 1)),
            other => other,
        };
        self.current.set(None);
        match next {
            Some(i) => self.set_current_index(i),
            None => self.current_changed.emit(&None),
        }
    }

    /// Nombre d'onglets.
    pub fn count(&self) -> usize {
        self.tabs.borrow().len()
    }

    /// Index de l'onglet qui porte `page`.
    pub fn index_of(&self, page: &impl Widget) -> Option<usize> {
        let id = page.widget_id();
        self.tabs.borrow().iter().position(|(p, _)| *p == id)
    }

    /// Affiche l'onglet `i`.
    pub fn set_current_index(&self, i: usize) {
        if i >= self.count() {
            return;
        }
        ctx().set(self.id, Prop::CurrentPage(i));
        if self.current.get() != Some(i) {
            self.current.set(Some(i));
            self.current_changed.emit(&Some(i));
        }
    }

    /// Index de l'onglet affiché.
    pub fn current_index(&self) -> Option<usize> {
        self.current.get()
    }

    /// Description d'un onglet.
    pub fn tab(&self, i: usize) -> Option<TabItem> {
        self.tabs.borrow().get(i).map(|(_, t)| t.clone())
    }

    /// Modifie la description d'un onglet (titre, icône, état modifié…).
    pub fn update_tab(&self, i: usize, f: impl FnOnce(&mut TabItem)) {
        let changed = {
            let mut tabs = self.tabs.borrow_mut();
            let Some((_, t)) = tabs.get_mut(i) else {
                return;
            };
            let before = t.clone();
            f(t);
            *t != before
        };
        if changed {
            self.push();
        }
    }

    /// Change le titre d'un onglet.
    pub fn set_tab_title(&self, i: usize, title: &str) {
        self.update_tab(i, |t| t.title = title.into());
    }

    /// Change l'icône d'un onglet.
    pub fn set_tab_icon(&self, i: usize, icon: Option<StandardIcon>) {
        self.update_tab(i, |t| t.icon = icon);
    }

    /// Indicateur « document modifié ».
    pub fn set_tab_modified(&self, i: usize, modified: bool) {
        self.update_tab(i, |t| t.modified = modified);
    }

    fn push(&self) {
        let items = self.tabs.borrow().iter().map(|(_, t)| t.clone()).collect();
        ctx().set(self.id, Prop::Tabs(items));
    }

    /// Onglet actif (après un clic, un ajout ou un retrait).
    pub fn current_changed(&self) -> &Signal<Option<usize>> {
        &self.current_changed
    }

    /// L'utilisateur demande la fermeture de l'onglet (bouton ×, clic du
    /// milieu, Ctrl+W selon l'OS).
    pub fn close_requested(&self) -> &Signal<usize> {
        &self.close_requested
    }
}

impl Default for TabWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl_widget!(Splitter, TabWidget);

// ── Menus ───────────────────────────────────────────────────────────────

#[derive(Clone)]
enum Entry {
    Action(Action),
    Separator,
    Submenu(Menu),
}

/// Menu d'application (`QMenu`) fait d'[`Action`]s ; voir
/// [`crate::MainWindow::set_menu_bar`].
///
/// ```ignore
/// let save = Action::new("file.save", "Enregistrer").with_shortcut("Primary+S");
/// let file = Menu::new("Fichier").action(&save).separator().action(&quit);
/// window.set_menu_bar(&[file, edit, view]);
/// ```
#[derive(Clone)]
pub struct Menu {
    title: String,
    entries: Vec<Entry>,
}

impl Menu {
    /// Menu vide.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.into(),
            entries: Vec::new(),
        }
    }

    /// Ajoute une action, avec son icône et son raccourci.
    pub fn action(mut self, a: &Action) -> Self {
        self.entries.push(Entry::Action(a.clone()));
        self
    }

    /// Ajoute un séparateur.
    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    /// Ajoute un sous-menu.
    pub fn submenu(mut self, m: Menu) -> Self {
        self.entries.push(Entry::Submenu(m));
        self
    }

    /// Toutes les actions du menu et de ses sous-menus.
    pub(crate) fn actions(&self, out: &mut Vec<Action>) {
        for e in &self.entries {
            match e {
                Entry::Action(a) => out.push(a.clone()),
                Entry::Submenu(m) => m.actions(out),
                Entry::Separator => {}
            }
        }
    }

    pub(crate) fn to_platform(&self) -> nativeui_platform::Menu {
        nativeui_platform::Menu {
            title: self.title.clone(),
            entries: self
                .entries
                .iter()
                .map(|e| match e {
                    Entry::Action(a) => {
                        let d = a.definition();
                        MenuEntry::Item(MenuItem {
                            shortcut: a.shortcut(),
                            enabled: d.enabled,
                            icon: d.icon,
                            ..MenuItem::new(&d.id, &d.title)
                        })
                    }
                    Entry::Separator => MenuEntry::Separator,
                    Entry::Submenu(m) => MenuEntry::Submenu(m.to_platform()),
                })
                .collect(),
        }
    }
}
