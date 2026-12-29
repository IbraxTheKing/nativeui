//! Fenêtre macOS conforme aux Human Interface Guidelines :
//!
//! * `NSWindow` à barre d'outils unifiée (`fullSizeContentView`) ;
//! * avec navigation : `NSSplitViewController` dont le premier élément est
//!   un `sidebarWithViewController` — AppKit rend automatiquement la barre
//!   latérale en **Liquid Glass** flottant sur macOS 26 et en **Vibrancy**
//!   sur macOS ≤ 15 ; source list `NSTableView` ;
//! * toolbar : `toggleSidebar` + séparateur de suivi côté barre latérale,
//!   actions à droite, `NSSearchToolbarItem` en dernier ;
//! * titre de fenêtre = titre de la page, sous-titre natif.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSLayoutConstraint, NSScrollView, NSSplitViewController,
    NSSplitViewItem, NSTableColumn, NSTableColumnResizingOptions, NSTableView,
    NSTableViewColumnAutoresizingStyle, NSTableViewStyle, NSToolbar, NSToolbarDisplayMode, NSView,
    NSViewController, NSWindow, NSWindowStyleMask, NSWindowToolbarStyle,
};
use objc2_foundation::{NSIndexSet, NSPoint, NSRect, NSSize};

use nativeui_platform::{
    ActionRole, Menu, NavItem, Shortcut, StandardIcon, Tone, ToolbarAction, UiEvent, WidgetId,
};

use crate::classes::{SidebarSource, ToolbarDelegate, ToolbarEntry, WindowDelegate};
use crate::util::{activate, deactivate, ns};

type Emit = Rc<dyn Fn(UiEvent)>;

struct Split {
    vc: Retained<NSSplitViewController>,
    sidebar_item: Retained<NSSplitViewItem>,
    main: Retained<NSTableView>,
    footer: Retained<NSTableView>,
    footer_scroll: Retained<NSScrollView>,
    footer_height: Retained<NSLayoutConstraint>,
    main_src: Retained<SidebarSource>,
    footer_src: Retained<SidebarSource>,
}

pub(crate) struct MacWindow {
    mtm: MainThreadMarker,
    id: WidgetId,
    emit: Emit,
    pub window: Retained<NSWindow>,
    _delegate: Retained<WindowDelegate>,
    toolbar_delegate: Retained<ToolbarDelegate>,
    /// Vue qui accueille le widget central (sous la barre d'outils).
    pub host: Retained<NSView>,
    content_constraints: RefCell<Vec<Retained<NSLayoutConstraint>>>,
    split: RefCell<Option<Split>>,
    app_title: RefCell<String>,
    subtitle: RefCell<String>,
    page_title: RefCell<String>,
    actions: RefCell<Vec<ToolbarAction>>,
    search: RefCell<Option<String>>,
    size: Cell<(f64, f64)>,
    toolbar_gen: Cell<u32>,
    presented: Cell<bool>,
    back: Cell<bool>,
    shortcuts: Rc<RefCell<Vec<(String, Shortcut)>>>,
    monitor: RefCell<Option<Retained<objc2::runtime::AnyObject>>>,
    /// Entrées de navigation à menu (compte…) et dernière page affichée.
    nav_menus: Rc<RefCell<Vec<(String, Menu)>>>,
    last_page: Rc<RefCell<Option<String>>>,
    toast: RefCell<
        Option<(
            Retained<objc2_app_kit::NSBox>,
            Retained<objc2_app_kit::NSTextField>,
        )>,
    >,
    toast_serial: Rc<Cell<u64>>,
}

impl MacWindow {
    /// Fichiers déposés sur la fenêtre.
    pub fn accept_file_drops(&self, f: Box<dyn Fn(Vec<std::path::PathBuf>)>) {
        *self._delegate.ivars().on_files.borrow_mut() = Some(f);
        let types = objc2_foundation::NSArray::from_slice(&[unsafe {
            objc2_app_kit::NSPasteboardTypeFileURL
        }]);
        self.window.registerForDraggedTypes(&types);
    }

    pub fn new(mtm: MainThreadMarker, id: WidgetId, emit: Emit) -> Rc<Self> {
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(960.0, 640.0)),
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setToolbarStyle(NSWindowToolbarStyle::Unified);

