//! Fenêtres (`UIWindow` et sa barre de navigation), dialogues et bulles.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{sel, MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSInteger, NSObjectProtocol};
use objc2_ui_kit::*;

use nativeui_platform::*;

use super::classes::{Delegate, Navigation, Page, Target};
use super::rows::{Row, Rows};
use super::style::{self, icon, ns, symbol};
use super::{app, emit, label, menus, retain};
use crate::layout::{Size, FREE};

/// Largeur à partir de laquelle la navigation reste affichée.
const WIDE: f64 = 840.0;
const SIDE: f64 = 280.0;

#[derive(Default)]
struct Data {
    title: String,
    page_title: String,
    sidebar_title: String,
    items: Vec<NavItem>,
    /// Classe native `tabs` : la navigation est la barre d'onglets d'iOS, et le
    /// contenu passe sous les barres.
    tabs: bool,
    /// Entrée à part : le bouton de recherche de la barre d'onglets.
    search_tab: Option<NavItem>,
    selected: String,
    actions: Vec<ToolbarAction>,
    menus: Vec<Menu>,
    /// `Some(texte d'invite)` : recherche dans la barre.
    search: Option<String>,
    back: Option<bool>,
    shortcuts: Vec<(Shortcut, String)>,
    sidebar: bool,
}

/// Barre d'onglets du système : flottante et en verre depuis iOS 26, en haut
/// d'un iPad depuis iOS 18.
struct TabBar {
    controller: Retained<UITabBarController>,
    /// Identifiant de chaque onglet et le contrôleur qui le remplit. La page
    /// passe de l'un à l'autre : `StackedWidget` garde déjà l'état de chacun.
    hosts: Vec<(String, Retained<Navigation>)>,
    tabs: Vec<Retained<UITab>>,
    built: Vec<NavItem>,
}

pub struct Window {
    id: WidgetId,
    pub window: Retained<UIWindow>,
    /// Contrôleur qui porte la page : celui de l'onglet affiché, sinon `plain`.
    nav: RefCell<Retained<Navigation>>,
    plain: Retained<Navigation>,
    tab_bar: RefCell<Option<TabBar>>,
    page: Retained<Page>,
    /// Zone de l'application, sous la barre et à côté de la navigation.
    pub content: Retained<UIView>,
    side: Retained<UITableView>,
    side_rows: Retained<Rows>,
    scrim: Retained<UIView>,
    edge: Retained<UIScreenEdgePanGestureRecognizer>,
    /// UIKit ne retient pas les cibles de ses gestes.
    _targets: [Retained<Target>; 2],
    delegate: Retained<Delegate>,
    search: RefCell<Option<Retained<UISearchController>>>,
    data: RefCell<Data>,
    wide: Cell<bool>,
    drawer: Cell<bool>,
    /// Une fenêtre en recouvre une autre : elle a besoin d'un bouton Fermer.
    over: Cell<bool>,
    reported: Cell<Option<ScreenMetrics>>,
}

