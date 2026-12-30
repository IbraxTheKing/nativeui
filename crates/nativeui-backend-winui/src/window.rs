//! Fenêtre Windows 11 conforme aux recommandations Fluent :
//!
//! * contenu étendu dans la barre de titre, contrôle `TitleBar` (titre et
//!   sous-titre de l'app, bouton ☰ de la barre latérale, recherche
//!   `AutoSuggestBox` au centre) ;
//! * avec navigation : `NavigationView` en mode `Auto` — étendue sur une
//!   fenêtre large, **compacte (icônes)** quand on la replie ou sur une
//!   fenêtre moyenne, en superposition sur une fenêtre étroite ;
//! * en-tête de page : titre (`TitleTextBlockStyle`) + `CommandBar`
//!   (actions principales visibles, secondaires dans le menu « … ») ;
//! * matériau de fenêtre : `MicaBackdrop` (Base / BaseAlt) ou
//!   `DesktopAcrylicBackdrop`, jamais émulé.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows_core::{EventRevoker, IInspectable, Interface, Result};

use nativeui_platform::{
    ActionRole, ColorScheme, LifecycleEvent, Margins, Menu, NativeMaterial, NavItem, ToolbarAction, UiEvent, WidgetId,
};

use crate::bindings::*;
use crate::xaml;

/// Interface d'interop `IWindowNative` (microsoft.ui.xaml.window.h).
#[windows_core::interface("EECDBF0E-BAE9-4CB6-A68E-9598E1CB57BB")]
unsafe trait IWindowNative: windows_core::IUnknown {
    fn WindowHandle(&self, hwnd: *mut HWND) -> windows_core::HRESULT;
}

struct Nav {
    view: NavigationView,
    items: Vec<(String, NavigationViewItem)>,
    footer: Vec<(String, NavigationViewItem)>,
    /// Entrées qui ouvrent un menu au lieu d'une page (compte…).
    menus: Vec<(String, Menu)>,
}

/// Raccourcis de fenêtre, partagés avec le gestionnaire clavier.
type Shortcuts = std::sync::Arc<std::sync::Mutex<Vec<(String, nativeui_platform::Shortcut)>>>;