        let (e1, e2) = (emit.clone(), emit.clone());
        let delegate = WindowDelegate::new(
            mtm,
            move || e1(UiEvent::CloseRequested(id)),
            move |w, h| {
                e2(UiEvent::Resized {
                    window: id,
                    width: w as i32,
                    height: h as i32,
                })
            },
        );
        window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

        let (e3, e4) = (emit.clone(), emit.clone());
        let toolbar_delegate = ToolbarDelegate::new(
            mtm,
            move |a| {
                if a == BACK {
                    e3(UiEvent::BackRequested(id))
                } else {
                    e3(UiEvent::ActionTriggered(id, a))
                }
            },
            move |t| e4(UiEvent::SearchChanged(id, t)),
        );

        let host = NSView::new(mtm);
        window.setContentView(Some(&host));

        let w = Rc::new(Self {
            mtm,
            id,
            emit,
            window,
            _delegate: delegate,
            toolbar_delegate,
            host,
            content_constraints: RefCell::new(Vec::new()),
            split: RefCell::new(None),
            app_title: RefCell::new(String::new()),
            subtitle: RefCell::new(String::new()),
            page_title: RefCell::new(String::new()),
            actions: RefCell::new(Vec::new()),
            search: RefCell::new(None),
            size: Cell::new((960.0, 640.0)),
            toolbar_gen: Cell::new(0),
            presented: Cell::new(false),
            back: Cell::new(false),
            shortcuts: Rc::new(RefCell::new(Vec::new())),
            monitor: RefCell::new(None),
            nav_menus: Rc::new(RefCell::new(Vec::new())),
            last_page: Rc::new(RefCell::new(None)),
            toast: RefCell::new(None),
            toast_serial: Rc::new(Cell::new(0)),
        });
        w.rebuild_toolbar();
        w
    }

    // ── Contenu ──

    pub fn set_content(&self, child: Option<&NSView>) {
        deactivate(&self.content_constraints.borrow());
        self.content_constraints.borrow_mut().clear();
        for v in self.host.subviews().iter() {
            v.removeFromSuperview();
        }
        if let Some(child) = child {
            child.setTranslatesAutoresizingMaskIntoConstraints(false);
            self.host.addSubview(child);
            // Sous la barre d'outils : on suit la zone sûre.
            let guide = self.host.safeAreaLayoutGuide();
            *self.content_constraints.borrow_mut() = activate(vec![
                child
                    .topAnchor()
                    .constraintEqualToAnchor(&guide.topAnchor()),
                child
                    .leadingAnchor()
                    .constraintEqualToAnchor(&self.host.leadingAnchor()),
                child
                    .trailingAnchor()
                    .constraintEqualToAnchor(&self.host.trailingAnchor()),
                child
                    .bottomAnchor()
                    .constraintEqualToAnchor(&self.host.bottomAnchor()),
            ]);
        }
    }

    // ── Titres ──

    pub fn set_title(&self, t: &str) {
        *self.app_title.borrow_mut() = t.into();
        self.refresh_titles();
    }

    pub fn set_subtitle(&self, t: &str) {
        *self.subtitle.borrow_mut() = t.into();
        self.refresh_titles();
    }

    pub fn set_page_title(&self, t: &str) {
        *self.page_title.borrow_mut() = t.into();
        self.refresh_titles();
    }

    fn refresh_titles(&self) {
        // Convention macOS : le titre de la fenêtre nomme le contenu affiché.
        let page = self.page_title.borrow();
        let title = if self.split.borrow().is_some() && !page.is_empty() {
            page.clone()
        } else {
            self.app_title.borrow().clone()
        };
        self.window.setTitle(&ns(&title));
        self.window.setSubtitle(&ns(&self.subtitle.borrow()));
    }

    // ── Taille / présentation ──

    pub fn set_default_size(&self, w: f64, h: f64) {
        self.size.set((w, h));
        self.window.setContentSize(NSSize::new(w, h));
    }

    pub fn set_min_size(&self, w: f64, h: f64) {
        self.window
            .setContentMinSize(NSSize::new(w.max(0.0), h.max(0.0)));
    }

    pub fn present(&self) {
        if !self.presented.replace(true) {
            self.window.center();
        }
        self.window.makeKeyAndOrderFront(None);
    }

    // ── Navigation ──

    fn ensure_split(&self) {
        if self.split.borrow().is_some() {
            return;
        }
        let mtm = self.mtm;
        let (id, e) = (self.id, self.emit.clone());
        // Tables de la barre latérale, connues après leur création.
        let tables: Rc<RefCell<Option<NavTables>>> = Rc::new(RefCell::new(None));
        let on_select: Rc<dyn Fn(String)> = {
            let (menus, last, e, keep, tables) = (
                self.nav_menus.clone(),
                self.last_page.clone(),
                e.clone(),
                Rc::new(RefCell::new(Vec::new())),
                tables.clone(),
            );
            Rc::new(move |page: String| {
                let menu = menus
                    .borrow()
                    .iter()
                    .find(|(p, _)| *p == page)
                    .map(|(_, m)| m.clone());
                let Some(menu) = menu else {
                    *last.borrow_mut() = Some(page.clone());
                    e(UiEvent::NavigationSelected(id, page));
                    return;
                };
                // Entrée à menu : menu au pointeur, la page affichée reste sélectionnée.
                let mut targets = Vec::new();
                let m = crate::more::build_menu(mtm, &menu.entries, id, &e, &mut targets);
                *keep.borrow_mut() = targets;
                let at = objc2_app_kit::NSEvent::mouseLocation();
                let (last, tables) = (last.clone(), tables.clone());
                let block = block2::RcBlock::new(
                    move |_t: std::ptr::NonNull<objc2_foundation::NSTimer>| {
                        if let (Some(p), Some(t)) =
                            (last.borrow().clone(), tables.borrow().as_ref())
                        {
                            t.select(&p);
                        }
                        m.popUpMenuPositioningItem_atLocation_inView(None, at, None);
                    },
                );
                unsafe {
                    objc2_foundation::NSTimer::scheduledTimerWithTimeInterval_repeats_block(
                        0.0, false, &block,
                    )
                };
            })
        };
        let main_src = SidebarSource::new(mtm, {
            let f = on_select.clone();
            move |page| f(page)
        });
        let footer_src = SidebarSource::new(mtm, move |page| on_select(page));
        let (main, main_scroll) = source_list(mtm, &main_src);
        let (footer, footer_scroll) = source_list(mtm, &footer_src);
        *tables.borrow_mut() = Some(NavTables {
            main: main.clone(),
            footer: footer.clone(),
            main_src: main_src.clone(),
            footer_src: footer_src.clone(),
        });
        footer_scroll.setHasVerticalScroller(false);

        let side = NSView::new(mtm);
        main_scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        footer_scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        side.addSubview(&main_scroll);
        side.addSubview(&footer_scroll);
        let footer_height = footer_scroll.heightAnchor().constraintEqualToConstant(0.0);
        activate(vec![
            main_scroll
                .topAnchor()
                .constraintEqualToAnchor(&side.topAnchor()),
            main_scroll
                .leadingAnchor()
                .constraintEqualToAnchor(&side.leadingAnchor()),
            main_scroll
                .trailingAnchor()
                .constraintEqualToAnchor(&side.trailingAnchor()),
            main_scroll
                .bottomAnchor()
                .constraintEqualToAnchor(&footer_scroll.topAnchor()),
            footer_scroll
                .leadingAnchor()
                .constraintEqualToAnchor(&side.leadingAnchor()),
            footer_scroll
                .trailingAnchor()
                .constraintEqualToAnchor(&side.trailingAnchor()),
            footer_scroll
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&side.bottomAnchor(), -8.0),
            footer_height.clone(),
        ]);

        let side_vc = NSViewController::new(mtm);
        side_vc.setView(&side);
        let content_vc = NSViewController::new(mtm);
        content_vc.setView(&self.host);

        let sidebar_item = NSSplitViewItem::sidebarWithViewController(&side_vc);
        sidebar_item.setMinimumThickness(200.0);
        sidebar_item.setMaximumThickness(300.0);
        sidebar_item.setCanCollapse(true);
        let content_item = NSSplitViewItem::splitViewItemWithViewController(&content_vc);

        let vc = NSSplitViewController::new(mtm);
        vc.addSplitViewItem(&sidebar_item);
        vc.addSplitViewItem(&content_item);

        self.window.setContentViewController(Some(&vc));
        let (w, h) = self.size.get();
        self.window.setContentSize(NSSize::new(w, h));

        *self.split.borrow_mut() = Some(Split {
            vc,
            sidebar_item,
            main,
            footer,
            footer_scroll,
            footer_height,
            main_src,
            footer_src,
        });
        self.rebuild_toolbar();
        self.refresh_titles();
    }

    pub fn set_navigation(&self, items: &[NavItem], footer: &[NavItem]) {
        *self.nav_menus.borrow_mut() = items
            .iter()
            .chain(footer.iter())
            .filter_map(|i| i.menu.clone().map(|m| (i.id.clone(), m)))
            .collect();
        // Avatar (initiales) : symbole de personne ; sous-titre après le nom.
        let adapt = |list: &[NavItem]| -> Vec<NavItem> {
            list.iter()
                .map(|i| {
                    let mut n = i.clone();
                    if n.avatar.is_some() && n.icon.is_none() {
                        n.icon = Some(StandardIcon::Users);
                    }
                    if let Some(sub) = &n.subtitle {
                        n.title = format!("{} — {}", n.title, sub);
                    }
                    n
                })
                .collect()
        };
        let (items, footer) = (adapt(items), adapt(footer));
        let (items, footer) = (items.as_slice(), footer.as_slice());
        if items.is_empty() && footer.is_empty() {
            // Sans entrée (connexion) : pas de barre latérale.
            if self.split.borrow().is_some() {
                self.set_sidebar_visible(false);
            }
            return;
        }
        self.ensure_split();
        self.set_sidebar_visible(true);
        let split = self.split.borrow();
        let s = split.as_ref().unwrap();
        let selected = selected_id(s);
        for src in [&s.main_src, &s.footer_src] {
            src.ivars().suppress.set(true);
        }
        s.main_src.set_items(items.to_vec());
        s.footer_src.set_items(footer.to_vec());
        s.main.reloadData();
        s.footer.reloadData();
        s.footer_height
            .setConstant(footer.len() as f64 * 32.0 + if footer.is_empty() { 0.0 } else { 8.0 });
        s.footer_scroll.setHidden(footer.is_empty());
        for src in [&s.main_src, &s.footer_src] {
            src.ivars().suppress.set(false);
        }
        drop(split);
        if let Some(sel) = selected {
            self.select(&sel);
        }
    }

    pub fn select(&self, page: &str) {
        *self.last_page.borrow_mut() = Some(page.to_string());
        let split = self.split.borrow();
        let Some(s) = split.as_ref() else { return };
        for src in [&s.main_src, &s.footer_src] {
            src.ivars().suppress.set(true);
        }
        let pairs = [
            (&s.main, &s.main_src, &s.footer),
            (&s.footer, &s.footer_src, &s.main),
        ];
        for (table, src, other) in pairs {
            if let Some(i) = src.index_of(page) {
                unsafe { other.deselectAll(None) };
                table.selectRowIndexes_byExtendingSelection(
                    &NSIndexSet::indexSetWithIndex(i),
                    false,
                );
            }
        }
        for src in [&s.main_src, &s.footer_src] {
            src.ivars().suppress.set(false);
        }
    }

    pub fn set_sidebar_visible(&self, v: bool) {
        if let Some(s) = &*self.split.borrow() {
            s.sidebar_item.setCollapsed(!v);
            let _ = &s.vc;
        }
    }

    // ── Toolbar ──

    pub fn set_actions(&self, actions: &[ToolbarAction]) {
        *self.actions.borrow_mut() = actions.to_vec();
        self.rebuild_toolbar();
    }

    pub fn set_search(&self, placeholder: Option<&str>) {
        *self.search.borrow_mut() = placeholder.map(str::to_string);
        self.rebuild_toolbar();
    }

    fn rebuild_toolbar(&self) {
        let mut entries = Vec::new();
        if self.split.borrow().is_some() {
            entries.push(ToolbarEntry::ToggleSidebar);
            entries.push(ToolbarEntry::TrackingSeparator);
        }
        if self.back.get() {
            entries.push(ToolbarEntry::Action(ToolbarAction {
                id: BACK.into(),
                title: "Retour".into(),
                icon: Some(StandardIcon::Back),
                role: ActionRole::Secondary,
                enabled: true,
            }));
        }
        entries.push(ToolbarEntry::FlexibleSpace);
        let actions = self.actions.borrow();
        for role in [ActionRole::Secondary, ActionRole::Primary] {
            for a in actions.iter().filter(|a| a.role == role) {
                entries.push(ToolbarEntry::Action(a.clone()));
            }
        }
        if let Some(p) = self.search.borrow().clone() {
            entries.push(ToolbarEntry::Search(p));
        }
        self.toolbar_delegate.set_entries(entries);

        // Une nouvelle instance à chaque changement : AppKit redemande
        // alors les éléments au délégué.
        let gen = self.toolbar_gen.get() + 1;
        self.toolbar_gen.set(gen);
        let toolbar = NSToolbar::initWithIdentifier(
            NSToolbar::alloc(self.mtm),
            &ns(&format!("nui.toolbar.{}.{}", self.id.0, gen)),
        );
        toolbar.setDisplayMode(NSToolbarDisplayMode::IconOnly);
        toolbar.setDelegate(Some(ProtocolObject::from_ref(&*self.toolbar_delegate)));
        self.window.setToolbar(Some(&toolbar));
    }
}