impl Window {
    pub fn new(mtm: MainThreadMarker, id: WidgetId) -> Self {
        let window = match app::scene() {
            Some(s) => UIWindow::initWithWindowScene(UIWindow::alloc(mtm), &s),
            None => UIWindow::new(mtm),
        };
        let page = Page::new(mtm, id);
        let nav = Navigation::new(mtm, &page);
        nav.setNavigationBarHidden(true);
        window.setRootViewController(Some(&nav));
        let root = page.view().expect("vue du contrôleur");
        root.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
        let content = UIView::new(mtm);
        root.addSubview(&content);

        let scrim = UIView::new(mtm);
        scrim.setBackgroundColor(Some(&UIColor::colorWithWhite_alpha(0.0, 0.35)));
        scrim.setHidden(true);
        scrim.setIsAccessibilityElement(true, mtm);
        scrim.setAccessibilityLabel(Some(&ns(&label("Fermer", "Close"))), mtm);
        root.addSubview(&scrim);
        let side_rows = Rows::new(mtm, id, move |i| Self::with(id, |w| w.navigate(i)), |_| {});
        let side = side_rows.table();
        side.setBackgroundColor(Some(&UIColor::secondarySystemBackgroundColor()));
        side.setHidden(true);
        root.addSubview(&side);

        let tapped = Target::new(mtm, move |_| Self::with(id, |w| w.open_drawer(false)));
        let swiped = Target::new(mtm, move |g| {
            if g.state() == UIGestureRecognizerState::Ended {
                emit(UiEvent::BackRequested(id));
            }
        });
        // SAFETY : les cibles sont retenues par `_targets`.
        let edge = unsafe {
            let tap = UITapGestureRecognizer::initWithTarget_action(UITapGestureRecognizer::alloc(mtm), Some(&tapped), Some(Target::action()));
            scrim.addGestureRecognizer(&tap);
            let edge = UIScreenEdgePanGestureRecognizer::initWithTarget_action(UIScreenEdgePanGestureRecognizer::alloc(mtm), Some(&swiped), Some(Target::action()));
            let rtl = root.effectiveUserInterfaceLayoutDirection() == UIUserInterfaceLayoutDirection::RightToLeft;
            edge.setEdges(if rtl { UIRectEdge::Right } else { UIRectEdge::Left });
            edge.setEnabled(false);
            root.addGestureRecognizer(&edge);
            edge
        };
        Self {
            id,
            window,
            nav: RefCell::new(nav.clone()),
            plain: nav,
            tab_bar: RefCell::default(),
            page,
            content,
            side,
            side_rows,
            scrim,
            edge,
            _targets: [tapped, swiped],
            delegate: Delegate::new(mtm, id),
            search: RefCell::default(),
            data: RefCell::new(Data { sidebar: true, ..Data::default() }),
            wide: Cell::new(false),
            drawer: Cell::new(false),
            over: Cell::new(false),
            reported: Cell::new(None),
        }
    }

    /// Fenêtre `id`, depuis un délégué.
    fn with(id: WidgetId, f: impl FnOnce(&Window)) {
        let w = super::with(|b| b.window_parts(id)).flatten();
        if let Some(w) = w {
            f(&w);
        }
    }

    pub fn present(&self, over: bool) {
        if self.window.windowScene().is_none() {
            self.window.setWindowScene(app::scene().as_deref());
        }
        self.over.set(over);
        self.refresh();
        self.window.makeKeyAndVisible();
    }

    pub fn hide(&self) {
        self.window.setHidden(true);
    }

    // ── Onglets ─────────────────────────────────────────────────────────

    /// Vue de la page, bord à bord.
    pub fn root(&self) -> Retained<UIView> {
        self.page.view().expect("vue du contrôleur")
    }

    /// Barre du haut, onglets et bords de l'écran : ce que le contenu évite.
    pub fn insets(&self) -> UIEdgeInsets {
        self.root().safeAreaInsets()
    }

    pub fn has_tabs(&self) -> bool {
        self.data.borrow().tabs
    }

    /// Le défilement que suivent les barres (fondu du contenu sous le verre).
    pub fn follow(&self, s: Option<&UIScrollView>) {
        self.page.setContentScrollView_forEdge(s, NSDirectionalRectEdge::Top);
        self.page.setContentScrollView_forEdge(s, NSDirectionalRectEdge::Bottom);
    }

