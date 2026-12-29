//! Navigation qui s'adapte à la classe de taille : onglets en bas ou sur le
//! côté, liste et détail côte à côte ou l'un après l'autre.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui::{
    Align, GridLayout, HBoxLayout, Icon, Label, MainWindow, Separator, Signal, StackTransition, StackedWidget, StandardIcon, TextStyle, Tone,
    VBoxLayout, Widget, WidgetExt, WidgetId,
};
use nativeui_core::Context;
use nativeui_platform::{AccessibleRole, AccessibleState, NavItem, Platform, Prop, ScreenMetrics, UiEvent};

use crate::{Navigator, ScreenInfo, SizeClass};

/// Identifiant du bouton de recherche dans la barre du système.
const SEARCH: &str = "nativeui.search";

/// L'état vit autant que le widget, même si l'application n'en garde pas
/// la poignée.
fn keep<T: 'static>(id: WidgetId, state: &Rc<T>) {
    let s = state.clone();
    Context::current().add_handler(id, Rc::new(move |_| { let _ = &s; }));
}

/// Bouton d'onglet : une icône au-dessus d'un titre.
struct TabButton {
    root: VBoxLayout,
    icon: Icon,
    label: Label,
}

impl TabButton {
    fn new(title: &str, icon: StandardIcon) -> Self {
        let root = VBoxLayout::with_spacing(4);
        // Toute la largeur au titre : « Measurements » tient sur cinq onglets.
        root.set_margins(nativeui::Margins { left: 0, top: 8, right: 0, bottom: 8 });
        root.set_minimum_size(64, 48);
        root.set_accessible_role(AccessibleRole::Tab);
        root.set_accessible_name(title);
        let icon = Icon::sized(icon, 24);
        icon.set_alignment(Align::Center, Align::Center);
        let label = Label::new(title);
        label.set_text_style(TextStyle::Caption);
        label.set_alignment(Align::Center, Align::Center);
        // Le bouton porte déjà le nom : ne pas le lire deux fois.
        icon.set_accessible_hidden(true);
        label.set_accessible_hidden(true);
        root.add_widget(&icon);
        root.add_widget(&label);
        Self { root, icon, label }
    }

    fn set_selected(&self, selected: bool) {
        let tone = if selected { Tone::Accent } else { Tone::Dim };
        self.icon.set_tone(tone);
        self.label.set_tone(tone);
        self.root.set_accessible_state(AccessibleState { selected: Some(selected), ..Default::default() });
    }
}

struct TabsState {
    grid: GridLayout,
    pages: StackedWidget,
    bottom: VBoxLayout,
    bar: HBoxLayout,
    side: HBoxLayout,
    rail: VBoxLayout,
    /// Pour chaque onglet, son bouton dans la barre du bas et sur le côté.
    buttons: RefCell<Vec<[TabButton; 2]>>,
    /// Pile d'écrans de chaque onglet qui en a une.
    navigators: RefCell<Vec<Option<Navigator>>>,
    at_bottom: Cell<Option<bool>>,
    current: Cell<Option<usize>>,
    changed: Signal<usize>,
    /// Barre d'onglets du système : la fenêtre, les entrées et la recherche.
    native: Cell<Option<WidgetId>>,
    entries: RefCell<Vec<NavItem>>,
    search: RefCell<Option<(NavItem, Rc<dyn Fn()>)>>,
}

impl TabsState {
    /// Donne les entrées à la barre du système.
    fn push(&self) {
        let Some(window) = self.native.get() else { return };
        let footer = self.search.borrow().iter().map(|s| s.0.clone()).collect();
        Context::current().set(window, Prop::Navigation { items: self.entries.borrow().clone(), footer });
    }

    fn native_selected(&self, id: &str) {
        if id == SEARCH {
            let f = self.search.borrow().as_ref().map(|s| s.1.clone());
            return f.into_iter().for_each(|f| f());
        }
        let Some(i) = self.entries.borrow().iter().position(|n| n.id == id) else { return };
        // Retoucher l'onglet affiché ramène à son premier écran.
        match self.navigator().filter(|_| self.current.get() == Some(i)) {
            Some(n) => {
                n.pop_to_root();
            }
            None => self.select(i),
        }
    }

