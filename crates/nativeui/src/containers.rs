//! Conteneurs : fenêtre, pile de pages, carte, zone défilante.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use nativeui_core::{Material, Property, Signal};
use nativeui_platform::{
    ActionRole, LifecycleEvent, Margins, NavItem, Prop, Shortcut, StackTransition, StandardIcon, SwipeDirection, SwipePages, Tone, ToolbarAction, UiEvent, WidgetId,
    WidgetKind,
};

use crate::workbench::Menu;

use crate::widget::{bind, ctx, impl_widget, set_only_child, Widget};

// ── Action ──────────────────────────────────────────────────────────────

/// Action de barre d'outils (`QAction`). Placée par chaque backend selon
/// la convention de l'OS (toolbar macOS, header bar GNOME, barre de titre /
/// CommandBar WinUI).
#[derive(Clone)]
pub struct Action {
    def: Rc<RefCell<ToolbarAction>>,
    shortcut: Rc<Cell<Option<Shortcut>>>,
    triggered: Signal<()>,
}

impl Action {
    /// Action de titre `title`, reconnue par `id`.
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            def: Rc::new(RefCell::new(ToolbarAction {
                id: id.into(),
                title: title.into(),
                icon: None,
                role: ActionRole::Primary,
                enabled: true,
            })),
            shortcut: Rc::new(Cell::new(None)),
            triggered: Signal::new(),
        }
    }

    /// Ajoute une icône.
    pub fn with_icon(self, icon: StandardIcon) -> Self {
        self.def.borrow_mut().icon = Some(icon);
        self
    }

    /// Action annexe (placée à l'écart de l'action principale).
    pub fn secondary(self) -> Self {
        self.def.borrow_mut().role = ActionRole::Secondary;
        self
    }

    /// Raccourci clavier, ex. `"Primary+S"` (Ctrl sous Windows et Linux,
    /// ⌘ sous macOS), `"F5"`, `"Primary+Shift+P"`. Affiché et actif quand
    /// l'action est dans un menu ([`MainWindow::set_menu_bar`]).
    ///
    /// # Panics
    /// Si le raccourci est mal formé (erreur de programmation).
    pub fn with_shortcut(self, shortcut: &str) -> Self {
        let sc = Shortcut::parse(shortcut).unwrap_or_else(|| panic!("raccourci invalide : {shortcut:?}"));
        self.shortcut.set(Some(sc));
        self
    }

    /// Raccourci clavier.
    pub fn shortcut(&self) -> Option<Shortcut> {
        self.shortcut.get()
    }

    /// Identifiant.
    pub fn id(&self) -> String {
        self.def.borrow().id.clone()
    }

    pub(crate) fn definition(&self) -> ToolbarAction {
        self.def.borrow().clone()
    }

    /// L'action est choisie : bouton, menu ou raccourci.
    pub fn triggered(&self) -> &Signal<()> {
        &self.triggered
    }

    /// Déclenche l'action par le code.
    pub fn trigger(&self) {
        self.triggered.emit(&());
    }
}

// ── MainWindow ──────────────────────────────────────────────────────────

#[derive(Default)]
struct WindowState {
    nav: Vec<NavItem>,
    footer: Vec<NavItem>,
    stack: Option<StackedWidget>,
    /// Id des pages dans l'ordre de la pile.
    pages: Vec<String>,
    current: Option<String>,
    actions: Vec<Action>,
    menus: Vec<Menu>,
    menu_actions: Vec<Action>,
    /// Titres des pages hors navigation.
    titles: Vec<(String, String)>,
}

/// Point de rupture : `apply(true)` sous `max_width`, `apply(false)` au-dessus.
struct Breakpoint {
    max_width: i32,
    active: Cell<bool>,
    apply: Box<dyn Fn(bool)>,
}

/// Fenêtre principale (`QMainWindow`).
///
/// Avec [`MainWindow::add_page`], la fenêtre adopte la structure de
/// navigation native de chaque OS (barre latérale repliable, titre de page,
/// actions et recherche placées selon les conventions).
#[derive(Clone)]
pub struct MainWindow {
    id: WidgetId,
    state: Rc<RefCell<WindowState>>,
    sidebar_visible: Rc<Cell<bool>>,
    close_requested: Signal<()>,
    resized: Signal<(i32, i32)>,
    active_changed: Signal<bool>,
    /// Dernière largeur connue (demandée par `resize` ou signalée par l'OS).
    width: Rc<Cell<i32>>,
    breakpoints: Rc<RefCell<Vec<Rc<Breakpoint>>>>,
    current_page_changed: Signal<String>,
    sidebar_toggled: Signal<bool>,
    search_changed: Signal<String>,
    files_dropped: Signal<Vec<std::path::PathBuf>>,
    back_requested: Signal<()>,
    swiped: Signal<SwipeDirection>,
    action_triggered: Signal<String>,
}