    /// Construit, remplace ou retire la barre d'onglets. Hors de tout emprunt :
    /// changer de contrôleur relance la mise en page et l'apparence.
    fn rebuild_tabs(&self) {
        let mtm = self.window.mtm();
        let (items, search, selected) = {
            let d = self.data.borrow();
            (if d.tabs { d.items.clone() } else { Vec::new() }, d.search_tab.clone(), d.selected.clone())
        };
        if items.is_empty() {
            let old = self.tab_bar.borrow_mut().take();
            if old.is_some() {
                self.host(&self.plain);
                self.window.setRootViewController(Some(&self.plain));
            }
            return;
        }
        let wanted: Vec<NavItem> = items.iter().chain(&search).cloned().collect();
        let same = self.tab_bar.borrow().as_ref().is_some_and(|t| t.built == wanted);
        if !same {
            let blank = || Navigation::new(mtm, &UIViewController::new(mtm));
            let hosts: Vec<_> = items.iter().map(|i| (i.id.clone(), blank())).collect();
            let controller = UITabBarController::new(mtm);
            let mut tabs = Vec::new();
            if objc2::available!(ios = 18.0) {
                for (item, (id, host)) in items.iter().zip(&hosts) {
                    let host = host.clone();
                    let give = RcBlock::new(move |_: NonNull<UITab>| given(&host));
                    let image = item.icon.and_then(|i| icon(i, 20.0));
                    // SAFETY : le bloc rend un contrôleur vivant, autoréférencé.
                    let t = unsafe { UITab::initWithTitle_image_identifier_viewControllerProvider(UITab::alloc(mtm), &ns(&item.title), image.as_deref(), &ns(id), Some(&give)) };
                    t.setBadgeValue(item.badge.as_deref().map(ns).as_deref());
                    tabs.push(t);
                }
                if search.is_some() {
                    let host = blank();
                    let give = RcBlock::new(move |_: NonNull<UITab>| given(&host));
                    // Titre et loupe du système : seule la loupe s'affiche, à
                    // part des destinations.
                    // SAFETY : idem.
                    let t = unsafe { UISearchTab::initWithViewControllerProvider(UISearchTab::alloc(mtm), Some(&give)) };
                    t.setPreferredPlacement(UITabPlacement::Pinned);
                    tabs.push(Retained::into_super(t));
                }
                controller.setTabs(&NSArray::from_retained_slice(&tabs));
            } else {
                let mut list: Vec<Retained<UIViewController>> = Vec::new();
                for (i, item) in wanted.iter().enumerate() {
                    let host = hosts.get(i).map_or_else(blank, |h| h.1.clone());
                    let image = item.icon.and_then(|i| icon(i, 20.0));
                    let bar = UITabBarItem::initWithTitle_image_tag(UITabBarItem::alloc(mtm), Some(&ns(&item.title)), image.as_deref(), i as NSInteger);
                    bar.setBadgeValue(item.badge.as_deref().map(ns).as_deref());
                    // SAFETY : l'objet a le type attendu.
                    unsafe { host.setTabBarItem(Some(&bar)) };
                    list.push(Retained::into_super(Retained::into_super(host)));
                }
                controller.setViewControllers(Some(&NSArray::from_retained_slice(&list)));
            }
            controller.setDelegate(Some(ProtocolObject::from_ref(&*self.delegate)));
            let old = self.tab_bar.replace(Some(TabBar { controller: controller.clone(), hosts, tabs, built: wanted }));
            self.window.setRootViewController(Some(&controller));
            // Un iPad ne surligne le bon onglet qu'une fois sa barre construite.
            self.window.layoutIfNeeded();
            drop(old);
        }
        self.select_tab(&selected);
        super::with(|b| b.invalidate());
    }

    /// Montre l'onglet `id` et y met la page.
    fn select_tab(&self, id: &str) {
        let (controller, host, tab, at) = {
            let bar = self.tab_bar.borrow();
            let Some(t) = bar.as_ref() else { return };
            let at = t.hosts.iter().position(|h| h.0 == id).unwrap_or(0);
            (t.controller.clone(), t.hosts[at].1.clone(), t.tabs.get(at).cloned(), at)
        };
        self.host(&host);
        match tab {
            Some(t) => controller.setSelectedTab(Some(&t)),
            None => controller.setSelectedIndex(at),
        }
    }

    /// Met la page dans `nav`.
    fn host(&self, nav: &Navigation) {
        let old = self.nav.borrow().clone();
        if std::ptr::eq(&*old, nav) {
            return;
        }
        let blank = UIViewController::new(self.window.mtm());
        old.setViewControllers(&NSArray::from_slice(&[&*blank]));
        nav.setNavigationBarHidden(old.isNavigationBarHidden());
        let page: &UIViewController = &self.page;
        nav.setViewControllers(&NSArray::from_slice(&[page]));
        *self.nav.borrow_mut() = retain(nav);
    }

    /// Onglet touché : la page le suit. Faux pour la recherche, qui n'est pas
    /// une destination mais un bouton.
    pub fn tab_tapped(&self, id: &str) -> bool {
        let found = self.tab_bar.borrow().as_ref().and_then(|t| t.hosts.iter().find(|h| h.0 == id).map(|h| h.1.clone()));
        if let Some(h) = &found {
            self.data.borrow_mut().selected = id.into();
            self.host(h);
        }
        emit(UiEvent::NavigationSelected(self.id, id.into()));
        found.is_some()
    }

