//! Classes Objective-C définies en Rust : cibles d'actions, délégués.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSControlTextEditingDelegate, NSMenu, NSMenuDelegate, NSImageView, NSLayoutConstraint, NSSearchToolbarItem,
    NSStackView, NSTableCellView, NSTableColumn, NSTableView, NSTableViewDataSource,
    NSTableViewDelegate, NSTextDelegate, NSTextField, NSTextFieldDelegate, NSTextViewDelegate, NSToolbar, NSToolbarDelegate,
    NSToolbarFlexibleSpaceItemIdentifier, NSToolbarItem, NSToolbarSidebarTrackingSeparatorItemIdentifier,
    NSToolbarToggleSidebarItemIdentifier, NSUserInterfaceLayoutOrientation, NSView, NSWindow,
    NSWindowDelegate,
};
use objc2_foundation::{NSArray, NSCopying, NSInteger, NSNotification, NSString, NSURL};
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSDragOperation, NSDraggingInfo, NSPasteboardItem, NSPasteboardTypeFileURL, NSPasteboardTypeString, NSPasteboardWriting,
    NSTableViewDropOperation,
};

use nativeui_platform::{NavItem, ToolbarAction};

use crate::util::ns;

// ── Cible d'action générique ────────────────────────────────────────────

type ActionFn = Box<dyn Fn(Option<&AnyObject>)>;

pub struct TargetIvars {
    cb: ActionFn,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = TargetIvars]
    pub struct Target;

    impl Target {
        #[unsafe(method(fire:))]
        fn fire(&self, sender: Option<&AnyObject>) {
            (self.ivars().cb)(sender);
        }
    }

    unsafe impl NSObjectProtocol for Target {}
);

impl Target {
    pub fn new(mtm: MainThreadMarker, cb: impl Fn(Option<&AnyObject>) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TargetIvars { cb: Box::new(cb) });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }

    pub fn action() -> objc2::runtime::Sel {
        sel!(fire:)
    }
}

// ── Délégué de champ de texte ───────────────────────────────────────────

pub struct TextIvars {
    on_change: Box<dyn Fn(String)>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = TextIvars]
    pub struct TextDelegate;

    unsafe impl NSObjectProtocol for TextDelegate {}

    unsafe impl NSControlTextEditingDelegate for TextDelegate {
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, notification: &NSNotification) {
            let obj = notification.object();
            if let Some(field) = obj.and_then(|o| o.downcast::<NSTextField>().ok()) {
                (self.ivars().on_change)(field.stringValue().to_string());
            }
        }
    }

    unsafe impl NSTextFieldDelegate for TextDelegate {}
);

impl TextDelegate {
    pub fn new(mtm: MainThreadMarker, on_change: impl Fn(String) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TextIvars { on_change: Box::new(on_change) });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }
}

// ── Délégué de fenêtre ──────────────────────────────────────────────────

pub struct WindowIvars {
    on_close: Box<dyn Fn()>,
    on_resize: Box<dyn Fn(f64, f64)>,
    on_active: Box<dyn Fn(bool)>,
    /// Fichiers déposés sur la fenêtre (NSWindow transmet le glisser-déposer
    /// à son délégué).
    pub on_files: RefCell<Option<Box<dyn Fn(Vec<std::path::PathBuf>)>>>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = WindowIvars]
    pub struct WindowDelegate;

    unsafe impl NSObjectProtocol for WindowDelegate {}

    unsafe impl NSWindowDelegate for WindowDelegate {
        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, _sender: &NSWindow) -> bool {
            // La couche métier décide (et ferme via `Mutation::Close`).
            (self.ivars().on_close)();
            false
        }

        #[unsafe(method(windowDidResize:))]
        fn window_did_resize(&self, notification: &NSNotification) {
            if let Some(w) = notification.object().and_then(|o| o.downcast::<NSWindow>().ok()) {
                let size = w.frame().size;
                (self.ivars().on_resize)(size.width, size.height);
            }
        }

        #[unsafe(method(windowDidBecomeKey:))]
        fn window_did_become_key(&self, _notification: &NSNotification) {
            (self.ivars().on_active)(true);
        }

        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _notification: &NSNotification) {
            (self.ivars().on_active)(false);
        }
    }

    impl WindowDelegate {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            if self.ivars().on_files.borrow().is_some() && !dropped_paths(info).is_empty() {
                NSDragOperation::Copy
            } else {
                NSDragOperation::None
            }
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            let paths = dropped_paths(info);
            match self.ivars().on_files.borrow().as_ref() {
                Some(f) if !paths.is_empty() => {
                    f(paths);
                    true
                }
                _ => false,
            }
        }
    }
);