impl MainWindow {
    /// Fenêtre vide, pas encore affichée.
    pub fn new() -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Window);
        let w = Self {
            id,
            state: Rc::new(RefCell::new(WindowState::default())),
            sidebar_visible: Rc::new(Cell::new(true)),
            close_requested: Signal::new(),
            resized: Signal::new(),
            active_changed: Signal::new(),
            width: Rc::new(Cell::new(0)),
            breakpoints: Rc::new(RefCell::new(Vec::new())),
            current_page_changed: Signal::new(),
            sidebar_toggled: Signal::new(),
            search_changed: Signal::new(),
            files_dropped: Signal::new(),
            back_requested: Signal::new(),
            swiped: Signal::new(),
            action_triggered: Signal::new(),
        };
        // Le gestionnaire ne garde qu'une copie « faible » de l'état utile.
        let me = w.clone();
        c.on_event(
            id,
            Rc::new(move |e| match e {
                UiEvent::CloseRequested(_) => me.close_requested.emit(&()),
                UiEvent::Resized { width, height, .. } => {
                    me.update_width(*width);
                    me.resized.emit(&(*width, *height));
                }
                UiEvent::Lifecycle(LifecycleEvent::WindowActivated(_, on)) => me.active_changed.emit(on),
                UiEvent::NavigationSelected(_, page) => me.set_current_page(page),
                UiEvent::SidebarToggled(_, v) => {
                    me.sidebar_visible.set(*v);
                    me.sidebar_toggled.emit(v);
                }
                UiEvent::ActionTriggered(_, aid) => {
                    let action = {
                        let s = me.state.borrow();
                        s.actions.iter().chain(s.menu_actions.iter()).find(|a| a.id() == *aid).cloned()
                    };
                    match action {
                        Some(a) => a.trigger(),
                        // Raccourci de fenêtre ou entrée d'un menu de navigation.
                        None => me.action_triggered.emit(aid),
                    }
                }
                UiEvent::BackRequested(_) => me.back_requested.emit(&()),
                UiEvent::SearchChanged(_, text) => me.search_changed.emit(text),
                UiEvent::FilesDropped { paths, .. } => me.files_dropped.emit(paths),
                _ => {}
            }),
        );
        w
    }

    /// Titre de la fenêtre.
    pub fn set_window_title(&self, title: &str) {
        ctx().set(self.id, Prop::Title(title.into()));
    }

    /// Sous-titre (sous le titre GNOME, `subtitle` macOS, en-tête WinUI).
    pub fn set_subtitle(&self, subtitle: &str) {
        ctx().set(self.id, Prop::Subtitle(subtitle.into()));
    }

    /// Le sous-titre suit une propriété.
    pub fn bind_subtitle(&self, p: &Property<String>) {
        bind(self.id, p, |s| Prop::Subtitle(s.clone()));
    }

    /// Taille du contenu, en pixels logiques.
    pub fn resize(&self, width: i32, height: i32) {
        ctx().set(self.id, Prop::DefaultSize { width, height });
        self.update_width(width);
    }

    /// Largeur actuelle de la fenêtre en pixels logiques (0 tant qu'elle est
    /// inconnue).
    pub fn width(&self) -> i32 {
        self.width.get()
    }

    /// Point de rupture adaptatif, comme `AdwBreakpoint` (GNOME),
    /// `AdaptiveTrigger` (WinUI) ou une media query CSS : `apply(true)` est
    /// appelé quand la largeur de la fenêtre passe à `max_width` ou moins,
    /// `apply(false)` quand elle repasse au-dessus. L'interface est décrite pour
    /// une fenêtre large ; `apply(true)` est appelé tout de suite si la fenêtre
    /// est déjà plus étroite.
    ///
    /// ```ignore
    /// window.add_breakpoint(720, move |narrow| stats.set_cell(&card, ...));
    /// ```
    pub fn add_breakpoint(&self, max_width: i32, apply: impl Fn(bool) + 'static) {
        let bp = Rc::new(Breakpoint { max_width, active: Cell::new(false), apply: Box::new(apply) });
        self.breakpoints.borrow_mut().push(bp.clone());
        Self::evaluate(&bp, self.width.get());
    }

    fn update_width(&self, width: i32) {
        if width <= 0 || width == self.width.get() {
            return;
        }
        self.width.set(width);
        // Copie : un point de rupture peut en ajouter d'autres.
        let mut bps: Vec<_> = self.breakpoints.borrow().clone();
        // Comme des media queries en cascade : on défait d'abord les plus
        // étroits, puis on applique les plus larges en premier, pour que le
        // point le plus étroit actif ait toujours le dernier mot.
        bps.sort_by_key(|b| b.max_width);
        for bp in bps.iter().filter(|b| b.active.get()) {
            Self::evaluate(bp, width);
        }
        for bp in bps.iter().rev() {
            Self::evaluate(bp, width);
        }
    }

    fn evaluate(bp: &Breakpoint, width: i32) {
        let narrow = width > 0 && width <= bp.max_width;
        if narrow != bp.active.get() {
            bp.active.set(narrow);
            (bp.apply)(narrow);
        }
    }

    /// Densité compacte (outils, IDE) : barres, boutons, onglets, champs et
    /// lignes de liste plus serrés, texte un peu plus petit. Densité
    /// « Compact » de WinUI 3 ; règles CSS sous GNOME ; AppKit est déjà
    /// dense et ne change pas.
    pub fn set_compact(&self, compact: bool) {
        ctx().set(self.id, Prop::Compact(compact));
    }

    /// Accepte les fichiers et dossiers déposés sur la fenêtre (depuis
    /// l'Explorateur, le Finder, Fichiers) : voir [`MainWindow::files_dropped`].
    pub fn set_accept_file_drops(&self, accept: bool) {
        ctx().set(self.id, Prop::AcceptDrops(accept));
    }

    /// Fichiers ou dossiers déposés sur la fenêtre (hors des widgets qui
    /// acceptent eux-mêmes les dépôts).
    pub fn files_dropped(&self) -> &Signal<Vec<std::path::PathBuf>> {
        &self.files_dropped
    }

    /// Taille en dessous de laquelle on ne peut pas réduire la fenêtre.
    pub fn set_minimum_window_size(&self, width: i32, height: i32) {
        ctx().set(self.id, Prop::MinSize { width, height });
    }

    /// Contenu unique (fenêtre sans navigation).
    pub fn set_central_widget(&self, w: &impl Widget) {
        ctx().append(self.id, w.widget_id());
    }

    // ── Navigation ──

    /// Ajoute une page accessible depuis la barre latérale.
    pub fn add_page(&self, item: NavItem, page: &impl Widget) {
        self.push_page(item, page, false);
    }

    /// Ajoute une page en pied de barre latérale (Paramètres, Compte…).
    pub fn add_footer_page(&self, item: NavItem, page: &impl Widget) {
        self.push_page(item, page, true);
    }

    fn push_page(&self, item: NavItem, page: &impl Widget, footer: bool) {
        let first = {
            let mut s = self.state.borrow_mut();
            if s.stack.is_none() {
                s.stack = Some(self.new_stack());
            }
            s.stack.as_ref().unwrap().add_widget(page);
            s.pages.push(item.id.clone());
            let first = s.current.is_none();
            if footer {
                s.footer.push(item.clone());
            } else {
                s.nav.push(item.clone());
            }
            first
        };
        self.push_navigation();
        if first {
            self.set_current_page(&item.id);
        }
    }

    fn push_navigation(&self) {
        let (items, footer) = {
            let s = self.state.borrow();
            (s.nav.clone(), s.footer.clone())
        };
        ctx().set(self.id, Prop::Navigation { items, footer });
    }

    /// Affiche la page `id` et la sélectionne dans la barre latérale.
    pub fn set_current_page(&self, page: &str) {
        let (index, title, in_nav, changed) = {
            let mut s = self.state.borrow_mut();
            let Some(index) = s.pages.iter().position(|p| p == page) else { return };
            let nav = s.nav.iter().chain(s.footer.iter()).find(|i| i.id == page).map(|i| i.title.clone());
            let in_nav = nav.is_some();
            let title = nav.or_else(|| s.titles.iter().find(|(i, _)| i == page).map(|(_, t)| t.clone()));
            let changed = s.current.as_deref() != Some(page);
            s.current = Some(page.to_string());
            (index, title.unwrap_or_default(), in_nav, changed)
        };
        if let Some(stack) = self.state.borrow().stack.clone() {
            stack.set_current_index(index);
        }
        let c = ctx();
        // Une page cachée (détail) ne laisse aucune entrée sélectionnée : un
        // clic sur n'importe quelle entrée y ramène.
        c.set(self.id, Prop::SelectedNavigation(if in_nav { page.into() } else { String::new() }));
        c.set(self.id, Prop::PageTitle(title));
        if changed {
            self.current_page_changed.emit(&page.to_string());
        }
    }

    /// Met une entrée de navigation en évidence sans changer de page (guide
    /// de démarrage) ; `None` : revient à l'entrée de la page affichée.
    pub fn highlight_navigation(&self, page: Option<&str>) {
        let sel = {
            let s = self.state.borrow();
            let in_nav = |p: &str| s.nav.iter().chain(s.footer.iter()).any(|i| i.id == p);
            match page {
                Some(p) if in_nav(p) => p.to_string(),
                _ => s.current.clone().filter(|c| in_nav(c)).unwrap_or_default(),
            }
        };
        ctx().set(self.id, Prop::SelectedNavigation(sel));
    }

    /// Ajoute une page sans entrée de navigation (détail, connexion…),
    /// affichée par [`MainWindow::set_current_page`].
    pub fn add_hidden_page(&self, id: &str, title: &str, page: &impl Widget) {
        let mut s = self.state.borrow_mut();
        if s.stack.is_none() {
            s.stack = Some(self.new_stack());
        }
        s.stack.as_ref().unwrap().add_widget(page);
        s.pages.push(id.to_string());
        s.titles.push((id.to_string(), title.to_string()));
    }

    /// Remplace les entrées de navigation (pages ajoutées par
    /// [`MainWindow::add_hidden_page`]). Une entrée à menu n'est pas une page.
    /// Sans entrée, la barre latérale disparaît (écran de connexion).
    pub fn set_navigation(&self, items: Vec<NavItem>, footer: Vec<NavItem>) {
        {
            let mut s = self.state.borrow_mut();
            s.nav = items;
            s.footer = footer;
        }
        self.push_navigation();
        if let Some(cur) = self.current_page() {
            let in_nav = self.state.borrow().nav.iter().chain(self.state.borrow().footer.iter()).any(|i| i.id == cur);
            ctx().set(self.id, Prop::SelectedNavigation(if in_nav { cur } else { String::new() }));
        }
    }

    /// Titre de la page affichée.
    pub fn set_page_title(&self, title: &str) {
        ctx().set(self.id, Prop::PageTitle(title.into()));
    }

    /// Transition de la prochaine page affichée.
    pub fn set_page_transition(&self, t: StackTransition) {
        if let Some(stack) = self.state.borrow().stack.clone() {
            ctx().set(stack.widget_id(), Prop::StackTransition(t));
        }
    }

    /// La pile des pages, posée dans la fenêtre.
    fn new_stack(&self) -> StackedWidget {
        let stack = StackedWidget::new();
        ctx().append(self.id, stack.widget_id());
        let swiped = self.swiped.clone();
        stack.swiped().connect(move |d| swiped.emit(d));
        stack
    }

    /// Pages atteintes par un balayage à deux doigts sur le pavé tactile, à
    /// la manière du système : la page suit les doigts (GNOME, macOS), une
    /// flèche apparaît au bord (Windows). `None` : rien de ce côté. À
    /// redonner à chaque changement de l'historique ; [`MainWindow::swiped`]
    /// signale un geste mené à son terme.
    pub fn set_swipe_pages(&self, back: Option<&str>, forward: Option<&str>) {
        let s = self.state.borrow();
        let index = |p: Option<&str>| p.and_then(|p| s.pages.iter().position(|x| x == p));
        if let Some(stack) = &s.stack {
            stack.set_swipe_pages(SwipePages { back: index(back), forward: index(forward) });
        }
    }

    /// Un geste a mené à la page précédente ou suivante, déjà affichée :
    /// l'application met à jour son historique et appelle
    /// [`MainWindow::set_current_page`], sans transition.
    pub fn swiped(&self) -> &Signal<SwipeDirection> {
        &self.swiped
    }

    /// Bouton « Retour » natif de la fenêtre.
    pub fn set_back_enabled(&self, v: bool) {
        ctx().set(self.id, Prop::BackEnabled(v));
    }

    /// Bouton Retour.
    pub fn back_requested(&self) -> &Signal<()> {
        &self.back_requested
    }

    /// Raccourcis clavier de la fenêtre hors menus : `action_triggered`
    /// reçoit leur identifiant.
    pub fn set_shortcuts(&self, shortcuts: Vec<(String, Shortcut)>) {
        ctx().set(self.id, Prop::WindowShortcuts(shortcuts));
    }

    /// Raccourci de fenêtre ou entrée d'un menu de navigation choisi
    /// (identifiants qui ne sont pas des [`Action`]).
    pub fn action_triggered(&self) -> &Signal<String> {
        &self.action_triggered
    }

    /// Message éphémère en bas de la fenêtre.
    pub fn toast(&self, text: &str, tone: Tone) {
        ctx().set(self.id, Prop::Toast { text: text.into(), tone });
    }

    /// Identifiant de la page affichée.
    pub fn current_page(&self) -> Option<String> {
        self.state.borrow().current.clone()
    }

    /// Une autre page s'affiche.
    pub fn current_page_changed(&self) -> &Signal<String> {
        &self.current_page_changed
    }

    /// Pastille d'une entrée de navigation (`None` pour l'effacer).
    pub fn set_page_badge(&self, page: &str, badge: Option<&str>) {
        let changed = {
            let mut s = self.state.borrow_mut();
            let s = &mut *s;
            let mut changed = false;
            for i in s.nav.iter_mut().chain(s.footer.iter_mut()) {
                if i.id == page && i.badge.as_deref() != badge {
                    i.badge = badge.map(str::to_string);
                    changed = true;
                }
            }
            changed
        };
        if changed {
            self.push_navigation();
        }
    }

    /// Titre affiché en tête de la barre latérale (GNOME, macOS ≤ 15).
    pub fn set_sidebar_title(&self, title: &str) {
        ctx().set(self.id, Prop::SidebarTitle(title.into()));
    }

    /// Affiche ou replie la barre latérale (masquée sur macOS/GNOME,
    /// mode compact sous Windows).
    pub fn set_sidebar_visible(&self, v: bool) {
        self.sidebar_visible.set(v);
        ctx().set(self.id, Prop::SidebarVisible(v));
    }

    /// La barre latérale est-elle visible ?
    pub fn is_sidebar_visible(&self) -> bool {
        self.sidebar_visible.get()
    }

    /// La barre latérale s'ouvre ou se ferme.
    pub fn sidebar_toggled(&self) -> &Signal<bool> {
        &self.sidebar_toggled
    }

    // ── Actions & recherche ──

    /// Ajoute une action à la barre d'outils.
    pub fn add_action(&self, action: &Action) {
        self.state.borrow_mut().actions.push(action.clone());
        self.push_actions();
    }

    /// Remplace les actions de la barre d'outils : celles de l'écran affiché.
    pub fn set_actions(&self, actions: &[Action]) {
        self.state.borrow_mut().actions = actions.to_vec();
        self.push_actions();
    }

    /// Active ou grise une action, dans la barre d'outils comme dans les
    /// menus.
    pub fn set_action_enabled(&self, id: &str, enabled: bool) {
        let (mut toolbar, mut menu) = (false, false);
        {
            let s = self.state.borrow();
            for (a, in_menu) in s.actions.iter().map(|a| (a, false)).chain(s.menu_actions.iter().map(|a| (a, true))) {
                if a.id() == id && a.def.borrow().enabled != enabled {
                    a.def.borrow_mut().enabled = enabled;
                    if in_menu {
                        menu = true;
                    } else {
                        toolbar = true;
                    }
                }
            }
            // Une même action peut figurer aux deux endroits.
            toolbar |= menu && s.actions.iter().any(|a| a.id() == id);
            menu |= toolbar && s.menu_actions.iter().any(|a| a.id() == id);
        }
        if toolbar {
            self.push_actions();
        }
        if menu {
            self.push_menus();
        }
    }

    /// Menus de l'application, placés selon la convention de l'OS : barre
    /// de menus macOS, `MenuBar` sous la barre de titre WinUI, menu
    /// principal (☰) de la header bar GNOME. Les raccourcis des actions
    /// sont actifs dans toute la fenêtre.
    pub fn set_menu_bar(&self, menus: &[Menu]) {
        {
            let mut s = self.state.borrow_mut();
            s.menus = menus.to_vec();
            s.menu_actions.clear();
            let mut all = Vec::new();
            for m in menus {
                m.actions(&mut all);
            }
            s.menu_actions = all;
        }
        self.push_menus();
    }

    fn push_menus(&self) {
        let menus = self.state.borrow().menus.iter().map(Menu::to_platform).collect();
        ctx().set(self.id, Prop::MenuBar(menus));
    }

    fn push_actions(&self) {
        let defs = self.state.borrow().actions.iter().map(|a| a.def.borrow().clone()).collect();
        ctx().set(self.id, Prop::ToolbarActions(defs));
    }

    /// Active la recherche native de la fenêtre.
    pub fn enable_search(&self, placeholder: &str) {
        ctx().set(self.id, Prop::Search(Some(placeholder.into())));
    }

    /// Retire la recherche (un écran où il n'y a rien à chercher).
    pub fn disable_search(&self) {
        ctx().set(self.id, Prop::Search(None));
    }

    /// Texte du champ de recherche.
    pub fn search_changed(&self) -> &Signal<String> {
        &self.search_changed
    }

    // ── Cycle de vie ──

    /// Affiche la fenêtre.
    pub fn show(&self) {
        ctx().present(self.id);
    }

    /// Ferme la fenêtre.
    pub fn close(&self) {
        ctx().close_window(self.id);
    }

    /// Avec `true`, fermer la fenêtre (bouton de la barre de titre, Alt+F4,
    /// ⌘W) émet seulement [`MainWindow::close_requested`] : l'application
    /// demande quoi faire des documents non enregistrés puis appelle
    /// [`MainWindow::close`].
    pub fn set_confirm_close(&self, confirm: bool) {
        ctx().set_close_guard(self.id, confirm);
    }

    /// L'utilisateur veut fermer (voir [`MainWindow::set_confirm_close`]).
    pub fn close_requested(&self) -> &Signal<()> {
        &self.close_requested
    }

    /// Nouvelle taille, en pixels logiques.
    pub fn resized(&self) -> &Signal<(i32, i32)> {
        &self.resized
    }

    /// La fenêtre devient (`true`) ou cesse d'être (`false`) la fenêtre
    /// active, celle qui reçoit le clavier
    /// ([`Capability::WindowFocusEvents`](crate::Capability::WindowFocusEvents)).
    pub fn active_changed(&self) -> &Signal<bool> {
        &self.active_changed
    }

    /// Capture le contenu de la fenêtre en PNG (`QWidget::grab`).
    pub fn grab(&self, path: impl AsRef<Path>) -> nativeui_platform::PlatformResult<()> {
        ctx().grab_to_png(self.id, path.as_ref())
    }
}