    pub fn search_tapped(&self) {
        let id = self.data.borrow().search_tab.as_ref().map(|s| s.id.clone());
        if let Some(id) = id {
            emit(UiEvent::NavigationSelected(self.id, id));
        }
    }

    /// Comme [`tab_tapped`](Self::tab_tapped), par le rang (avant iOS 18).
    pub fn tab_at(&self, i: usize) -> bool {
        let id = self.tab_bar.borrow().as_ref().and_then(|t| t.built.get(i).map(|n| n.id.clone()));
        id.is_some_and(|id| self.tab_tapped(&id))
    }

    /// La navigation a changé : au tour de boucle suivant, voir `rebuild_tabs`.
    fn tabs_changed(&self) {
        let id = self.id;
        super::with(|b| b.later(move || Self::with(id, |w| w.rebuild_tabs())));
    }

    // ── Mise en page ────────────────────────────────────────────────────

    /// Place la navigation et la zone de l'application ; rend la taille de
    /// celle-ci et signale les changements d'écran.
    pub fn arrange(&self, id: WidgetId, keyboard: CGRect) -> Size {
        let root = self.page.view().expect("vue du contrôleur");
        let size = root.bounds().size;
        let safe = root.safeAreaInsets();
        let under = self.has_tabs();
        let bar = !under && !self.nav.borrow().isNavigationBarHidden();
        self.wide.set(size.width >= WIDE);
        let top = if bar { safe.top } else { 0.0 };
        let permanent = self.permanent();
        let rtl = root.effectiveUserInterfaceLayoutDirection() == UIUserInterfaceLayoutDirection::RightToLeft;
        let shown = permanent || self.drawer.get();
        self.side.setHidden(!shown);
        self.scrim.setHidden(permanent || !self.drawer.get());
        self.scrim.setFrame(CGRect::new(CGPoint::ZERO, size));
        let width = SIDE + if rtl { safe.right } else { safe.left };
        let side_x = if rtl { size.width - width } else { 0.0 };
        self.side.setFrame(CGRect::new(CGPoint::new(side_x, 0.0), CGSize::new(width, size.height)));
        let taken = if permanent { width } else { 0.0 };
        let frame = CGRect::new(CGPoint::new(if rtl { 0.0 } else { taken }, top), CGSize::new(size.width - taken, (size.height - top).max(0.0)));
        self.content.setFrame(frame);

        // Le clavier peut flotter ou n'occuper qu'une partie de l'écran (iPad).
        let covered = if keyboard.size.height > 0.0 {
            let k = root.convertRect_fromView(self.window.convertRect_fromWindow(keyboard, None), Some(&self.window));
            let bottom = k.origin.y + k.size.height;
            if bottom >= size.height - 1.0 { (size.height - k.origin.y).max(0.0) } else { 0.0 }
        } else {
            0.0
        };
        let metrics = ScreenMetrics {
            width: frame.size.width as f32,
            height: frame.size.height as f32,
            orientation: orientation(self.window.windowScene().as_deref()),
            safe_area: Insets::new(
                if bar { 0.0 } else { safe.top as f32 },
                if permanent && rtl { 0.0 } else { safe.right as f32 },
                safe.bottom as f32,
                if permanent && !rtl { 0.0 } else { safe.left as f32 },
            ),
            keyboard: covered as f32,
        };
        let old = self.reported.replace(Some(metrics));
        if old.is_none_or(|o| (o.width, o.height) != (metrics.width, metrics.height)) {
            emit(UiEvent::Resized { window: id, width: metrics.width.round() as i32, height: metrics.height.round() as i32 });
        }
        if old != Some(metrics) {
            emit(UiEvent::ScreenChanged { window: id, metrics });
        }
        Size::new(frame.size.width, frame.size.height)
    }

    // ── Propriétés ──────────────────────────────────────────────────────