pub(crate) struct WinWindow {
    id: WidgetId,
    pub window: Window,
    root: Grid,
    title_bar: TitleBar,
    body: Grid,
    /// Ligne des menus : `MenuBar` à gauche ; la `CommandBar` y est placée à
    /// droite quand la page n'a pas de titre (évite une ligne d'en-tête vide).
    menu_row: Grid,
    /// Barre de menus sous la barre de titre (masquée sans menus).
    menu_bar: MenuBar,
    has_menus: Cell<bool>,
    actions_in_menu_row: Cell<bool>,
    menu_revokers: RefCell<Vec<EventRevoker>>,
    page: Grid,
    header: Grid,
    page_title: TextBlock,
    command_bar: CommandBar,
    content_host: Grid,
    nav: RefCell<Option<Nav>>,
    search: RefCell<Option<AutoSuggestBox>>,
    app_title: RefCell<String>,
    subtitle: RefCell<String>,
    page_title_text: RefCell<String>,
    has_actions: Cell<bool>,
    selected: RefCell<Option<String>>,
    revokers: RefCell<Vec<EventRevoker>>,
    shortcuts: Shortcuts,
    quiet: Cell<bool>,
    toast: RefCell<Option<UIElement>>,
    toast_serial: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl WinWindow {
    pub fn new(id: WidgetId) -> Result<Rc<Self>> {
        let window = Window::new()?;
        let w = window.cast::<IWindow>()?;

        // Racine : barre de titre (Auto) + menus (Auto) + corps (*).
        let root = Grid::new()?;
        let rows = root
            .cast::<IGrid>()?
            .RowDefinitions()?
            .cast::<windows_collections::IVector<RowDefinition>>()?;
        for h in [xaml::auto(), xaml::auto(), xaml::star(1.0)] {
            let r = RowDefinition::new()?;
            r.cast::<IRowDefinition>()?.SetHeight(h)?;
            rows.Append(&r)?;
        }

        let title_bar = TitleBar::new()?;
        xaml::append(&root, &title_bar)?;

        let menu_row = Grid::new()?;
        let mcols = menu_row
            .cast::<IGrid>()?
            .ColumnDefinitions()?
            .cast::<windows_collections::IVector<ColumnDefinition>>()?;
        for c in [xaml::auto(), xaml::star(1.0)] {
            let d = ColumnDefinition::new()?;
            d.cast::<IColumnDefinition>()?.SetWidth(c)?;
            mcols.Append(&d)?;
        }
        Grid::SetRow(&menu_row, 1)?;
        xaml::ui(&menu_row)?.SetVisibility(Visibility::Collapsed)?;
        xaml::append(&root, &menu_row)?;
        let menu_bar = MenuBar::new()?;
        xaml::fe(&menu_bar)?.SetVerticalAlignment(VerticalAlignment::Center)?;
        xaml::append(&menu_row, &menu_bar)?;

        let body = Grid::new()?;
        Grid::SetRow(&body, 2)?;
        xaml::append(&root, &body)?;

        // Page : en-tête (titre + actions) puis contenu.
        let page = Grid::new()?;
        let prow = page
            .cast::<IGrid>()?
            .RowDefinitions()?
            .cast::<windows_collections::IVector<RowDefinition>>()?;
        for h in [xaml::auto(), xaml::star(1.0)] {
            let r = RowDefinition::new()?;
            r.cast::<IRowDefinition>()?.SetHeight(h)?;
            prow.Append(&r)?;
        }
        let header = Grid::new()?;
        let hcols = header
            .cast::<IGrid>()?
            .ColumnDefinitions()?
            .cast::<windows_collections::IVector<ColumnDefinition>>()?;
        for c in [xaml::auto(), xaml::star(1.0)] {
            let d = ColumnDefinition::new()?;
            d.cast::<IColumnDefinition>()?.SetWidth(c)?;
            hcols.Append(&d)?;
        }
        xaml::fe(&header)?.SetMargin(Thickness {
            left: 24.0,
            top: 16.0,
            right: 16.0,
            bottom: 8.0,
        })?;
        let page_title = TextBlock::new()?;
        xaml::set_style(&page_title, Some("Nui.Text.LargeTitle.Neutral"))?;
        xaml::fe(&page_title)?.SetVerticalAlignment(VerticalAlignment::Center)?;
        xaml::append(&header, &page_title)?;
        let command_bar = CommandBar::new()?;
        let cb = command_bar.cast::<ICommandBar>()?;
        cb.SetDefaultLabelPosition(CommandBarDefaultLabelPosition::Right)?;
        // Colonne « * » : la CommandBar reçoit la largeur restante et range
        // d'elle-même ses actions dans « … » quand la fenêtre rétrécit.
        cb.SetIsDynamicOverflowEnabled(true)?;
        xaml::fe(&command_bar)?.SetHorizontalAlignment(HorizontalAlignment::Right)?;
        xaml::fe(&command_bar)?.SetMargin(Thickness {
            left: 12.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        })?;
        xaml::fe(&command_bar)?.SetVerticalAlignment(VerticalAlignment::Center)?;
        command_bar
            .cast::<IControl>()?
            .SetBackground(&xaml::transparent()?)?;
        Grid::SetColumn(&command_bar, 1)?;
        xaml::append(&header, &command_bar)?;
        xaml::ui(&header)?.SetVisibility(Visibility::Collapsed)?;
        xaml::append(&page, &header)?;

        let content_host = Grid::new()?;
        Grid::SetRow(&content_host, 1)?;
        xaml::append(&page, &content_host)?;
        xaml::append(&body, &page)?;

        w.SetContent(&root)?;
        w.SetExtendsContentIntoTitleBar(true)?;
        w.SetTitleBar(&title_bar)?;

        let me = Rc::new(Self {
            id,
            window,
            root,
            title_bar,
            body,
            menu_row,
            menu_bar,
            has_menus: Cell::new(false),
            actions_in_menu_row: Cell::new(false),
            menu_revokers: RefCell::new(Vec::new()),
            page,
            header,
            page_title,
            command_bar,
            content_host,
            nav: RefCell::new(None),
            search: RefCell::new(None),
            app_title: RefCell::new(String::new()),
            subtitle: RefCell::new(String::new()),
            page_title_text: RefCell::new(String::new()),
            has_actions: Cell::new(false),
            selected: RefCell::new(None),
            revokers: RefCell::new(Vec::new()),
            shortcuts: Default::default(),
            quiet: Cell::new(false),
            toast: RefCell::new(None),
            toast_serial: Default::default(),
        });
        me.set_material(NativeMaterial::Solid)?;
        me.connect()?;
        Ok(me)
    }

    fn connect(&self) -> Result<()> {
        let id = self.id;
        let mut rv = self.revokers.borrow_mut();
        let app_window = self.window.cast::<IWindow2>()?.AppWindow()?;
        rv.push(app_window.cast::<IAppWindow>()?.Closing(move |_, args| {
            if let Ok(a) = args.ok() {
                let _ = a
                    .cast::<IAppWindowClosingEventArgs>()
                    .and_then(|a| a.SetCancel(true));
            }
            crate::emit(UiEvent::CloseRequested(id));
        })?);
        rv.push(self.window.cast::<IWindow>()?.SizeChanged(move |_, args| {
            if let Ok(size) = args
                .ok()
                .and_then(|a| a.cast::<IWindowSizeChangedEventArgs>()?.Size())
            {
                crate::emit(UiEvent::Resized {
                    window: id,
                    width: size.width as i32,
                    height: size.height as i32,
                });
            }
        })?);
        // `Activated` se répète (clavier, puis souris) : le changement seul.
        let active = std::sync::atomic::AtomicBool::new(false);
        rv.push(self.window.cast::<IWindow>()?.Activated(move |_, args| {
            if let Ok(state) = args.ok().and_then(|a| a.cast::<IWindowActivatedEventArgs>()?.WindowActivationState()) {
                let on = state != WindowActivationState::Deactivated;
                if active.swap(on, std::sync::atomic::Ordering::Relaxed) != on {
                    crate::emit(UiEvent::Lifecycle(LifecycleEvent::WindowActivated(id, on)));
                }
            }
        })?);
        // Focus : ces événements remontent de tout le contenu de la fenêtre.
        let root = xaml::ui(&self.root)?;
        rv.push(root.GotFocus(|_, _| crate::backend::focus_moved())?);
        rv.push(root.LostFocus(|_, _| crate::backend::focus_moved())?);
        rv.push(self.title_bar.cast::<ITitleBar>()?.BackRequested(move |_, _| crate::emit(UiEvent::BackRequested(id)))?);
        // Raccourcis de fenêtre : vus avant les contrôles (tunnel).
        let list = self.shortcuts.clone();
        rv.push(xaml::ui(&self.root)?.PreviewKeyDown(move |_, args| {
            let Ok(a) = args.ok().and_then(|a| a.cast::<IKeyRoutedEventArgs>()) else { return };
            let Ok(vk) = a.Key() else { return };
            let Some(key) = crate::canvas::map_key_pub(vk) else { return };
            let m = crate::canvas::modifiers_pub();
            let hit = list.lock().ok().and_then(|l| {
                l.iter()
                    .find(|(_, s)| s.key == key && s.primary == m.primary && s.shift == m.shift && s.alt == m.alt)
                    .map(|(n, _)| n.clone())
            });
            if let Some(name) = hit {
                let _ = a.SetHandled(true);
                crate::emit(UiEvent::ActionTriggered(id, name));
            }
        })?);
        rv.push(xaml::fe(&self.root)?.ActualThemeChanged(move |_, _| {
            crate::emit(UiEvent::Appearance(crate::services::appearance(crate::backend::scheme())));
        })?);
        rv.push(
            self.title_bar
                .cast::<ITitleBar>()?
                .PaneToggleRequested(move |_, _| {
                    if let Some(w) = crate::window(id) {
                        w.toggle_pane();
                    }
                })?,
        );
        Ok(())
    }

    pub fn hwnd(&self) -> Result<HWND> {
        let native = self.window.cast::<IWindowNative>()?;
        let mut hwnd: HWND = std::ptr::null_mut();
        // SAFETY: `hwnd` est une variable valide que l'appel remplit.
        unsafe { native.WindowHandle(&mut hwnd).ok()? };
        Ok(hwnd)
    }

    /// Facteur physique / logique de la fenêtre (1.0 à 96 ppp).
    pub fn scale(&self) -> f64 {
        match self.hwnd() {
            // SAFETY: `h` vient d'être lu et n'est pas nul.
            Ok(h) if !h.is_null() => match unsafe { GetDpiForWindow(h) } {
                0 => 1.0,
                dpi => dpi as f64 / 96.0,
            },
            _ => 1.0,
        }
    }

    pub fn id(&self) -> WidgetId {
        self.id
    }

    pub fn root(&self) -> &Grid {
        &self.root
    }

    pub fn app_title(&self) -> String {
        self.app_title.borrow().clone()
    }

    // ── Retour, raccourcis, messages éphémères ──

    pub fn set_back_enabled(&self, v: bool) -> Result<()> {
        let tb = self.title_bar.cast::<ITitleBar>()?;
        tb.SetIsBackButtonVisible(v)?;
        tb.SetIsBackButtonEnabled(v)
    }

    pub fn set_shortcuts(&self, list: Vec<(String, nativeui_platform::Shortcut)>) {
        if let Ok(mut l) = self.shortcuts.lock() {
            *l = list;
        }
    }

    /// Message éphémère : `InfoBar` en bas de la fenêtre, refermée après
    /// quelques secondes (ou par l'utilisateur).
    pub fn toast(&self, text: &str, tone: nativeui_platform::Tone) -> Result<()> {
        let existing = self.toast.borrow().clone();
        let bar = match existing {
            Some(b) => b,
            None => {
                let b = crate::extra::load(
                    "InfoBar",
                    "IsOpen=\"False\" IsClosable=\"True\" HorizontalAlignment=\"Center\" VerticalAlignment=\"Bottom\" MaxWidth=\"560\" Margin=\"24,0,24,24\"",
                )?;
                Grid::SetRowSpan(&b.cast::<FrameworkElement>()?, 3)?;
                xaml::append(&self.root, &b)?;
                *self.toast.borrow_mut() = Some(b.clone());
                b
            }
        };
        let ib = bar.cast::<crate::bindings_ext::IInfoBar>()?;
        ib.SetMessage(text)?;
        ib.SetSeverity(match tone {
            nativeui_platform::Tone::Success => 1,
            nativeui_platform::Tone::Warning => 2,
            nativeui_platform::Tone::Error => 3,
            _ => 0,
        })?;
        ib.SetIsOpen(true)?;
        let serial = self.toast_serial.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let (counter, id) = (self.toast_serial.clone(), self.id);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(4000));
            crate::backend::post(Box::new(move || {
                if counter.load(std::sync::atomic::Ordering::Relaxed) != serial {
                    return;
                }
                if let Some(w) = crate::window(id) {
                    if let Some(b) = w.toast.borrow().as_ref() {
                        let _ = b.cast::<crate::bindings_ext::IInfoBar>().and_then(|i| i.SetIsOpen(false));
                    }
                }
            }));
        });
        Ok(())
    }

    // ── Contenu ──

    pub fn set_content(&self, el: Option<&UIElement>) -> Result<()> {
        xaml::clear_children(&self.content_host)?;
        if let Some(el) = el {
            xaml::append(&self.content_host, el)?;
        }
        Ok(())
    }

    /// Grille qui porte le contenu de la fenêtre.
    pub fn page_host(&self) -> &Grid {
        &self.content_host
    }

    /// Élément passager par-dessus la page (geste de navigation).
    pub fn add_page_overlay(&self, el: &UIElement) -> Result<()> {
        Grid::SetRow(&el.cast::<FrameworkElement>()?, 1)?;
        xaml::append(&self.page, el)
    }

    pub fn remove_page_overlay(&self, el: &UIElement) -> Result<()> {
        let children = self.page.cast::<IPanel>()?.Children()?.cast::<windows_collections::IVector<UIElement>>()?;
        let mut i = 0;
        if children.IndexOf(el, &mut i)? {
            children.RemoveAt(i)?;
        }
        Ok(())
    }

    pub fn set_margins(&self, m: Margins) -> Result<()> {
        xaml::fe(&self.content_host)?.SetMargin(xaml::thickness(m))
    }

    pub fn set_default_size(&self, width: i32, height: i32) -> Result<()> {
        let s = self.scale();
        let app_window = self.window.cast::<IWindow2>()?.AppWindow()?;
        app_window.cast::<IAppWindow>()?.Resize(SizeInt32 {
            width: (width as f64 * s).round() as i32,
            height: (height as f64 * s).round() as i32,
        })
    }

    /// Taille minimale de la fenêtre (pixels logiques, ≤ 0 : pas de limite).
    pub fn set_min_size(&self, width: i32, height: i32) -> Result<()> {
        let s = self.scale();
        let app_window = self.window.cast::<IWindow2>()?.AppWindow()?;
        let presenter = app_window.cast::<IAppWindow>()?.Presenter()?;
        let Ok(p) = presenter.cast::<IOverlappedPresenter3>() else {
            return Ok(());
        };
        let px = |v: i32| (v > 0).then(|| (v as f64 * s).round() as i32);
        p.SetPreferredMinimumWidth(px(width))?;
        p.SetPreferredMinimumHeight(px(height))
    }

    pub fn present(&self) -> Result<()> {
        self.window.cast::<IWindow>()?.Activate()
    }

    pub fn hide(&self) -> Result<()> {
        self.window
            .cast::<IWindow2>()?
            .AppWindow()?
            .cast::<IAppWindow>()?
            .Hide()
    }

    pub fn close(&self) -> Result<()> {
        self.revokers.borrow_mut().clear();
        self.window.cast::<IWindow>()?.Close()
    }

    // ── Apparence ──

    pub fn set_material(&self, m: NativeMaterial) -> Result<()> {
        let w2 = self.window.cast::<IWindow2>()?;
        let backdrop: Option<SystemBackdrop> = match m {
            NativeMaterial::Mica | NativeMaterial::MicaAlt => {
                let b = MicaBackdrop::new()?;
                b.cast::<IMicaBackdrop>()?
                    .SetKind(if m == NativeMaterial::MicaAlt {
                        MicaKind::BaseAlt
                    } else {
                        MicaKind::Base
                    })?;
                Some(b.cast()?)
            }
            NativeMaterial::Acrylic => Some(DesktopAcrylicBackdrop::new()?.cast()?),
            _ => None,
        };
        match &backdrop {
            Some(b) => {
                w2.SetSystemBackdrop(b)?;
                self.root
                    .cast::<IPanel>()?
                    .SetBackground(&xaml::transparent()?)?;
            }
            None => {
                w2.SetSystemBackdrop(None::<&SystemBackdrop>)?;
                if let Some(b) = xaml::brush("ApplicationPageBackgroundThemeBrush") {
                    self.root.cast::<IPanel>()?.SetBackground(&b)?;
                }
            }
        }
        Ok(())
    }

    pub fn set_color_scheme(&self, scheme: ColorScheme) -> Result<()> {
        xaml::fe(&self.root)?.SetRequestedTheme(match scheme {
            ColorScheme::System => ElementTheme::Default,
            ColorScheme::Light => ElementTheme::Light,
            ColorScheme::Dark => ElementTheme::Dark,
        })
    }

    // ── Titres ──

    pub fn set_title(&self, t: &str) -> Result<()> {
        *self.app_title.borrow_mut() = t.into();
        self.window.cast::<IWindow>()?.SetTitle(t)?;
        self.title_bar.cast::<ITitleBar>()?.SetTitle(t)
    }

    pub fn set_subtitle(&self, t: &str) -> Result<()> {
        *self.subtitle.borrow_mut() = t.into();
        self.title_bar.cast::<ITitleBar>()?.SetSubtitle(t)
    }

    pub fn set_page_title(&self, t: &str) -> Result<()> {
        *self.page_title_text.borrow_mut() = t.into();
        self.page_title.cast::<ITextBlock>()?.SetText(t)?;
        self.refresh_header()
    }

    pub fn set_sidebar_title(&self, t: &str) -> Result<()> {
        if let Some(nav) = &*self.nav.borrow() {
            nav.view.cast::<INavigationView2>()?.SetPaneTitle(t)?;
        }
        Ok(())
    }

    fn refresh_header(&self) -> Result<()> {
        let title = !self.page_title_text.borrow().is_empty();
        xaml::ui(&self.page_title)?.SetVisibility(if title {
            Visibility::Visible
        } else {
            Visibility::Collapsed
        })?;
        // Avec une barre de menus et sans titre de page, les actions vont sur
        // la ligne des menus (comme les IDE Windows) au lieu d'un en-tête vide.
        let in_menu_row = self.has_menus.get() && !title;
        if in_menu_row != self.actions_in_menu_row.get() {
            let (from, to) = if in_menu_row { (&self.header, &self.menu_row) } else { (&self.menu_row, &self.header) };
            xaml::detach(from, &self.command_bar)?;
            xaml::append(to, &self.command_bar)?;
            self.actions_in_menu_row.set(in_menu_row);
        }
        xaml::ui(&self.menu_row)?.SetVisibility(if self.has_menus.get() { Visibility::Visible } else { Visibility::Collapsed })?;
        let visible = title || (self.has_actions.get() && !in_menu_row);
        xaml::ui(&self.header)?.SetVisibility(if visible {
            Visibility::Visible
        } else {
            Visibility::Collapsed
        })
    }

    // ── Navigation ──

    fn ensure_nav(&self) -> Result<()> {
        if self.nav.borrow().is_some() {
            return Ok(());
        }
        let view = NavigationView::new()?;
        let nv = view.cast::<INavigationView>()?;
        let nv2 = view.cast::<INavigationView2>()?;
        nv2.SetPaneDisplayMode(NavigationViewPaneDisplayMode::Auto)?;
        nv2.SetIsBackButtonVisible(NavigationViewBackButtonVisible::Collapsed)?;
        nv.SetIsSettingsVisible(false)?;
        // Le bouton ☰ vit dans la barre de titre (convention Windows 11).
        nv.SetIsPaneToggleButtonVisible(false)?;
        nv.SetOpenPaneLength(280.0)?;

        // La page passe dans la NavigationView.
        xaml::detach(&self.body, &self.page)?;
        view.cast::<IContentControl>()?.SetContent(&self.page)?;
        xaml::append(&self.body, &view)?;
        self.title_bar
            .cast::<ITitleBar>()?
            .SetIsPaneToggleButtonVisible(true)?;

        let id = self.id;
        let mut rv = self.revokers.borrow_mut();
        rv.push(nv.SelectionChanged(move |_, args| {
            if crate::applying() {
                return;
            }
            let Ok(item) = args.ok().and_then(|a| {
                a.cast::<INavigationViewSelectionChangedEventArgs>()?
                    .SelectedItem()
            }) else {
                return;
            };
            let Some(w) = crate::window(id) else { return };
            let Some(page) = w.item_id(&item) else { return };
            let menu = w.nav.borrow().as_ref().and_then(|n| n.menus.iter().find(|(p, _)| *p == page).map(|(_, m)| m.clone()));
            if let Some(menu) = menu {
                // Entrée à menu : on revient à la page affichée et on ouvre le menu.
                if let Ok(target) = item.cast::<UIElement>() {
                    crate::backend::post(Box::new(move || {
                        let Some(w) = crate::window(id) else { return };
                        let previous = w.selected.borrow().clone();
                        let _ = w.select_quiet(previous.as_deref());
                        let _ = crate::system::popup_menu(&target, id, &menu, -1.0, -1.0);
                    }));
                }
                return;
            }
            if w.quiet.get() {
                return;
            }
            crate::emit(UiEvent::NavigationSelected(id, page));
        })?);
        rv.push(nv2.PaneOpened(move |_, _| crate::emit(UiEvent::SidebarToggled(id, true)))?);
        rv.push(nv2.PaneClosed(move |_, _| crate::emit(UiEvent::SidebarToggled(id, false)))?);
        drop(rv);

        *self.nav.borrow_mut() = Some(Nav {
            view,
            items: vec![],
            footer: vec![],
            menus: vec![],
        });
        Ok(())
    }

    fn item_id(&self, item: &IInspectable) -> Option<String> {
        let nav = self.nav.borrow();
        let nav = nav.as_ref()?;
        nav.items
            .iter()
            .chain(nav.footer.iter())
            .find(|(_, it)| xaml::same(it, item))
            .map(|(id, _)| id.clone())
    }

    fn toggle_pane(&self) {
        if let Some(nav) = &*self.nav.borrow() {
            if let Ok(nv) = nav.view.cast::<INavigationView>() {
                let open = nv.IsPaneOpen().unwrap_or(true);
                let _ = nv.SetIsPaneOpen(!open);
            }
        }
    }

    pub fn set_navigation(&self, items: &[NavItem], footer: &[NavItem]) -> Result<()> {
        self.ensure_nav()?;
        {
            let mut nav = self.nav.borrow_mut();
            let nav = nav.as_mut().unwrap();
            let nv = nav.view.cast::<INavigationView>()?;
            nav.items = fill(&nv.MenuItems()?.cast()?, items)?;
            nav.footer = fill(&nv.FooterMenuItems()?.cast()?, footer)?;
            nav.menus = items
                .iter()
                .chain(footer.iter())
                .filter_map(|i| i.menu.clone().map(|m| (i.id.clone(), m)))
                .collect();
            // Sans entrée (connexion), ni volet ni bouton ☰.
            let empty = items.is_empty() && footer.is_empty();
            nav.view.cast::<INavigationView2>()?.SetIsPaneVisible(!empty)?;
            self.title_bar.cast::<ITitleBar>()?.SetIsPaneToggleButtonVisible(!empty)?;
        }
        let selected = self.selected.borrow().clone();
        if let Some(sel) = selected {
            self.select(&sel)?;
        }
        Ok(())
    }

    pub fn select(&self, page: &str) -> Result<()> {
        *self.selected.borrow_mut() = Some(page.to_string());
        let nav = self.nav.borrow();
        let Some(nav) = nav.as_ref() else {
            return Ok(());
        };
        if let Some((_, item)) = nav
            .items
            .iter()
            .chain(nav.footer.iter())
            .find(|(id, _)| id == page)
        {
            nav.view.cast::<INavigationView>()?.SetSelectedItem(item)?;
        }
        Ok(())
    }

    /// Sélection sans événement (`None` : aucune entrée).
    fn select_quiet(&self, page: Option<&str>) -> Result<()> {
        self.quiet.set(true);
        let r = match page {
            Some(p) => self.select(p),
            None => {
                if let Some(nav) = &*self.nav.borrow() {
                    let _ = nav.view.cast::<INavigationView>()?.SetSelectedItem(None::<&IInspectable>);
                }
                Ok(())
            }
        };
        self.quiet.set(false);
        r
    }

    pub fn set_sidebar_visible(&self, v: bool) -> Result<()> {
        if let Some(nav) = &*self.nav.borrow() {
            nav.view.cast::<INavigationView>()?.SetIsPaneOpen(v)?;
        }
        Ok(())
    }

    // ── Menus ──

    /// `MenuBar` sous la barre de titre (comme le Bloc-notes de Windows 11) ;
    /// les raccourcis sont des `KeyboardAccelerator`, actifs dans toute la
    /// fenêtre et affichés dans les menus.
    pub fn set_menu_bar(&self, menus: &[Menu]) -> Result<()> {
        let rv = crate::workbench::fill_menu_bar(&self.menu_bar, menus, self.id)?;
        *self.menu_revokers.borrow_mut() = rv;
        self.has_menus.set(!menus.is_empty());
        self.refresh_header()
    }

    // ── Actions ──

    pub fn set_actions(&self, actions: &[ToolbarAction]) -> Result<()> {
        let cb = self.command_bar.cast::<ICommandBar>()?;
        let primary: windows_collections::IVector<ICommandBarElement> =
            cb.PrimaryCommands()?.cast()?;
        let secondary: windows_collections::IVector<ICommandBarElement> =
            cb.SecondaryCommands()?.cast()?;
        primary.Clear()?;
        secondary.Clear()?;
        for a in actions {
            let b = AppBarButton::new()?;
            let ab = b.cast::<IAppBarButton>()?;
            ab.SetLabel(&a.title)?;
            if let Some(icon) = a.icon {
                ab.SetIcon(&xaml::icon(crate::look::glyph(icon), 16.0)?.cast::<IconElement>()?)?;
            }
            b.cast::<IControl>()?.SetIsEnabled(a.enabled)?;
            let (id, aid) = (self.id, a.id.clone());
            let revoker = b
                .cast::<IButtonBase>()?
                .Click(move |_, _| crate::emit(UiEvent::ActionTriggered(id, aid.clone())))?;
            self.revokers.borrow_mut().push(revoker);
            let el: ICommandBarElement = b.cast()?;
            match a.role {
                ActionRole::Primary => primary.Append(&el)?,
                ActionRole::Secondary => secondary.Append(&el)?,
            }
        }
        cb.SetOverflowButtonVisibility(if secondary.Size()? > 0 {
            CommandBarOverflowButtonVisibility::Auto
        } else {
            CommandBarOverflowButtonVisibility::Collapsed
        })?;
        self.has_actions.set(!actions.is_empty());
        self.refresh_header()
    }

    // ── Recherche ──

    pub fn set_search(&self, placeholder: Option<&str>) -> Result<()> {
        let tb = self.title_bar.cast::<ITitleBar>()?;
        let Some(ph) = placeholder else {
            if self.search.borrow().is_some() {
                tb.SetContent(None::<&UIElement>)?;
            }
            return Ok(());
        };
        let existing = self.search.borrow().clone();
        let search = match existing {
            Some(s) => s,
            None => {
                let s = AutoSuggestBox::new()?;
                let a = s.cast::<IAutoSuggestBox>()?;
                a.SetQueryIcon(&xaml::icon('\u{E721}', 12.0)?.cast::<IconElement>()?)?;
                let f = xaml::fe(&s)?;
                f.SetMinWidth(220.0)?;
                f.SetMaxWidth(420.0)?;
                f.SetHorizontalAlignment(HorizontalAlignment::Stretch)?;
                f.SetVerticalAlignment(VerticalAlignment::Center)?;
                let id = self.id;
                let revoker = a.TextChanged(move |sender, args| {
                    let user = args
                        .ok()
                        .and_then(|a| a.cast::<IAutoSuggestBoxTextChangedEventArgs>()?.Reason())
                        .map(|r| r == AutoSuggestionBoxTextChangeReason::UserInput)
                        .unwrap_or(false);
                    if !user {
                        return;
                    }
                    if let Ok(text) = sender
                        .ok()
                        .and_then(|s| s.cast::<IAutoSuggestBox>()?.Text())
                    {
                        crate::emit(UiEvent::SearchChanged(id, text));
                    }
                })?;
                self.revokers.borrow_mut().push(revoker);
                *self.search.borrow_mut() = Some(s.clone());
                s
            }
        };
        search.cast::<IAutoSuggestBox>()?.SetPlaceholderText(ph)?;
        tb.SetContent(&search)
    }
}