    fn adapt(&self, m: &ScreenMetrics) {
        if self.native.get().is_some() {
            return;
        }
        // Un téléphone en paysage n'a pas la hauteur de cinq destinations
        // empilées (0 : pas encore mesuré).
        let low = m.height > 0.0 && m.height < 480.0;
        let at_bottom = low || SizeClass::from_width(m.width) == SizeClass::Compact;
        if self.at_bottom.replace(Some(at_bottom)) != Some(at_bottom) {
            self.bottom.set_visible(at_bottom);
            self.side.set_visible(!at_bottom);
        }
    }

    fn select(&self, index: usize) {
        if index >= self.buttons.borrow().len() || self.current.get() == Some(index) {
            return;
        }
        self.current.set(Some(index));
        for (i, pair) in self.buttons.borrow().iter().enumerate() {
            pair.iter().for_each(|b| b.set_selected(i == index));
        }
        self.pages.set_current_index(index);
        if let (Some(w), Some(n)) = (self.native.get(), self.entries.borrow().get(index)) {
            Context::current().set(w, Prop::SelectedNavigation(n.id.clone()));
        }
        self.changed.emit(&index);
    }

    fn navigator(&self) -> Option<Navigator> {
        self.navigators.borrow().get(self.current.get()?)?.clone()
    }

    fn can_go_back(&self) -> bool {
        self.navigator().is_some_and(|n| n.can_go_back())
    }
}

/// Destinations principales d'une application (deux à cinq) : barre en bas en
/// `Compact` ou si l'écran est bas (téléphone en paysage), colonne sur le côté
/// au-delà. Chaque page garde son état ;
/// [`add_navigator`](Self::add_navigator) donne une pile d'écrans à un onglet.
#[derive(Clone)]
pub struct AdaptiveTabs {
    state: Rc<TabsState>,
}

impl AdaptiveTabs {
    /// Onglets sans page, qui suivent la taille de la fenêtre.
    pub fn new(info: &ScreenInfo) -> Self {
        let grid = GridLayout::new();
        let pages = StackedWidget::new();
        pages.set_transition(StackTransition::Crossfade);
        pages.set_hexpand(true);
        pages.set_vexpand(true);

        let bar = HBoxLayout::with_spacing(0);
        bar.set_homogeneous(true);
        bar.set_accessible_role(AccessibleRole::TabList);
        let bottom = VBoxLayout::with_spacing(0);
        // Material 3 détache la barre par sa couleur, pas par un trait.
        if Context::current().capabilities().platform != Platform::Android {
            bottom.add_widget(&Separator::new());
        }
        bottom.add_widget(&bar);

        let rail = VBoxLayout::with_spacing(4);
        rail.set_padding(8);
        rail.set_accessible_role(AccessibleRole::TabList);
        let side = HBoxLayout::with_spacing(0);
        side.add_widget(&rail);
        side.add_widget(&Separator::new());

        grid.add_widget(&side, 0, 0);
        grid.add_widget(&pages, 0, 1);
        grid.add_widget_span(&bottom, 1, 0, 1, 2);

        let state = Rc::new(TabsState {
            grid,
            pages,
            bottom,
            bar,
            side,
            rail,
            buttons: RefCell::default(),
            navigators: RefCell::default(),
            at_bottom: Cell::new(None),
            current: Cell::new(None),
            changed: Signal::new(),
            native: Cell::new(None),
            entries: RefCell::default(),
            search: RefCell::default(),
        });
        state.adapt(&info.metrics());
        keep(state.grid.widget_id(), &state);
        let weak = Rc::downgrade(&state);
        Context::current().own(
            state.grid.widget_id(),
            info.changed().connect(move |m| {
                if let Some(s) = weak.upgrade() {
                    s.adapt(m);
                }
            }),
        );
        Self { state }
    }