impl WindowDelegate {
    pub fn new(
        mtm: MainThreadMarker,
        on_close: impl Fn() + 'static,
        on_resize: impl Fn(f64, f64) + 'static,
        on_active: impl Fn(bool) + 'static,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm)
            .set_ivars(WindowIvars { on_close: Box::new(on_close), on_resize: Box::new(on_resize), on_active: Box::new(on_active), on_files: RefCell::new(None) });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }
}

// ── Source de la barre latérale (source list) ───────────────────────────

pub struct SidebarIvars {
    items: RefCell<Vec<NavItem>>,
    on_select: Box<dyn Fn(String)>,
    pub suppress: Cell<bool>,
    /// Glisser-déposer d'une liste (`Prop::AcceptDrops`).
    pub on_drop: RefCell<Option<Box<dyn Fn(Dropped)>>>,
}

/// Ce qui a été déposé sur une ligne (`None` : le vide).
pub enum Dropped {
    Row { from: usize, to: Option<usize> },
    Files { row: Option<usize>, paths: Vec<std::path::PathBuf> },
}

const ROW_PREFIX: &str = "nativeui-row:";

/// Chemins des fichiers portés par un glisser-déposer.
pub fn dropped_paths(info: &ProtocolObject<dyn NSDraggingInfo>) -> Vec<std::path::PathBuf> {
    let pb = info.draggingPasteboard();
    let mut out = Vec::new();
    if let Some(items) = pb.pasteboardItems() {
        for it in items.iter() {
            // SAFETY: constante du système, toujours définie.
            let Some(s) = it.stringForType(unsafe { NSPasteboardTypeFileURL }) else { continue };
            if let Some(path) = NSURL::URLWithString(&s).and_then(|u| u.path()) {
                out.push(std::path::PathBuf::from(path.to_string()));
            }
        }
    }
    out
}