fn fill(
    list: &windows_collections::IVector<IInspectable>,
    items: &[NavItem],
) -> Result<Vec<(String, NavigationViewItem)>> {
    list.Clear()?;
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let n = NavigationViewItem::new()?;
        match &it.subtitle {
            // Deux lignes (compte : nom puis serveur).
            Some(sub) => {
                let stack = StackPanel::new()?;
                let title = xaml::text_block(&it.title)?;
                title.cast::<ITextBlock>()?.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
                let st = xaml::text_block(sub)?;
                xaml::set_style(&st, Some(&crate::style::text_key(nativeui_platform::TextStyle::Caption, nativeui_platform::Tone::Dim)))?;
                st.cast::<ITextBlock>()?.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
                xaml::append(&stack, &title)?;
                xaml::append(&stack, &st)?;
                n.cast::<IContentControl>()?.SetContent(&stack.cast::<IInspectable>()?)?;
                AutomationProperties::SetName(&n.cast::<UIElement>()?, &format!("{}, {sub}", it.title))?;
            }
            None => n.cast::<IContentControl>()?.SetContent(&xaml::boxed(&it.title)?)?,
        }
        if let Some(initials) = &it.avatar {
            // Initiales en icône : visibles aussi en mode compact.
            let i = FontIcon::new()?;
            let fi = i.cast::<IFontIcon>()?;
            fi.SetGlyph(initials)?;
            fi.SetFontFamily(&xaml::font_family("Segoe UI Variable Text, Segoe UI")?)?;
            fi.SetFontSize(13.0)?;
            fi.SetFontWeight(FontWeight { weight: 600 })?;
            n.cast::<INavigationViewItem>()?.SetIcon(&i.cast::<IconElement>()?)?;
        } else if let Some(icon) = it.icon {
            n.cast::<INavigationViewItem>()?
                .SetIcon(&xaml::icon(crate::look::glyph(icon), 16.0)?.cast::<IconElement>()?)?;
        }
        if let Some(badge) = &it.badge {
            // InfoBadge : valeur numérique si possible, sinon pastille.
            let b = InfoBadge::new()?;
            if let Ok(v) = badge.trim().parse::<i32>() {
                b.cast::<IInfoBadge>()?.SetValue(v)?;
            }
            n.cast::<IDependencyObject>()?
                .SetValue(&NavigationViewItem::InfoBadgeProperty()?, &b)?;
        }
        list.Append(&n.cast::<IInspectable>()?)?;
        out.push((it.id.clone(), n));
    }
    Ok(out)
}