    /// Prend la barre d'onglets du système là où elle existe (iOS : en verre et
    /// flottante depuis iOS 26, en haut d'un iPad depuis iOS 18) ; sans effet
    /// ailleurs. Renvoie vrai si elle est utilisée.
    ///
    /// À appeler avant d'ajouter les onglets. Le contenu passe alors **sous**
    /// les barres : la classe native `edge-to-edge` d'une `ScrollArea` l'arrête
    /// à leur bord, et [`SafeArea::sides`](crate::SafeArea::sides) garde les
    /// côtés. Retirer les onglets : `window.set_navigation(vec![], vec![])`.
    pub fn use_system_bar(&self, window: &MainWindow) -> bool {
        let c = Context::current();
        if c.capabilities().platform != Platform::IOS {
            return false;
        }
        let s = &self.state;
        s.native.set(Some(window.widget_id()));
        s.bottom.set_visible(false);
        s.side.set_visible(false);
        window.add_native_class("tabs");
        let weak = Rc::downgrade(s);
        c.add_handler(
            window.widget_id(),
            Rc::new(move |e| {
                if let (UiEvent::NavigationSelected(_, id), Some(s)) = (e, weak.upgrade()) {
                    s.native_selected(id);
                }
            }),
        );
        s.push();
        true
    }

    /// Bouton de recherche à côté des onglets, avec la barre du système
    /// seulement : ailleurs, la recherche est une action de l'écran.
    pub fn set_search(&self, title: &str, f: impl Fn() + 'static) {
        *self.state.search.borrow_mut() = Some((NavItem::new(SEARCH, title, StandardIcon::Search), Rc::new(f)));
        self.state.push();
    }

    /// Ajoute une destination ; la première est affichée. Renvoie son indice.
    pub fn add_tab(&self, title: &str, icon: StandardIcon, page: &impl Widget) -> usize {
        let index = self.state.pages.add_widget(page);
        let pair = [TabButton::new(title, icon), TabButton::new(title, icon)];
        for b in &pair {
            b.set_selected(false);
            // Le bouton appartient à l'arbre que `state` possède.
            let weak = Rc::downgrade(&self.state);
            b.root.on_click(move || {
                if let Some(s) = weak.upgrade() {
                    s.select(index);
                }
            });
        }
        pair[0].root.set_hexpand(true);
        self.state.bar.add_widget(&pair[0].root);
        self.state.rail.add_widget(&pair[1].root);
        self.state.buttons.borrow_mut().push(pair);
        self.state.navigators.borrow_mut().push(None);
        self.state.entries.borrow_mut().push(NavItem::new(&format!("tab{index}"), title, icon));
        self.state.push();
        if index == 0 {
            self.state.select(0);
        }
        index
    }

    /// Ajoute une destination qui a sa propre pile d'écrans.
    pub fn add_navigator(&self, title: &str, icon: StandardIcon, nav: &Navigator) -> usize {
        let index = self.add_tab(title, icon, nav);
        self.state.navigators.borrow_mut()[index] = Some(nav.clone());
        index
    }

    /// Relie le retour du système à l'onglet **affiché** : sa pile d'abord,
    /// puis le premier onglet, puis la sortie sous Android. À appeler une
    /// fois les onglets ajoutés, à la place de
    /// [`Navigator::handle_back`](crate::Navigator::handle_back), qui ne
    /// connaît qu'une pile.
    pub fn handle_back(&self, window: &MainWindow) {
        let weak = Rc::downgrade(&self.state);
        window.back_requested().connect(move |_| {
            let Some(s) = weak.upgrade() else { return };
            let c = Context::current();
            if s.navigator().is_some_and(|n| n.back()) || c.capabilities().platform != Platform::Android {
                return;
            }
            if s.current.get() == Some(0) {
                c.quit();
            } else {
                s.select(0);
            }
        });
        let weak = Rc::downgrade(&self.state);
        let w = window.clone();
        let refresh = Rc::new(move || {
            if let Some(s) = weak.upgrade() {
                w.set_back_enabled(s.can_go_back());
            }
        });
        refresh();
        for n in self.state.navigators.borrow().iter().flatten() {
            let r = refresh.clone();
            n.changed().connect(move |_| r());
        }
        self.state.changed.connect(move |_| refresh());
    }