impl Default for MainWindow {
    fn default() -> Self {
        Self::new()
    }
}

// ── StackedWidget ───────────────────────────────────────────────────────

/// Pile de pages, une seule visible (`QStackedWidget`).
#[derive(Clone)]
pub struct StackedWidget {
    id: WidgetId,
    current: Rc<Cell<usize>>,
    swipe: Rc<Cell<SwipePages>>,
    swiped: Signal<SwipeDirection>,
}

impl StackedWidget {
    /// Pile vide.
    pub fn new() -> Self {
        let c = ctx();
        let w = Self { id: c.create(WidgetKind::Stack), current: Rc::default(), swipe: Rc::default(), swiped: Signal::new() };
        let (current, swipe, swiped) = (w.current.clone(), w.swipe.clone(), w.swiped.clone());
        c.on_event(
            w.id,
            Rc::new(move |e| {
                if let UiEvent::PageSwiped(_, d) = e {
                    if let Some(i) = swipe.get().target(*d) {
                        current.set(i);
                        swiped.emit(d);
                    }
                }
            }),
        );
        w
    }

    /// Ajoute une page ; renvoie son index.
    pub fn add_widget(&self, w: &impl Widget) -> usize {
        let c = ctx();
        c.append(self.id, w.widget_id());
        c.children(self.id).len() - 1
    }