    pub fn set(&self, prop: &Prop) -> bool {
        let mut d = self.data.borrow_mut();
        match prop {
            Prop::Title(t) => d.title = t.clone(),
            Prop::PageTitle(t) => d.page_title = t.clone(),
            Prop::Subtitle(t) => {
                // `subtitle` existe depuis iOS 26.
                let item = self.page.navigationItem();
                if !item.respondsToSelector(sel!(setSubtitle:)) {
                    return t.is_empty();
                }
                item.setSubtitle(Some(&ns(t)));
                return true;
            }
            Prop::SidebarTitle(t) => d.sidebar_title = t.clone(),
            Prop::Navigation { items, footer } if d.tabs => {
                d.items = items.clone();
                d.search_tab = footer.first().cloned();
                drop(d);
                self.tabs_changed();
                self.refresh();
                return true;
            }
            Prop::SelectedNavigation(s) if d.tabs => {
                if d.selected != *s {
                    d.selected = s.clone();
                    drop(d);
                    self.tabs_changed();
                }
                return true;
            }
            Prop::StyleClass(c) => {
                if c != "tabs" {
                    return true;
                }
                // Déjà là : ne pas effacer le fond choisi par l'application.
                if !d.tabs {
                    d.tabs = true;
                    style::set_grouped();
                    self.root().setBackgroundColor(Some(&UIColor::systemGroupedBackgroundColor()));
                }
            }
            Prop::Navigation { items, footer } => d.items = items.iter().chain(footer).cloned().collect(),
            Prop::SelectedNavigation(s) => d.selected = s.clone(),
            Prop::SidebarVisible(on) => {
                d.sidebar = *on;
                drop(d);
                if !self.wide.get() {
                    self.drawer.set(*on && self.reported.get().is_some());
                }
                return true;
            }
            Prop::ToolbarActions(a) => d.actions = a.clone(),
            Prop::MenuBar(m) => d.menus = m.clone(),
            Prop::WindowShortcuts(list) => {
                d.shortcuts = list.iter().map(|(id, s)| (*s, id.clone())).collect();
            }
            Prop::Search(s) => d.search = s.clone(),
            Prop::BackEnabled(on) => d.back = Some(*on),
            Prop::Background(c) => {
                let root = self.page.view().expect("vue du contrôleur");
                root.setBackgroundColor(Some(&c.map_or_else(UIColor::systemBackgroundColor, style::color)));
                return true;
            }
            Prop::Toast { text, tone } => {
                self.toast(text, *tone);
                return true;
            }
            // L'écran décide de la taille d'une fenêtre mobile.
            Prop::DefaultSize { .. } | Prop::Compact(_) => return true,
            _ => return false,
        }
        drop(d);
        self.refresh();
        true
    }

