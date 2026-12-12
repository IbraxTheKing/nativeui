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
    NSBackingStoreType, NSColor, NSLayoutConstraint, NSTableColumnResizingOptions,
    NSTableViewColumnAutoresizingStyle, NSScrollView, NSSplitViewController, NSSplitViewItem,
    NSTableColumn, NSTableView, NSTableViewStyle, NSToolbar, NSToolbarDisplayMode, NSView,
    NSViewController, NSWindow, NSWindowStyleMask, NSWindowToolbarStyle,
};
use objc2_foundation::{NSIndexSet, NSPoint, NSRect, NSSize};

use nativeui_platform::{ActionRole, NavItem, ToolbarAction, UiEvent, WidgetId};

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
}

impl MacWindow {
    /// Fichiers déposés sur la fenêtre.
    pub fn accept_file_drops(&self, f: Box<dyn Fn(Vec<std::path::PathBuf>)>) {
        *self._delegate.ivars().on_files.borrow_mut() = Some(f);
        let types = objc2_foundation::NSArray::from_slice(&[unsafe { objc2_app_kit::NSPasteboardTypeFileURL }]);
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
            move |w, h| e2(UiEvent::Resized { window: id, width: w as i32, height: h as i32 }),
        );
        window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

        let (e3, e4) = (emit.clone(), emit.clone());
        let toolbar_delegate = ToolbarDelegate::new(
            mtm,
            move |a| e3(UiEvent::ActionTriggered(id, a)),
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
                child.topAnchor().constraintEqualToAnchor(&guide.topAnchor()),
                child.leadingAnchor().constraintEqualToAnchor(&self.host.leadingAnchor()),
                child.trailingAnchor().constraintEqualToAnchor(&self.host.trailingAnchor()),
                child.bottomAnchor().constraintEqualToAnchor(&self.host.bottomAnchor()),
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
        self.window.setContentMinSize(NSSize::new(w.max(0.0), h.max(0.0)));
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
        let main_src = SidebarSource::new(mtm, {
            let e = e.clone();
            move |page| e(UiEvent::NavigationSelected(id, page))
        });
        let footer_src = SidebarSource::new(mtm, move |page| e(UiEvent::NavigationSelected(id, page)));
        let (main, main_scroll) = source_list(mtm, &main_src);
        let (footer, footer_scroll) = source_list(mtm, &footer_src);
        footer_scroll.setHasVerticalScroller(false);

        let side = NSView::new(mtm);
        main_scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        footer_scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        side.addSubview(&main_scroll);
        side.addSubview(&footer_scroll);
        let footer_height = footer_scroll.heightAnchor().constraintEqualToConstant(0.0);
        activate(vec![
            main_scroll.topAnchor().constraintEqualToAnchor(&side.topAnchor()),
            main_scroll.leadingAnchor().constraintEqualToAnchor(&side.leadingAnchor()),
            main_scroll.trailingAnchor().constraintEqualToAnchor(&side.trailingAnchor()),
            main_scroll.bottomAnchor().constraintEqualToAnchor(&footer_scroll.topAnchor()),
            footer_scroll.leadingAnchor().constraintEqualToAnchor(&side.leadingAnchor()),
            footer_scroll.trailingAnchor().constraintEqualToAnchor(&side.trailingAnchor()),
            footer_scroll.bottomAnchor().constraintEqualToAnchor_constant(&side.bottomAnchor(), -8.0),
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
        self.ensure_split();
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
        s.footer_height.setConstant(footer.len() as f64 * 32.0 + if footer.is_empty() { 0.0 } else { 8.0 });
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
        let split = self.split.borrow();
        let Some(s) = split.as_ref() else { return };
        for src in [&s.main_src, &s.footer_src] {
            src.ivars().suppress.set(true);
        }
        let pairs = [(&s.main, &s.main_src, &s.footer), (&s.footer, &s.footer_src, &s.main)];
        for (table, src, other) in pairs {
            if let Some(i) = src.index_of(page) {
                unsafe { other.deselectAll(None) };
                table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(i), false);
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
    table.setColumnAutoresizingStyle(NSTableViewColumnAutoresizingStyle::UniformColumnAutoresizingStyle);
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