    /// Retire une page sans la détruire. La page affichée le reste ; si c'est
    /// elle, la suivante prend sa place, ou la dernière.
    pub fn remove_widget(&self, w: &impl Widget) {
        let c = ctx();
        let Some(i) = c.children(self.id).iter().position(|p| *p == w.widget_id()) else { return };
        c.remove(self.id, w.widget_id());
        let (now, left) = (self.current.get(), c.children(self.id).len());
        let next = if i < now { now - 1 } else { now }.min(left.saturating_sub(1));
        self.set_current_index(next);
    }

    /// Affiche la page `i`.
    pub fn set_current_index(&self, i: usize) {
        self.current.set(i);
        ctx().set(self.id, Prop::CurrentPage(i));
    }

    /// Index de la page affichée.
    pub fn current_index(&self) -> usize {
        self.current.get()
    }

    /// Pages atteintes par un balayage à deux doigts sur le pavé tactile
    /// (voir [`MainWindow::set_swipe_pages`]).
    pub fn set_swipe_pages(&self, pages: SwipePages) {
        self.swipe.set(pages);
        ctx().set(self.id, Prop::SwipePages(pages));
    }

    /// Un geste a mené à la page précédente ou suivante, déjà affichée.
    pub fn swiped(&self) -> &Signal<SwipeDirection> {
        &self.swiped
    }