    /// Reconstruit la barre et la navigation.
    fn refresh(&self) {
        let mtm = self.window.mtm();
        let d = self.data.borrow();
        let item = self.page.navigationItem();
        let heading = if d.page_title.is_empty() { &d.title } else { &d.page_title };
        item.setTitle(Some(&ns(heading)));
        let id = self.id;

        let mut left = Vec::new();
        if d.back == Some(true) {
            left.push(bar_item(mtm, &label("Retour", "Back"), symbol("chevron.backward"), move || emit(UiEvent::BackRequested(id))));
        } else if self.over.get() {
            left.push(bar_item(mtm, &label("Fermer", "Close"), symbol("xmark"), move || emit(UiEvent::CloseRequested(id))));
        } else if !d.items.is_empty() && !d.tabs {
            left.push(bar_item(mtm, "Menu", symbol("sidebar.leading"), move || Self::with(id, |w| w.toggle_sidebar())));
        }
        self.edge.setEnabled(d.back == Some(true));

        // Les actions principales en icônes ; le reste dans un menu. Un écran
        // d'onglet n'a rien à gauche : sa première action y va.
        let apart = d.tabs && left.is_empty() && d.actions.len() > 1;
        let mut right = Vec::new();
        let mut more = Menu::new("");
        for a in &d.actions {
            let name = a.id.clone();
            if a.role == ActionRole::Primary && right.len() < 3 {
                let b = bar_item(mtm, &a.title, a.icon.and_then(|i| icon(i, 18.0)), move || emit(UiEvent::ActionTriggered(id, name.clone())));
                b.setEnabled(a.enabled);
                if apart && left.is_empty() {
                    left.push(b);
                } else {
                    right.push(b);
                }
            } else {
                let mut i = MenuItem::new(&a.id, &a.title);
                i.icon = a.icon;
                i.enabled = a.enabled;
                more = more.item(i);
            }
        }
        for m in &d.menus {
            more = more.submenu(m.clone());
        }
        if !more.entries.is_empty() {
            let b = UIBarButtonItem::initWithImage_menu(UIBarButtonItem::alloc(mtm), symbol("ellipsis").as_deref(), Some(&menus::native(mtm, id, &more)));
            b.setAccessibilityLabel(Some(&ns(&label("Plus d'options", "More options"))), mtm);
            // `rightBarButtonItems` part du bord : le menu en premier.
            right.insert(0, b);
        }
        item.setLeftBarButtonItems(Some(&NSArray::from_retained_slice(&left)));
        item.setRightBarButtonItems(Some(&NSArray::from_retained_slice(&right)));

        let mut search = self.search.borrow_mut();
        match (&d.search, search.is_some()) {
            (Some(hint), _) => {
                let c = search.get_or_insert_with(|| {
                    let c = UISearchController::initWithSearchResultsController(UISearchController::alloc(mtm), None);
                    c.setSearchResultsUpdater(Some(ProtocolObject::from_ref(&*self.delegate)));
                    c.setObscuresBackgroundDuringPresentation(false);
                    item.setSearchController(Some(&c));
                    item.setHidesSearchBarWhenScrolling(false);
                    c
                });
                c.searchBar().setPlaceholder(Some(&ns(hint)));
            }
            (None, true) => {
                item.setSearchController(None);
                *search = None;
            }
            (None, false) => {}
        }

        let bar = !heading.is_empty() || !left.is_empty() || !right.is_empty() || d.search.is_some();
        self.nav.borrow().setNavigationBarHidden(!bar);

        let rows = std::iter::once(Row { title: d.sidebar_title.clone(), ..Row::default() })
            .filter(|r| !r.title.is_empty())
            .chain(d.items.iter().map(|n| Row {
                title: n.title.clone(),
                subtitle: n.subtitle.clone(),
                icon: n.icon,
                icon_color: n.tint,
                badge: n.badge.clone().map(|b| (b, Tone::Dim)),
                ..Row::default()
            }));
        self.side_rows.set_rows(&self.side, rows.collect());
        let at = d.items.iter().position(|n| n.id == d.selected).map(|i| i + usize::from(!d.sidebar_title.is_empty()));
        self.side_rows.select(&self.side, at);

        let mut shortcuts = d.shortcuts.clone();
        shortcuts.extend(d.menus.iter().flat_map(|m| m.items()).filter(|i| i.enabled).filter_map(|i| Some((i.shortcut?, i.id.clone()))));
        self.page.set_shortcuts(shortcuts);
    }

    fn permanent(&self) -> bool {
        let d = self.data.borrow();
        !d.items.is_empty() && !d.tabs && self.wide.get() && d.sidebar
    }

    fn navigate(&self, row: usize) {
        let target = {
            let d = self.data.borrow();
            let i = row.checked_sub(usize::from(!d.sidebar_title.is_empty()));
            i.and_then(|i| d.items.get(i)).map(|n| n.id.clone())
        };
        let Some(target) = target else { return };
        self.data.borrow_mut().selected = target.clone();
        self.open_drawer(false);
        emit(UiEvent::NavigationSelected(self.id, target));
    }

    fn toggle_sidebar(&self) {
        if self.wide.get() {
            let on = !self.data.borrow().sidebar;
            self.data.borrow_mut().sidebar = on;
            super::with(|b| b.invalidate());
            emit(UiEvent::SidebarToggled(self.id, on));
        } else {
            self.open_drawer(!self.drawer.get());
        }
    }

    fn open_drawer(&self, on: bool) {
        if self.drawer.replace(on) != on {
            super::with(|b| b.invalidate());
            emit(UiEvent::SidebarToggled(self.id, on));
        }
    }