/// Ligne glissée depuis une liste NativeUI.
fn dragged_row(info: &ProtocolObject<dyn NSDraggingInfo>) -> Option<usize> {
    let pb = info.draggingPasteboard();
    // SAFETY: constante du système, toujours définie.
    let s = pb.stringForType(unsafe { NSPasteboardTypeString })?.to_string();
    s.strip_prefix(ROW_PREFIX)?.parse().ok()
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = SidebarIvars]
    pub struct SidebarSource;

    unsafe impl NSObjectProtocol for SidebarSource {}

    unsafe impl NSControlTextEditingDelegate for SidebarSource {}

    unsafe impl NSTableViewDataSource for SidebarSource {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            self.ivars().items.borrow().len() as NSInteger
        }

        #[unsafe(method_id(tableView:pasteboardWriterForRow:))]
        fn pasteboard_writer(&self, _table: &NSTableView, row: NSInteger) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
            self.row_writer(row)
        }

        #[unsafe(method(tableView:validateDrop:proposedRow:proposedDropOperation:))]
        fn validate_drop(
            &self,
            table: &NSTableView,
            info: &ProtocolObject<dyn NSDraggingInfo>,
            row: NSInteger,
            _op: NSTableViewDropOperation,
        ) -> NSDragOperation {
            if self.ivars().on_drop.borrow().is_none() {
                return NSDragOperation::None;
            }
            // Toujours « sur » une ligne (un dossier), ou sur toute la liste.
            let n = self.ivars().items.borrow().len() as NSInteger;
            let target = if row >= 0 && row < n { row } else { -1 };
            table.setDropRow_dropOperation(target, NSTableViewDropOperation::On);
            if dragged_row(info).is_some() {
                NSDragOperation::Move
            } else if !dropped_paths(info).is_empty() {
                NSDragOperation::Copy
            } else {
                NSDragOperation::None
            }
        }

        #[unsafe(method(tableView:acceptDrop:row:dropOperation:))]
        fn accept_drop(&self, _table: &NSTableView, info: &ProtocolObject<dyn NSDraggingInfo>, row: NSInteger, _op: NSTableViewDropOperation) -> objc2::runtime::Bool {
            objc2::runtime::Bool::new(self.accept_drop_inner(info, row))
        }
    }

    unsafe impl NSTableViewDelegate for SidebarSource {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for_row(
            &self,
            _table: &NSTableView,
            _column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> Option<Retained<NSView>> {
            let item = self.ivars().items.borrow().get(row as usize).cloned();
            item.map(|item| sidebar_cell(self.mtm(), &item))
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_did_change(&self, notification: &NSNotification) {
            if self.ivars().suppress.get() {
                return;
            }
            let Some(table) = notification.object().and_then(|o| o.downcast::<NSTableView>().ok()) else {
                return;
            };
            let row = table.selectedRow();
            if row < 0 {
                return;
            }
            let id = self.ivars().items.borrow().get(row as usize).map(|i| i.id.clone());
            if let Some(id) = id {
                (self.ivars().on_select)(id);
            }
        }
    }
);

impl SidebarSource {
    fn row_writer(&self, row: NSInteger) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
        self.ivars().on_drop.borrow().as_ref()?;
        let item = NSPasteboardItem::new();
        // SAFETY: constante du système, toujours définie.
        item.setString_forType(&ns(&format!("{ROW_PREFIX}{row}")), unsafe { NSPasteboardTypeString });
        Some(ProtocolObject::from_retained(item))
    }

    fn accept_drop_inner(&self, info: &ProtocolObject<dyn NSDraggingInfo>, row: NSInteger) -> bool {
            let to = (row >= 0).then_some(row as usize);
            let what = match dragged_row(info) {
                Some(from) => Dropped::Row { from, to },
                None => {
                    let paths = dropped_paths(info);
                    if paths.is_empty() {
                        return false;
                    }
                    Dropped::Files { row: to, paths }
                }
            };
            match self.ivars().on_drop.borrow().as_ref() {
                Some(f) => {
                    f(what);
                    true
                }
                None => false,
            }
            }

    pub fn new(mtm: MainThreadMarker, on_select: impl Fn(String) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(SidebarIvars {
            items: RefCell::new(Vec::new()),
            on_select: Box::new(on_select),
            suppress: Cell::new(false),
            on_drop: RefCell::new(None),
        });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }

    pub fn set_items(&self, items: Vec<NavItem>) {
        *self.ivars().items.borrow_mut() = items;
    }

    /// Remplace `remove` éléments à partir de `index` par `insert` ; les
    /// identifiants numériques (« indice ») des suivants sont renumérotés.
    /// Renvoie l'index effectif et le nombre d'éléments retirés.
    pub fn splice_items(&self, index: usize, remove: usize, insert: Vec<NavItem>) -> (usize, usize) {
        let mut items = self.ivars().items.borrow_mut();
        let index = index.min(items.len());
        let end = (index + remove).min(items.len());
        let shifted = end - index != insert.len();
        items.splice(index..end, insert);
        if shifted {
            for (n, it) in items.iter_mut().enumerate().skip(index) {
                it.id = n.to_string();
            }
        }
        (index, end - index)
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.ivars().items.borrow().iter().position(|i| i.id == id)
    }

    pub fn len(&self) -> usize {
        self.ivars().items.borrow().len()
    }

    pub fn ivars_suppress(&self, v: bool) {
        self.ivars().suppress.set(v);
    }

    pub fn item_id(&self, i: usize) -> Option<String> {
        self.ivars().items.borrow().get(i).map(|x| x.id.clone())
    }
}