fn source_list(
    mtm: MainThreadMarker,
    src: &Retained<SidebarSource>,
) -> (Retained<NSTableView>, Retained<NSScrollView>) {
    let table = NSTableView::new(mtm);
    let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &ns("nav"));
    column.setResizingMask(NSTableColumnResizingOptions::AutoresizingMask);
    table.addTableColumn(&column);
    table.setColumnAutoresizingStyle(
        NSTableViewColumnAutoresizingStyle::UniformColumnAutoresizingStyle,
    );
    table.setHeaderView(None);
    table.setStyle(NSTableViewStyle::SourceList);
    table.setBackgroundColor(&NSColor::clearColor());
    table.setRowHeight(28.0);
    unsafe {
        table.setDataSource(Some(ProtocolObject::from_ref(&**src)));
        table.setDelegate(Some(ProtocolObject::from_ref(&**src)));
    }
    let scroll = NSScrollView::new(mtm);
    scroll.setDocumentView(Some(&table));
    scroll.setHasVerticalScroller(true);
    scroll.setDrawsBackground(false);
    (table, scroll)
}

fn selected_id(s: &Split) -> Option<String> {
    for (table, src) in [(&s.main, &s.main_src), (&s.footer, &s.footer_src)] {
        let row = table.selectedRow();
        if row >= 0 && (row as usize) < src.len() {
            return src.item_id(row as usize);
        }
    }
    None
}