    /// Message bref en bas de l'écran, lu aussi par VoiceOver.
    fn toast(&self, text: &str, tone: Tone) {
        let mtm = self.window.mtm();
        let root = self.page.view().expect("vue du contrôleur");
        let l = UILabel::new(mtm);
        l.setText(Some(&ns(text)));
        style::ink(&l, &style::font(TextStyle::Body), &*if tone == Tone::Neutral { UIColor::labelColor() } else { style::tone(tone) });
        l.setTextAlignment(NSTextAlignment::Center);
        l.setNumberOfLines(0);
        l.setBackgroundColor(Some(&UIColor::tertiarySystemBackgroundColor()));
        l.setClipsToBounds(true);
        let (size, safe) = (root.bounds().size, root.safeAreaInsets());
        let fit = l.sizeThatFits(CGSize::new((size.width - 80.0).min(480.0), f64::MAX));
        let (w, h) = (fit.width + 40.0, fit.height + 24.0);
        l.layer().setCornerRadius(h.min(48.0) / 2.0);
        l.setFrame(CGRect::new(CGPoint::new((size.width - w) / 2.0, size.height - safe.bottom - h - 24.0), CGSize::new(w, h)));
        root.addSubview(&l);
        // SAFETY : une chaîne est l'argument attendu par cette annonce.
        unsafe { UIAccessibilityPostNotification(UIAccessibilityAnnouncementNotification, Some(&ns(text))) };
        let (shown, gone) = (l.clone(), l);
        UIView::animateWithDuration_delay_options_animations_completion(
            0.3,
            3.0,
            UIViewAnimationOptions::empty(),
            &RcBlock::new(move || shown.setAlpha(0.0)),
            Some(&RcBlock::new(move |_| gone.removeFromSuperview())),
            mtm,
        );
    }
}

/// Contrôleur rendu à UIKit par un `UITab`.
fn given(host: &Retained<Navigation>) -> NonNull<UIViewController> {
    let c: Retained<UIViewController> = Retained::into_super(Retained::into_super(host.clone()));
    NonNull::new(Retained::autorelease_ptr(c)).expect("contrôleur")
}

fn bar_item(mtm: MainThreadMarker, title: &str, image: Option<Retained<UIImage>>, f: impl Fn() + 'static) -> Retained<UIBarButtonItem> {
    let action = menus::plain(mtm, if image.is_some() { "" } else { title }, image.as_deref(), f);
    let b = UIBarButtonItem::initWithPrimaryAction(UIBarButtonItem::alloc(mtm), Some(&action));
    b.setAccessibilityLabel(Some(&ns(title)), mtm);
    b
}

fn orientation(scene: Option<&UIWindowScene>) -> ScreenOrientation {
    #[allow(deprecated)]
    match scene.map(|s| s.interfaceOrientation()) {
        // iOS nomme l'interface d'après le côté du bouton ; NativeUI, d'après
        // le sens où l'appareil a tourné.
        Some(UIInterfaceOrientation::LandscapeRight) => ScreenOrientation::LandscapeLeft,
        Some(UIInterfaceOrientation::LandscapeLeft) => ScreenOrientation::LandscapeRight,
        Some(UIInterfaceOrientation::PortraitUpsideDown) => ScreenOrientation::PortraitUpsideDown,
        _ => ScreenOrientation::Portrait,
    }
}

// ── Dialogues et bulles ─────────────────────────────────────────────────

pub struct Popup {
    id: WidgetId,
    dialog: bool,
    page: Retained<Page>,
    /// Le dialogue dans sa barre de titre, ou la bulle seule.
    controller: Retained<UIViewController>,
    pub content: Retained<UIView>,
    delegate: Retained<Delegate>,
    pub owner: Cell<Option<WidgetId>>,
    size: Cell<Option<(f64, f64)>>,
}

impl Popup {
    pub fn new(mtm: MainThreadMarker, id: WidgetId, dialog: bool) -> Self {
        let page = Page::new(mtm, id);
        let root = page.view().expect("vue du contrôleur");
        root.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
        let content = UIView::new(mtm);
        root.addSubview(&content);
        let controller: Retained<UIViewController> = if dialog { Retained::into_super(Retained::into_super(Navigation::new(mtm, &page))) } else { Retained::into_super(page.clone()) };
        controller.setModalPresentationStyle(if dialog { UIModalPresentationStyle::PageSheet } else { UIModalPresentationStyle::Popover });
        // La couche métier décide de la fermeture d'un dialogue.
        controller.setModalInPresentation(dialog);
        Self { id, dialog, page, controller, content, delegate: Delegate::new(mtm, id), owner: Cell::new(None), size: Cell::new(None) }
    }