    /// Transition du prochain changement de page.
    pub fn set_transition(&self, t: StackTransition) {
        ctx().set(self.id, Prop::StackTransition(t));
    }

    /// Nombre de pages.
    pub fn count(&self) -> usize {
        ctx().children(self.id).len()
    }
}

impl Default for StackedWidget {
    fn default() -> Self {
        Self::new()
    }
}

// ── Card ────────────────────────────────────────────────────────────────

/// Surface arrondie au style de la plateforme (carte Adwaita, carte
/// Fluent, boîte AppKit), éventuellement en verre là où il existe.
#[derive(Clone)]
pub struct Card {
    id: WidgetId,
}

impl Card {
    /// Carte dans le style du système.
    pub fn new() -> Self {
        let id = ctx().create(WidgetKind::Card);
        ctx().set(id, Prop::Padding(Margins::all(16)));
        Self { id }
    }

    /// Carte en verre là où l'OS en propose (Liquid Glass, Acrylic,
    /// Vibrancy) ; carte standard ailleurs.
    pub fn glass() -> Self {
        let c = Self::new();
        ctx().set_material(c.id, &Material::Glass);
        c
    }

    /// Contenu de la carte, à la place du précédent.
    pub fn set_widget(&self, w: &impl Widget) {
        set_only_child(self.id, w);
    }