/// Action de barre d'outils réservée au bouton Retour.
const BACK: &str = "\u{0}back";

struct NavTables {
    main: Retained<NSTableView>,
    footer: Retained<NSTableView>,
    main_src: Retained<SidebarSource>,
    footer_src: Retained<SidebarSource>,
}

impl NavTables {
    fn select(&self, page: &str) {
        for src in [&self.main_src, &self.footer_src] {
            src.ivars().suppress.set(true);
        }
        for (table, src, other) in [
            (&self.main, &self.main_src, &self.footer),
            (&self.footer, &self.footer_src, &self.main),
        ] {
            if let Some(i) = src.index_of(page) {
                unsafe { other.deselectAll(None) };
                table.selectRowIndexes_byExtendingSelection(
                    &NSIndexSet::indexSetWithIndex(i),
                    false,
                );
            }
        }
        for src in [&self.main_src, &self.footer_src] {
            src.ivars().suppress.set(false);
        }
    }
}

impl MacWindow {
    pub fn set_back_enabled(&self, on: bool) {
        if self.back.replace(on) != on {
            self.rebuild_toolbar();
        }
    }

    /// Raccourcis de fenêtre : moniteur local des touches (fenêtre active).
    pub fn set_shortcuts(&self, list: Vec<(String, Shortcut)>) {
        *self.shortcuts.borrow_mut() = list;
        if self.monitor.borrow().is_some() {
            return;
        }
        let (list, emit, id, win, mtm) = (
            self.shortcuts.clone(),
            self.emit.clone(),
            self.id,
            self.window.clone(),
            self.mtm,
        );
        let block = block2::RcBlock::new(
            move |event: std::ptr::NonNull<objc2_app_kit::NSEvent>| -> *mut objc2_app_kit::NSEvent {
                let ev = unsafe { event.as_ref() };
                let same = ev
                    .window(mtm)
                    .map(|w| std::ptr::eq(&*w, &*win))
                    .unwrap_or(false);
                if same {
                    let flags = ev.modifierFlags();
                    let primary = flags.contains(objc2_app_kit::NSEventModifierFlags::Command);
                    let shift = flags.contains(objc2_app_kit::NSEventModifierFlags::Shift);
                    let alt = flags.contains(objc2_app_kit::NSEventModifierFlags::Option);
                    let key = key_of(ev);
                    let hit = key.and_then(|k| {
                        list.borrow()
                            .iter()
                            .find(|(_, s)| {
                                s.key == k
                                    && s.primary == primary
                                    && s.shift == shift
                                    && s.alt == alt
                            })
                            .map(|(n, _)| n.clone())
                    });
                    if let Some(name) = hit {
                        emit(UiEvent::ActionTriggered(id, name));
                        return std::ptr::null_mut();
                    }
                }
                event.as_ptr()
            },
        );
        let m = unsafe {
            objc2_app_kit::NSEvent::addLocalMonitorForEventsMatchingMask_handler(
                objc2_app_kit::NSEventMask::KeyDown,
                &block,
            )
        };
        *self.monitor.borrow_mut() = m.map(|m| unsafe { Retained::cast_unchecked(m) });
    }

