//! Fenêtre GNOME conforme aux HIG :
//!
//! * sans navigation : `AdwWindow` › `AdwToolbarView` › `AdwHeaderBar` ;
//! * avec navigation : `AdwOverlaySplitView` — barre latérale
//!   `.navigation-sidebar` avec sa propre header bar (titre de l'app), contenu
//!   avec header bar (bouton `sidebar-show`, titre de page, actions,
//!   recherche) ; sous 600 sp la barre passe en superposition ;
//! * recherche : bouton loupe + `GtkSearchBar` (capture du clavier).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use std::collections::HashMap;

use nativeui_platform::{ActionRole, Color, LifecycleEvent, Menu, MenuEntry, NavItem, Shortcut, Tone, ToolbarAction, UiEvent, WidgetId};

type Emit = Rc<dyn Fn(UiEvent)>;

/// Libellé des boutons de la fenêtre, dans la langue du système.
fn label(french: &'static str, english: &'static str) -> &'static str {
    if glib::language_names().first().is_some_and(|l| l.starts_with("fr")) { french } else { english }
}

struct Split {
    toggle: gtk::ToggleButton,
    empty: Cell<bool>,
    wanted: Cell<bool>,
    view: adw::OverlaySplitView,
    sidebar_title: adw::WindowTitle,
    list: gtk::ListBox,
    footer: gtk::ListBox,
    ids: RefCell<Vec<String>>,
    footer_ids: RefCell<Vec<String>>,
    menus: Rc<RefCell<HashMap<String, Menu>>>,
}

struct Search {
    toggle: gtk::ToggleButton,
    entry: gtk::SearchEntry,
}

pub(crate) struct GtkWindow {
    id: WidgetId,
    emit: Emit,
    pub window: adw::Window,
    header: adw::HeaderBar,
    title: adw::WindowTitle,
    toolbar: adw::ToolbarView,
    app_title: RefCell<String>,
    subtitle: RefCell<String>,
    page_title: RefCell<String>,
    explicit_sidebar_title: RefCell<Option<String>>,
    split: RefCell<Option<Split>>,
    actions: RefCell<Vec<gtk::Widget>>,
    search: RefCell<Option<Search>>,
    selected: RefCell<Option<String>>,
    selected_shared: Rc<RefCell<Option<String>>>,
    suppress: Rc<Cell<bool>>,
    /// Menu principal (☰) et raccourcis de ses entrées.
    menu: RefCell<Option<(gtk::MenuButton, gtk::ShortcutController)>>,
    toasts: adw::ToastOverlay,
    back: gtk::Button,
    shortcuts: RefCell<Option<gtk::ShortcutController>>,
    tint: gtk::CssProvider,
}

/// Widget NativeUI le plus proche qui contient `w`, d'après la classe
/// `nui-w<id>` que chacun porte.
fn owner_of(w: gtk::Widget) -> Option<WidgetId> {
    let mut cur = Some(w);
    while let Some(w) = cur {
        if let Some(id) = w.css_classes().iter().find_map(|c| c.strip_prefix("nui-w")?.parse().ok()) {
            return Some(WidgetId(id));
        }
        cur = w.parent();
    }
    None
}