fn sidebar_cell(mtm: MainThreadMarker, item: &NavItem) -> Retained<NSView> {
    let cell = NSTableCellView::new(mtm);
    let row = NSStackView::new(mtm);
    row.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    row.setSpacing(6.0);
    row.setTranslatesAutoresizingMaskIntoConstraints(false);

    if let Some(img) = item.icon.and_then(|i| crate::look::icon_image(i)) {
        let iv = NSImageView::imageViewWithImage(&img, mtm);
        if let Some(c) = item.tint {
            iv.setContentTintColor(Some(&crate::util::color(c)));
        }
        row.addArrangedSubview(&iv);
        // SAFETY: objet du même arbre de vues, sur le thread principal.
        unsafe { cell.setImageView(Some(&iv)) };
    }
    let tf = NSTextField::labelWithString(&ns(&item.title), mtm);
    row.addArrangedSubview(&tf);
    // SAFETY: objet du même arbre de vues, sur le thread principal.
    unsafe { cell.setTextField(Some(&tf)) };
    if let Some(b) = &item.badge {
        let spacer = NSView::new(mtm);
        spacer.setContentHuggingPriority_forOrientation(1.0, objc2_app_kit::NSLayoutConstraintOrientation::Horizontal);
        row.addArrangedSubview(&spacer);
        let bl = NSTextField::labelWithString(&ns(b), mtm);
        bl.setTextColor(Some(&objc2_app_kit::NSColor::secondaryLabelColor()));
        row.addArrangedSubview(&bl);
    }
    cell.addSubview(&row);
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&[
        row.leadingAnchor().constraintEqualToAnchor_constant(&cell.leadingAnchor(), 2.0),
        row.trailingAnchor().constraintEqualToAnchor_constant(&cell.trailingAnchor(), -6.0),
        row.centerYAnchor().constraintEqualToAnchor(&cell.centerYAnchor()),
    ]));
    Retained::into_super(cell)
}

// ── Délégué de barre d'outils ───────────────────────────────────────────

#[derive(Clone)]
pub enum ToolbarEntry {
    ToggleSidebar,
    TrackingSeparator,
    FlexibleSpace,
    Action(ToolbarAction),
    Search(String),
}

impl ToolbarEntry {
    fn identifier(&self) -> Retained<NSString> {
        // SAFETY: constante du système, toujours définie.
        unsafe {
            match self {
                ToolbarEntry::ToggleSidebar => NSToolbarToggleSidebarItemIdentifier.copy(),
                ToolbarEntry::TrackingSeparator => NSToolbarSidebarTrackingSeparatorItemIdentifier.copy(),
                ToolbarEntry::FlexibleSpace => NSToolbarFlexibleSpaceItemIdentifier.copy(),
                ToolbarEntry::Action(a) => ns(&format!("nui.action.{}", a.id)),
                ToolbarEntry::Search(_) => ns("nui.search"),
            }
        }
    }
}