    /// Comme [`Card::set_widget`], pour une disposition (lisibilité Qt).
    pub fn set_layout(&self, l: &impl Widget) {
        self.set_widget(l);
    }

    /// Marge intérieure, égale des quatre côtés.
    pub fn set_padding(&self, px: i32) {
        ctx().set(self.id, Prop::Padding(Margins::all(px)));
    }

    /// Marges intérieures.
    pub fn set_padding_margins(&self, m: Margins) {
        ctx().set(self.id, Prop::Padding(m));
    }

    /// Rayon des coins.
    pub fn set_corner_radius(&self, px: i32) {
        ctx().set(self.id, Prop::CornerRadius(px));
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

// ── ScrollArea ──────────────────────────────────────────────────────────

/// Zone défilante (`QScrollArea`).
#[derive(Clone)]
pub struct ScrollArea {
    id: WidgetId,
}

impl ScrollArea {
    /// Zone vide.
    pub fn new() -> Self {
        Self { id: ctx().create(WidgetKind::ScrollArea) }
    }

    /// Contenu à faire défiler.
    pub fn set_widget(&self, w: &impl Widget) {
        set_only_child(self.id, w);
    }

    /// Fait défiler jusqu'à `offset` pixels logiques depuis le haut.
    pub fn scroll_to(&self, offset: f64) {
        ctx().set(self.id, Prop::ScrollOffset(offset));
    }

    /// Suit la fin du contenu quand il grandit (journal, sortie), tant que
    /// l'utilisateur n'a pas remonté la barre de défilement.
    pub fn set_follow_end(&self, follow: bool) {
        ctx().set(self.id, Prop::FollowEnd(follow));
    }
}

impl Default for ScrollArea {
    fn default() -> Self {
        Self::new()
    }
}

impl_widget!(MainWindow, StackedWidget, Card, ScrollArea);