impl GtkWindow {
    pub fn new(id: WidgetId, emit: Emit) -> Rc<Self> {
        let title = adw::WindowTitle::new("", "");
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&title));
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&toolbar));
        let window = adw::Window::new();
        window.set_content(Some(&toasts));
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.set_tooltip_text(Some(label("Retour", "Back")));
        back.set_visible(false);
        let e = emit.clone();
        back.connect_clicked(move |_| e(UiEvent::BackRequested(id)));
        header.pack_start(&back);
        let tint = gtk::CssProvider::new();
        #[allow(deprecated)]
        window.style_context().add_provider(&tint, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 4);
        window.set_default_size(960, 640);
        let e = emit.clone();
        window.connect_close_request(move |_| {
            e(UiEvent::CloseRequested(id));
            glib::Propagation::Stop
        });
        let e = emit.clone();
        window.connect_is_active_notify(move |w| e(UiEvent::Lifecycle(LifecycleEvent::WindowActivated(id, w.is_active()))));
        // Au tour suivant : GTK passe par « aucun » entre deux widgets.
        let e = emit.clone();
        let (last, asked) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(false)));
        window.connect_focus_widget_notify(move |w| {
            if asked.replace(true) {
                return;
            }
            let (e, last, asked, w) = (e.clone(), last.clone(), asked.clone(), w.downgrade());
            glib::idle_add_local_once(move || {
                asked.set(false);
                let widget = w.upgrade().and_then(|w| gtk::prelude::GtkWindowExt::focus(&w)).and_then(owner_of).filter(|o| *o != id);
                if last.replace(widget) != widget {
                    e(UiEvent::KeyboardFocus { window: id, widget });
                }
            });
        });
        // Taille de la fenêtre pour les points de rupture de la couche métier :
        // la surface signale chaque redimensionnement, la largeur allouée
        // (sans l'ombre des décorations) est lue une fois la mise en page faite.
        let e = emit.clone();
        window.connect_realize(move |w| {
            let Some(surface) = w.surface() else { return };
            let last = Rc::new(Cell::new((0, 0)));
            let (w, e) = (w.downgrade(), e.clone());
            surface.connect_layout(move |_, _, _| {
                let (w, e, last) = (w.clone(), e.clone(), last.clone());
                glib::idle_add_local_once(move || {
                    let Some(w) = w.upgrade() else { return };
                    let size = (w.width(), w.height());
                    if size.0 > 0 && size != last.get() {
                        last.set(size);
                        e(UiEvent::Resized { window: id, width: size.0, height: size.1 });
                    }
                });
            });
        });
        Rc::new(Self {
            id,
            emit,
            window,
            header,
            title,
            toolbar,
            app_title: RefCell::new(String::new()),
            subtitle: RefCell::new(String::new()),
            page_title: RefCell::new(String::new()),
            explicit_sidebar_title: RefCell::new(None),
            split: RefCell::new(None),
            actions: RefCell::new(Vec::new()),
            search: RefCell::new(None),
            selected: RefCell::new(None),
            selected_shared: Rc::new(RefCell::new(None)),
            suppress: Rc::new(Cell::new(false)),
            menu: RefCell::new(None),
            toasts,
            back,
            shortcuts: RefCell::new(None),
            tint,
        })
    }

    // ── Ajouts : retour, raccourcis, messages, teinte ──

    pub fn set_back_enabled(&self, v: bool) {
        self.back.set_visible(v);
    }

    /// Raccourcis de la fenêtre hors menus : `ActionTriggered(fenêtre, id)`.
    pub fn set_shortcuts(&self, list: &[(String, Shortcut)]) {
        if let Some(old) = self.shortcuts.borrow_mut().take() {
            self.window.remove_controller(&old);
        }
        let ctl = gtk::ShortcutController::new();
        ctl.set_scope(gtk::ShortcutScope::Global);
        for (sid, sc) in list {
            let Some(trigger) = gtk::ShortcutTrigger::parse_string(&sc.to_gtk()) else { continue };
            let (id, e, sid) = (self.id, self.emit.clone(), sid.clone());
            let action = gtk::CallbackAction::new(move |_, _| {
                e(UiEvent::ActionTriggered(id, sid.clone()));
                glib::Propagation::Stop
            });
            ctl.add_shortcut(gtk::Shortcut::new(Some(trigger), Some(action)));
        }
        self.window.add_controller(ctl.clone());
        *self.shortcuts.borrow_mut() = Some(ctl);
    }

    pub fn toast(&self, text: &str, _tone: Tone) {
        let t = adw::Toast::new(text);
        t.set_timeout(4);
        self.toasts.add_toast(t);
    }

    /// Fond de la fenêtre teinté (la page prend la couleur d'une salle).
    pub fn set_tint(&self, c: Option<Color>) {
        let css = match c {
            Some(c) => format!(
                "window.nui-tinted, window.nui-tinted headerbar, window.nui-tinted .sidebar-pane {{ background-image: linear-gradient({0}, {0}); }}",
                c.to_css()
            ),
            None => String::new(),
        };
        if c.is_some() {
            self.window.add_css_class("nui-tinted");
        } else {
            self.window.remove_css_class("nui-tinted");
        }
        self.tint.load_from_string(&css);
    }

    fn selected_cell(&self) -> Rc<RefCell<Option<String>>> {
        self.selected_shared.clone()
    }

    pub fn widget(&self) -> gtk::Widget {
        self.window.clone().upcast()
    }

    pub fn content_host(&self) -> gtk::Widget {
        self.toolbar.clone().upcast()
    }

    pub fn set_content(&self, w: Option<&gtk::Widget>) {
        self.toolbar.set_content(w);
    }

    // ── Titres ──

    pub fn set_title(&self, t: &str) {
        *self.app_title.borrow_mut() = t.to_string();
        self.window.set_title(Some(t));
        self.refresh_titles();
    }

    pub fn set_subtitle(&self, t: &str) {
        *self.subtitle.borrow_mut() = t.to_string();
        self.refresh_titles();
    }

    pub fn set_page_title(&self, t: &str) {
        *self.page_title.borrow_mut() = t.to_string();
        self.refresh_titles();
    }

    pub fn set_sidebar_title(&self, t: &str) {
        *self.explicit_sidebar_title.borrow_mut() = Some(t.to_string());
        self.refresh_titles();
    }

    fn refresh_titles(&self) {
        let app = self.app_title.borrow().clone();
        let sub = self.subtitle.borrow().clone();
        match &*self.split.borrow() {
            Some(split) => {
                let st = self.explicit_sidebar_title.borrow().clone().unwrap_or(app);
                split.sidebar_title.set_title(&st);
                self.title.set_title(&self.page_title.borrow());
                self.title.set_subtitle(&sub);
            }
            None => {
                self.title.set_title(&app);
                self.title.set_subtitle(&sub);
            }
        }
    }

    // ── Navigation ──

    fn ensure_split(&self) {
        if self.split.borrow().is_some() {
            return;
        }
        let view = adw::OverlaySplitView::new();
        view.set_min_sidebar_width(220.0);
        view.set_max_sidebar_width(280.0);

        // Barre latérale.
        let sidebar_title = adw::WindowTitle::new("", "");
        let side_header = adw::HeaderBar::new();
        side_header.set_title_widget(Some(&sidebar_title));
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroll.set_vexpand(true);
        scroll.set_child(Some(&list));
        let footer = gtk::ListBox::new();
        footer.add_css_class("navigation-sidebar");
        let side_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        side_box.append(&scroll);
        side_box.append(&footer);
        let side_view = adw::ToolbarView::new();
        side_view.add_top_bar(&side_header);
        side_view.set_content(Some(&side_box));
        view.set_sidebar(Some(&side_view));

        // Bouton de bascule (convention GNOME : début de la header bar du contenu).
        let toggle = gtk::ToggleButton::new();
        toggle.set_icon_name("sidebar-show-symbolic");
        toggle.set_tooltip_text(Some(label("Afficher la barre latérale", "Show Sidebar")));
        view.bind_property("show-sidebar", &toggle, "active").bidirectional().sync_create().build();
        // Avant le bouton Retour : il ne bouge pas quand celui-ci paraît.
        self.header.remove(&self.back);
        self.header.pack_start(&toggle);
        self.header.pack_start(&self.back);

        // Le contenu existant passe à droite du séparateur.
        self.toasts.set_child(gtk::Widget::NONE);
        view.set_content(Some(&self.toolbar));
        self.toasts.set_child(Some(&view));

        // Adaptatif : superposition sous 600 sp.
        if let Ok(cond) = adw::BreakpointCondition::parse("max-width: 600sp") {
            let bp = adw::Breakpoint::new(cond);
            bp.add_setter(&view, "collapsed", Some(&true.to_value()));
            bp.add_setter(&view, "show-sidebar", Some(&false.to_value()));
            self.window.add_breakpoint(bp);
        }

        let (id, e) = (self.id, self.emit.clone());
        view.connect_show_sidebar_notify(move |v| e(UiEvent::SidebarToggled(id, v.shows_sidebar())));

        let menus: Rc<RefCell<HashMap<String, Menu>>> = Rc::new(RefCell::new(HashMap::new()));
        for lb in [&list, &footer] {
            // Les entrées à menu ne sont pas des pages : un clic ouvre leur menu.
            lb.set_activate_on_single_click(true);
            let (id, e, m) = (self.id, self.emit.clone(), menus.clone());
            let view_weak = view.downgrade();
            let sel = self.selected_cell();
            lb.connect_row_activated(move |_, row| {
                let name = row.widget_name().to_string();
                let menu = m.borrow().get(&name).cloned();
                if let Some(menu) = menu {
                    crate::system::popup_menu(row.upcast_ref(), id, e.clone(), &menu, -1.0, -1.0);
                } else {
                    if let Some(v) = view_weak.upgrade() {
                        if v.is_collapsed() {
                            v.set_show_sidebar(false);
                        }
                    }
                    *sel.borrow_mut() = Some(name.clone());
                    e(UiEvent::NavigationSelected(id, name));
                }
            });
        }
        for (lb, other_is_footer) in [(&list, true), (&footer, false)] {
            let (id, e, sup) = (self.id, self.emit.clone(), self.suppress.clone());
            let other = if other_is_footer { footer.clone() } else { list.clone() };
            let v = view.clone();
            let m = menus.clone();
            let selected = self.selected_cell();
            lb.connect_row_selected(move |lb, row| {
                if sup.get() {
                    return;
                }
                let Some(row) = row else { return };
                let page = row.widget_name().to_string();
                if m.borrow().contains_key(&page) {
                    // Rétablit la sélection de la page affichée.
                    sup.set(true);
                    lb.unselect_row(row);
                    let cur = selected.borrow().clone();
                    if let Some(cur) = cur {
                        for l in [lb, &other] {
                            let mut i = 0;
                            while let Some(r) = l.row_at_index(i) {
                                if r.widget_name() == cur.as_str() {
                                    l.select_row(Some(&r));
                                }
                                i += 1;
                            }
                        }
                    }
                    sup.set(false);
                    return;
                }
                // La page change à l'activation (clic, Entrée) : GTK sélectionne
                // aussi une ligne quand la liste prend le focus.
                sup.set(true);
                other.unselect_all();
                sup.set(false);
                let _ = (&v, &e, id);
            });
        }

        *self.split.borrow_mut() = Some(Split {
            view,
            toggle,
            empty: Cell::new(false),
            wanted: Cell::new(true),
            sidebar_title,
            list,
            footer,
            ids: RefCell::new(vec![]),
            footer_ids: RefCell::new(vec![]),
            menus,
        });
        self.refresh_titles();
    }

    pub fn set_navigation(&self, items: &[NavItem], footer: &[NavItem]) {
        self.ensure_split();
        {
            let guard = self.split.borrow();
            let split = guard.as_ref().unwrap();
            self.suppress.set(true);
            fill_list(&split.list, items);
            fill_list(&split.footer, footer);
            let mut m = split.menus.borrow_mut();
            m.clear();
            for i in items.iter().chain(footer.iter()) {
                if let Some(menu) = &i.menu {
                    m.insert(i.id.clone(), menu.clone());
                }
            }
            split.footer.set_visible(!footer.is_empty());
            // Sans navigation (écran de connexion), pas de barre latérale du tout.
            let empty = items.is_empty() && footer.is_empty();
            if empty != split.empty.get() {
                if empty {
                    split.wanted.set(split.view.shows_sidebar());
                }
                split.empty.set(empty);
                split.toggle.set_visible(!empty);
                split.view.set_show_sidebar(if empty { false } else { split.wanted.get() });
            }
            *split.ids.borrow_mut() = items.iter().map(|i| i.id.clone()).collect();
            *split.footer_ids.borrow_mut() = footer.iter().map(|i| i.id.clone()).collect();
            self.suppress.set(false);
        }
        let selected = self.selected.borrow().clone();
        if let Some(sel) = selected {
            self.select(&sel);
        }
    }

    pub fn select(&self, page: &str) {
        *self.selected.borrow_mut() = Some(page.to_string());
        *self.selected_shared.borrow_mut() = Some(page.to_string());
        let split = self.split.borrow();
        let Some(split) = split.as_ref() else { return };
        self.suppress.set(true);
        let main = split.ids.borrow().iter().position(|i| i == page);
        let foot = split.footer_ids.borrow().iter().position(|i| i == page);
        match (main, foot) {
            (Some(i), _) => {
                split.footer.unselect_all();
                split.list.select_row(split.list.row_at_index(i as i32).as_ref());
            }
            (None, Some(i)) => {
                split.list.unselect_all();
                split.footer.select_row(split.footer.row_at_index(i as i32).as_ref());
            }
            _ => {
                split.list.unselect_all();
                split.footer.unselect_all();
            }
        }
        self.suppress.set(false);
    }

    pub fn set_sidebar_visible(&self, v: bool) {
        if let Some(split) = &*self.split.borrow() {
            split.wanted.set(v);
            if !split.empty.get() {
                split.view.set_show_sidebar(v);
            }
        }
    }

    // ── Actions ──

    pub fn set_actions(&self, actions: &[ToolbarAction]) {
        for w in self.actions.borrow_mut().drain(..) {
            self.header.remove(&w);
        }
        for a in actions {
            let b = match a.icon {
                Some(icon) => {
                    let b = gtk::Button::from_icon_name(&crate::system::icon_name(icon));
                    b.set_tooltip_text(Some(&a.title));
                    b
                }
                None => gtk::Button::with_label(&a.title),
            };
            b.set_sensitive(a.enabled);
            let (id, e, aid) = (self.id, self.emit.clone(), a.id.clone());
            b.connect_clicked(move |_| e(UiEvent::ActionTriggered(id, aid.clone())));
            match a.role {
                ActionRole::Primary => self.header.pack_start(&b),
                ActionRole::Secondary => self.header.pack_end(&b),
            }
            self.actions.borrow_mut().push(b.upcast());
        }
    }

    // ── Menus ──

    /// Convention GNOME : pas de barre de menus, mais un menu principal (☰)
    /// au bout de la header bar ; chaque menu de premier niveau y devient un
    /// sous-menu. Les raccourcis sont affichés dans le menu et actifs dans
    /// toute la fenêtre.
    pub fn set_menu_bar(&self, menus: &[Menu]) {
        if let Some((button, ctl)) = self.menu.borrow_mut().take() {
            self.header.remove(&button);
            self.window.remove_controller(&ctl);
        }
        self.window.insert_action_group("nui-menu", None::<&gio::ActionGroup>);
        if menus.is_empty() {
            return;
        }
        let group = gio::SimpleActionGroup::new();
        let ctl = gtk::ShortcutController::new();
        let root = gio::Menu::new();
        let mut n = 0usize;
        for m in menus {
            root.append_submenu(Some(&m.title), &self.build_menu(m, &group, &ctl, &mut n));
        }
        self.window.insert_action_group("nui-menu", Some(&group));
        self.window.add_controller(ctl.clone());
        let button = gtk::MenuButton::new();
        button.set_icon_name("open-menu-symbolic");
        button.set_tooltip_text(Some(label("Menu principal", "Main Menu")));
        button.set_primary(true);
        button.set_menu_model(Some(&root));
        self.header.pack_end(&button);
        *self.menu.borrow_mut() = Some((button, ctl));
    }

    fn build_menu(&self, m: &Menu, group: &gio::SimpleActionGroup, ctl: &gtk::ShortcutController, n: &mut usize) -> gio::Menu {
        let menu = gio::Menu::new();
        // Les séparateurs deviennent des sections (rendu GNOME).
        let mut section = gio::Menu::new();
        for entry in &m.entries {
            match entry {
                MenuEntry::Separator => {
                    if section.n_items() > 0 {
                        menu.append_section(None, &section);
                        section = gio::Menu::new();
                    }
                }
                MenuEntry::Submenu(sub) => {
                    section.append_submenu(Some(&sub.title), &self.build_menu(sub, group, ctl, n));
                }
                MenuEntry::Item(item) => {
                    let name = format!("i{n}");
                    *n += 1;
                    let action = gio::SimpleAction::new(&name, None);
                    action.set_enabled(item.enabled);
                    let (id, e, aid) = (self.id, self.emit.clone(), item.id.clone());
                    action.connect_activate(move |_, _| e(UiEvent::ActionTriggered(id, aid.clone())));
                    group.add_action(&action);
                    let detailed = format!("nui-menu.{name}");
                    let mi = gio::MenuItem::new(Some(&item.title), Some(&detailed));
                    if let Some(sc) = item.shortcut {
                        let accel = sc.to_gtk();
                        mi.set_attribute_value("accel", Some(&accel.to_variant()));
                        if let Some(trigger) = gtk::ShortcutTrigger::parse_string(&accel) {
                            ctl.add_shortcut(gtk::Shortcut::new(Some(trigger), Some(gtk::NamedAction::new(&detailed))));
                        }
                    }
                    section.append_item(&mi);
                }
                other => nativeui_platform::report_unhandled(nativeui_platform::Platform::Linux, other),
            }
        }
        if section.n_items() > 0 {
            menu.append_section(None, &section);
        }
        menu
    }

    // ── Recherche ──

    pub fn set_search(&self, placeholder: Option<&str>) {
        if self.search.borrow().is_none() {
            let Some(ph) = placeholder else { return };
            let entry = gtk::SearchEntry::new();
            entry.set_search_delay(0);
            entry.set_placeholder_text(Some(ph));
            entry.set_hexpand(true);
            let clamp = adw::Clamp::new();
            clamp.set_maximum_size(420);
            clamp.set_child(Some(&entry));
            let bar = gtk::SearchBar::new();
            bar.set_child(Some(&clamp));
            bar.connect_entry(&entry);
            bar.set_key_capture_widget(Some(&self.window));
            let toggle = gtk::ToggleButton::new();
            toggle.set_icon_name("system-search-symbolic");
            toggle.set_tooltip_text(Some(label("Rechercher", "Search")));
            toggle.bind_property("active", &bar, "search-mode-enabled").bidirectional().sync_create().build();
            // La loupe reste au plus près des boutons de fenêtre.
            self.header.pack_end(&toggle);
            self.toolbar.add_top_bar(&bar);
            let (id, e) = (self.id, self.emit.clone());
            entry.connect_search_changed(move |w| e(UiEvent::SearchChanged(id, w.text().to_string())));
            *self.search.borrow_mut() = Some(Search { toggle, entry });
            return;
        }
        let s = self.search.borrow();
        let s = s.as_ref().unwrap();
        s.toggle.set_visible(placeholder.is_some());
        if let Some(ph) = placeholder {
            s.entry.set_placeholder_text(Some(ph));
        }
    }

    /// Ouvre la barre de recherche et y place un texte (démo / tests).
    pub fn open_search(&self, text: &str) {
        if let Some(s) = &*self.search.borrow() {
            s.toggle.set_active(true);
            s.entry.set_text(text);
        }
    }
}