    pub fn set(&self, prop: &Prop) -> bool {
        let mtm = self.content.mtm();
        match prop {
            Prop::Title(t) => self.page.navigationItem().setTitle(Some(&ns(t))),
            Prop::Owner(o) => self.owner.set(Some(*o)),
            Prop::DefaultSize { width, height } => self.size.set(Some((*width as f64, *height as f64))),
            Prop::ContentButtons(list) => {
                // Convention d'iOS : Annuler à gauche, l'action à droite.
                let (mut left, mut right) = (Vec::new(), Vec::new());
                for b in list {
                    let (id, name) = (self.id, b.id.clone());
                    let item = bar_item(mtm, &b.label, None, move || emit(UiEvent::DialogResponse(id, name.clone())));
                    item.setEnabled(b.enabled);
                    match b.role {
                        ButtonRole::Cancel => left.push(item),
                        ButtonRole::Destructive => {
                            item.setTintColor(Some(&UIColor::systemRedColor()));
                            right.push(item);
                        }
                        ButtonRole::Default => {
                            item.setStyle(UIBarButtonItemStyle::Prominent);
                            right.insert(0, item);
                        }
                        ButtonRole::Normal => right.push(item),
                    }
                }
                let item = self.page.navigationItem();
                item.setLeftBarButtonItems(Some(&NSArray::from_retained_slice(&left)));
                item.setRightBarButtonItems(Some(&NSArray::from_retained_slice(&right)));
            }
            _ => return false,
        }
        true
    }

    pub fn present(&self, from: &UIViewController, anchor: Option<&UIView>) {
        if self.controller.presentingViewController().is_some() {
            return;
        }
        if self.dialog {
            if let Some(s) = self.controller.sheetPresentationController() {
                let mtm = self.content.mtm();
                let detents = [UISheetPresentationControllerDetent::mediumDetent(mtm), UISheetPresentationControllerDetent::largeDetent(mtm)];
                s.setDetents(&NSArray::from_retained_slice(&detents));
            }
        } else if let Some(p) = self.controller.popoverPresentationController() {
            let Some(a) = anchor else { return };
            p.setSourceView(Some(a));
            p.setSourceRect(a.bounds());
        }
        // UIKit recrée le contrôleur de présentation à chaque ouverture.
        if let Some(p) = self.controller.presentationController() {
            // SAFETY : référence faible ; `self` retient le délégué.
            unsafe { p.setDelegate(Some(ProtocolObject::from_ref(&*self.delegate))) };
        }
        from.presentViewController_animated_completion(&self.controller, true, None);
    }

    pub fn hide(&self) {
        if let Some(p) = self.controller.presentingViewController() {
            p.dismissViewControllerAnimated_completion(true, None);
        }
    }

    /// Une bulle prend la taille de son contenu.
    pub fn fit(&self, natural: impl Fn(Size) -> Size) {
        let size = match self.size.get() {
            Some((w, h)) if w > 0.0 && h > 0.0 => CGSize::new(w, h),
            _ if self.dialog => return,
            wanted => {
                let w = wanted.map_or(320.0, |s| s.0).max(1.0);
                let s = natural(Size::new(w, FREE));
                CGSize::new(s.w, s.h)
            }
        };
        if self.controller.preferredContentSize() != size {
            self.controller.setPreferredContentSize(size);
        }
    }

    pub fn arrange(&self) -> Size {
        let root = self.page.view().expect("vue du contrôleur");
        let (b, safe) = (root.bounds().size, root.safeAreaInsets());
        let size = CGSize::new((b.width - safe.left - safe.right).max(0.0), (b.height - safe.top - safe.bottom).max(0.0));
        self.content.setFrame(CGRect::new(CGPoint::new(safe.left, safe.top), size));
        Size::new(size.width, size.height)
    }
}