    /// Affiche un onglet.
    pub fn set_current(&self, index: usize) {
        self.state.select(index);
    }

    /// Index de l'onglet affiché.
    pub fn current(&self) -> Option<usize> {
        self.state.current.get()
    }

    /// Un autre onglet s'affiche.
    pub fn changed(&self) -> &Signal<usize> {
        &self.state.changed
    }
}

impl Widget for AdaptiveTabs {
    fn widget_id(&self) -> WidgetId {
        self.state.grid.widget_id()
    }
}

/// Largeur de la liste quand le détail est affiché à côté.
const LIST_WIDTH: i32 = 320;

struct DetailState {
    row: HBoxLayout,
    list: VBoxLayout,
    separator: Separator,
    detail: VBoxLayout,
    both: Cell<bool>,
    showing_detail: Cell<bool>,
}

impl DetailState {
    fn apply(&self) {
        let (both, detail) = (self.both.get(), self.showing_detail.get());
        self.list.set_visible(both || !detail);
        self.detail.set_visible(both || detail);
        self.separator.set_visible(both);
        self.list.set_hexpand(!both);
        self.list.set_minimum_size(if both { LIST_WIDTH } else { 0 }, 0);
    }
}

/// Une liste et le détail de l'élément choisi : côte à côte en `Expanded`,
/// l'un après l'autre sinon. L'écran affiché est conservé en changeant de
/// classe : on ne perd pas le détail ouvert en tournant l'appareil.
#[derive(Clone)]
pub struct ListDetail {
    state: Rc<DetailState>,
}

impl ListDetail {
    /// Liste et détail, côte à côte si la fenêtre est assez large.
    pub fn new(info: &ScreenInfo, list: &impl Widget, detail: &impl Widget) -> Self {
        let pane = |w: WidgetId| {
            let p = VBoxLayout::with_spacing(0);
            Context::current().append(p.widget_id(), w);
            p.set_vexpand(true);
            p
        };
        list.set_vexpand(true);
        detail.set_vexpand(true);
        let state = Rc::new(DetailState {
            row: HBoxLayout::with_spacing(0),
            list: pane(list.widget_id()),
            separator: Separator::new(),
            detail: pane(detail.widget_id()),
            both: Cell::new(info.size_class() == SizeClass::Expanded),
            showing_detail: Cell::new(false),
        });
        state.detail.set_hexpand(true);
        state.row.add_widget(&state.list);
        state.row.add_widget(&state.separator);
        state.row.add_widget(&state.detail);
        state.apply();
        keep(state.row.widget_id(), &state);
        let weak = Rc::downgrade(&state);
        Context::current().own(
            state.row.widget_id(),
            info.size_class_changed().connect(move |class| {
                if let Some(s) = weak.upgrade() {
                    s.both.set(*class == SizeClass::Expanded);
                    s.apply();
                }
            }),
        );
        Self { state }
    }

    /// Un élément a été choisi dans la liste.
    pub fn show_detail(&self) {
        self.state.showing_detail.set(true);
        self.state.apply();
    }

    /// Revient à la liste. Renvoie faux si elle était déjà visible : le
    /// retour revient alors à l'écran (à brancher sur
    /// [`Screen::on_back`](crate::Screen::on_back)).
    pub fn back(&self) -> bool {
        let covered = !self.state.both.get() && self.state.showing_detail.get();
        self.state.showing_detail.set(false);
        self.state.apply();
        covered
    }

    /// La liste et le détail sont visibles ensemble.
    pub fn is_side_by_side(&self) -> bool {
        self.state.both.get()
    }
}

impl Widget for ListDetail {
    fn widget_id(&self) -> WidgetId {
        self.state.row.widget_id()
    }
}