    /// Message éphémère en bas de la fenêtre (4 s).
    pub fn toast(&self, text: &str, tone: Tone) {
        let mtm = self.mtm;
        let existing = self.toast.borrow().clone();
        let (b, label) = match existing {
            Some(x) => x,
            None => {
                let b = objc2_app_kit::NSBox::new(mtm);
                b.setBoxType(objc2_app_kit::NSBoxType::Custom);
                b.setTitlePosition(objc2_app_kit::NSTitlePosition::NoTitle);
                b.setCornerRadius(10.0);
                b.setBorderWidth(0.0);
                b.setContentViewMargins(NSSize::new(14.0, 8.0));
                let label = objc2_app_kit::NSTextField::wrappingLabelWithString(&ns(""), mtm);
                b.setContentView(Some(&label));
                b.setTranslatesAutoresizingMaskIntoConstraints(false);
                let root = self
                    .window
                    .contentView()
                    .unwrap_or_else(|| self.host.clone());
                root.addSubview(&b);
                activate(vec![
                    b.centerXAnchor()
                        .constraintEqualToAnchor(&root.centerXAnchor()),
                    b.bottomAnchor()
                        .constraintEqualToAnchor_constant(&root.bottomAnchor(), -24.0),
                    b.widthAnchor().constraintLessThanOrEqualToConstant(520.0),
                ]);
                *self.toast.borrow_mut() = Some((b.clone(), label.clone()));
                (b, label)
            }
        };
        label.setStringValue(&ns(text));
        let fill = match tone {
            Tone::Success => NSColor::systemGreenColor(),
            Tone::Warning => NSColor::systemOrangeColor(),
            Tone::Error => NSColor::systemRedColor(),
            _ => NSColor::windowBackgroundColor(),
        };
        b.setFillColor(&fill.colorWithAlphaComponent(0.92));
        b.setHidden(false);
        let serial = self.toast_serial.get() + 1;
        self.toast_serial.set(serial);
        let (counter, bx) = (self.toast_serial.clone(), b.clone());
        let block =
            block2::RcBlock::new(move |_t: std::ptr::NonNull<objc2_foundation::NSTimer>| {
                if counter.get() == serial {
                    bx.setHidden(true);
                }
            });
        unsafe {
            objc2_foundation::NSTimer::scheduledTimerWithTimeInterval_repeats_block(
                4.0, false, &block,
            )
        };
    }
}

/// Touche NativeUI d'un évènement clavier (raccourcis de fenêtre).
fn key_of(ev: &objc2_app_kit::NSEvent) -> Option<nativeui_platform::Key> {
    use nativeui_platform::Key;
    let chars = ev.charactersIgnoringModifiers()?.to_string();
    let c = chars.chars().next()?;
    Some(match c as u32 {
        0xF700 => Key::Up,
        0xF701 => Key::Down,
        0xF702 => Key::Left,
        0xF703 => Key::Right,
        0xF704..=0xF71B => Key::F((c as u32 - 0xF704 + 1) as u8),
        0xF729 => Key::Home,
        0xF72B => Key::End,
        0xF72C => Key::PageUp,
        0xF72D => Key::PageDown,
        0xF728 => Key::Delete,
        0x0D | 0x03 => Key::Enter,
        0x1B => Key::Escape,
        0x09 => Key::Tab,
        0x7F => Key::Backspace,
        0x20 => Key::Space,
        _ => Key::Char(c.to_ascii_lowercase()),
    })
}