pub struct ToolbarIvars {
    entries: RefCell<Vec<ToolbarEntry>>,
    on_action: Rc<dyn Fn(String)>,
    on_search: Rc<dyn Fn(String)>,
    targets: RefCell<Vec<Retained<Target>>>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = ToolbarIvars]
    pub struct ToolbarDelegate;

    unsafe impl NSObjectProtocol for ToolbarDelegate {}

    unsafe impl NSToolbarDelegate for ToolbarDelegate {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item_for_identifier(
            &self,
            _toolbar: &NSToolbar,
            identifier: &NSString,
            _flag: bool,
        ) -> Option<Retained<NSToolbarItem>> {
            self.make_item(identifier)
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn default_identifiers(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.identifiers()
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed_identifiers(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.identifiers()
        }
    }
);

impl ToolbarDelegate {
    pub fn new(
        mtm: MainThreadMarker,
        on_action: impl Fn(String) + 'static,
        on_search: impl Fn(String) + 'static,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ToolbarIvars {
            entries: RefCell::new(Vec::new()),
            on_action: Rc::new(on_action),
            on_search: Rc::new(on_search),
            targets: RefCell::new(Vec::new()),
        });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }

    pub fn set_entries(&self, entries: Vec<ToolbarEntry>) {
        self.ivars().targets.borrow_mut().clear();
        *self.ivars().entries.borrow_mut() = entries;
    }

    fn make_item(&self, identifier: &NSString) -> Option<Retained<NSToolbarItem>> {
        let entry = self.ivars().entries.borrow().iter().find(|e| &*e.identifier() == identifier).cloned();
        let entry = entry?;
        let mtm = self.mtm();
        match entry {
            ToolbarEntry::Action(a) => {
                let item = NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(mtm), identifier);
                item.setLabel(&ns(&a.title));
                item.setToolTip(Some(&ns(&a.title)));
                if let Some(img) = a.icon.and_then(|i| crate::look::icon_image(i)) {
                    item.setImage(Some(&img));
                }
                item.setBordered(true);
                item.setEnabled(a.enabled);
                let id = a.id.clone();
                let cb = self.ivars().on_action.clone();
                let target = Target::new(mtm, move |_| cb(id.clone()));
                // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
                // référence faible, est gardée avec le contrôle.
                unsafe {
                    item.setTarget(Some(&target));
                    item.setAction(Some(Target::action()));
                }
                self.ivars().targets.borrow_mut().push(target);
                Some(item)
            }
            ToolbarEntry::Search(placeholder) => {
                let item = NSSearchToolbarItem::initWithItemIdentifier(NSSearchToolbarItem::alloc(mtm), identifier);
                let field = item.searchField();
                field.setPlaceholderString(Some(&ns(&placeholder)));
                field.setSendsSearchStringImmediately(true);
                let cb = self.ivars().on_search.clone();
                let target = Target::new(mtm, move |sender| {
                    if let Some(f) = sender.and_then(|s| s.downcast_ref::<NSTextField>()) {
                        cb(f.stringValue().to_string());
                    }
                });
                // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
                // référence faible, est gardée avec le contrôle.
                unsafe {
                    field.setTarget(Some(&target));
                    field.setAction(Some(Target::action()));
                }
                self.ivars().targets.borrow_mut().push(target);
                Some(Retained::into_super(item))
            }
            // Éléments système : AppKit les fournit lui-même.
            _ => None,
        }
    }

    fn identifiers(&self) -> Retained<NSArray<NSString>> {
        let ids: Vec<Retained<NSString>> = self.ivars().entries.borrow().iter().map(|e| e.identifier()).collect();
        NSArray::from_retained_slice(&ids)
    }
}

// ── Vue « retournée » (origine en haut) pour les zones défilantes ───────

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    pub struct FlippedView;

    impl FlippedView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl FlippedView {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }
}

// ── Délégué de texte multiligne ─────────────────────────────────────────

pub struct TextViewIvars {
    on_change: Box<dyn Fn(String)>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = TextViewIvars]
    pub struct TextViewDelegate;

    unsafe impl NSObjectProtocol for TextViewDelegate {}

    unsafe impl NSTextDelegate for TextViewDelegate {
        #[unsafe(method(textDidChange:))]
        fn text_did_change(&self, notification: &NSNotification) {
            if let Some(tv) = notification.object().and_then(|o| o.downcast::<objc2_app_kit::NSTextView>().ok()) {
                (self.ivars().on_change)(tv.string().to_string());
            }
        }
    }

    unsafe impl NSTextViewDelegate for TextViewDelegate {}
);

impl TextViewDelegate {
    pub fn new(mtm: MainThreadMarker, on_change: impl Fn(String) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TextViewIvars { on_change: Box::new(on_change) });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }
}

// ── Délégué de menu contextuel ──────────────────────────────────────────

pub struct MenuDelegateIvars {
    /// Appelé juste avant l'affichage : la couche métier remplit le menu.
    on_open: Box<dyn Fn(&NSMenu)>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = MenuDelegateIvars]
    pub struct MenuDelegate;

    unsafe impl NSObjectProtocol for MenuDelegate {}

    unsafe impl NSMenuDelegate for MenuDelegate {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            menu.removeAllItems();
            (self.ivars().on_open)(menu);
        }
    }
);

impl MenuDelegate {
    pub fn new(mtm: MainThreadMarker, on_open: impl Fn(&NSMenu) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(MenuDelegateIvars { on_open: Box::new(on_open) });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }
}