fn fill_list(list: &gtk::ListBox, items: &[NavItem]) {
    while let Some(row) = list.row_at_index(0) {
        list.remove(&row);
    }
    for item in items {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        if let Some(text) = &item.avatar {
            let a = adw::Avatar::new(28, Some(text), true);
            b.append(&a);
        } else if let Some(icon) = item.icon {
            b.append(&gtk::Image::from_icon_name(&crate::system::icon_name(icon)));
        }
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
        texts.set_hexpand(true);
        texts.set_valign(gtk::Align::Center);
        let l = gtk::Label::new(Some(&item.title));
        l.set_xalign(0.0);
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        texts.append(&l);
        if let Some(sub) = &item.subtitle {
            let s = gtk::Label::new(Some(sub));
            s.set_xalign(0.0);
            s.add_css_class("caption");
            s.add_css_class("dim-label");
            s.set_ellipsize(gtk::pango::EllipsizeMode::End);
            texts.append(&s);
        }
        b.append(&texts);
        if item.menu.is_some() {
            let i = gtk::Image::from_icon_name("pan-up-symbolic");
            i.add_css_class("dim-label");
            b.append(&i);
        }
        if let Some(badge) = &item.badge {
            let c = gtk::Label::new(Some(badge));
            if badge.is_empty() {
                c.add_css_class("nui-dot");
            } else {
                c.add_css_class("dim-label");
                c.add_css_class("numeric");
            }
            b.append(&c);
        }
        let row = gtk::ListBoxRow::new();
        row.set_widget_name(&item.id);
        row.set_child(Some(&b));
        list.append(&row);
    }
}
