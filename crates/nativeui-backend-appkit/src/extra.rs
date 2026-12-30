//! Widgets de saisie et de sélection côté AppKit : NSTextView, NSImageView,
//! NSPopUpButton, NSSegmentedControl, NSTableView (style inset).

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{sel, AllocAnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBitmapImageRep, NSDeviceRGBColorSpace, NSImage, NSImageScaling, NSImageView, NSPopUpButton,
    NSScrollView, NSSegmentSwitchTracking, NSSegmentedControl, NSTableColumn, NSTableColumnResizingOptions,
    NSTableView, NSTableViewColumnAutoresizingStyle, NSTableViewStyle, NSTextView, NSView,
};
use objc2_foundation::{NSIndexSet, NSRange, NSSize};

use nativeui_platform::{ImageData, ListItem, NavItem, UiEvent, WidgetId};

use crate::classes::{SidebarSource, Target, TextViewDelegate};
use crate::util::ns;

pub(crate) type Emit = std::rc::Rc<dyn Fn(UiEvent)>;

/// Widget créé + objets à garder en vie + vue interne.
pub(crate) struct Built {
    pub view: Retained<NSView>,
    pub inner: Option<Retained<NSView>>,
    pub retain: Vec<Retained<objc2::runtime::NSObject>>,
    pub source: Option<Retained<SidebarSource>>,
}

pub(crate) fn text_edit(mtm: MainThreadMarker, id: WidgetId, emit: Emit) -> Built {
    let scroll = NSTextView::scrollableTextView(mtm);
    let tv = scroll.documentView().and_then(|d| d.downcast::<NSTextView>().ok()).expect("NSTextView");
    let d = TextViewDelegate::new(mtm, move |s| emit(UiEvent::TextChanged(id, s)));
    tv.setDelegate(Some(ProtocolObject::from_ref(&*d)));
    tv.setRichText(false);
    scroll.setBorderType(objc2_app_kit::NSBorderType::BezelBorder);
    Built {
        view: Retained::into_super(scroll),
        inner: Some(Retained::into_super(Retained::into_super(tv))),
        retain: vec![Retained::into_super(d)],
        source: None,
    }
}

pub(crate) fn image(mtm: MainThreadMarker) -> Built {
    let iv = NSImageView::new(mtm);
    iv.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    Built { view: Retained::into_super(Retained::into_super(iv)), inner: None, retain: vec![], source: None }
}

fn index_target(mtm: MainThreadMarker, id: WidgetId, emit: Emit) -> Retained<Target> {
    Target::new(mtm, move |sender: Option<&AnyObject>| {
        let i = if let Some(p) = sender.and_then(|s| s.downcast_ref::<NSPopUpButton>()) {
            p.indexOfSelectedItem()
        } else if let Some(s) = sender.and_then(|s| s.downcast_ref::<NSSegmentedControl>()) {
            s.selectedSegment()
        } else {
            -1
        };
        emit(UiEvent::SelectionChanged(id, (i >= 0).then_some(i as usize)));
    })
}

pub(crate) fn combo(mtm: MainThreadMarker, id: WidgetId, emit: Emit) -> Built {
    let p = NSPopUpButton::new(mtm);
    let t = index_target(mtm, id, emit);
    // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
    // référence faible, est gardée avec le contrôle.
    unsafe {
        p.setTarget(Some(&t));
        p.setAction(Some(sel!(fire:)));
    }
    Built {
        view: Retained::into_super(Retained::into_super(Retained::into_super(p))),
        inner: None,
        retain: vec![Retained::into_super(t)],
        source: None,
    }
}

pub(crate) fn segmented(mtm: MainThreadMarker, id: WidgetId, emit: Emit) -> Built {
    let s = NSSegmentedControl::new(mtm);
    s.setTrackingMode(NSSegmentSwitchTracking::SelectOne);
    let t = index_target(mtm, id, emit);
    // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
    // référence faible, est gardée avec le contrôle.
    unsafe {
        s.setTarget(Some(&t));
        s.setAction(Some(sel!(fire:)));
    }
    Built {
        view: Retained::into_super(Retained::into_super(s)),
        inner: None,
        retain: vec![Retained::into_super(t)],
        source: None,
    }
}

pub(crate) fn item_list(mtm: MainThreadMarker, id: WidgetId, emit: Emit) -> Built {
    let src = SidebarSource::new(mtm, move |row| emit(UiEvent::SelectionChanged(id, row.parse().ok())));
    let table = NSTableView::new(mtm);
    let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &ns("items"));
    column.setResizingMask(NSTableColumnResizingOptions::AutoresizingMask);
    table.addTableColumn(&column);
    table.setColumnAutoresizingStyle(NSTableViewColumnAutoresizingStyle::UniformColumnAutoresizingStyle);
    table.setHeaderView(None);
    table.setStyle(NSTableViewStyle::Inset);
    table.setRowHeight(26.0);
    // SAFETY: référence faible vers un objet du bon type, gardé avec la vue.
    unsafe {
        table.setDataSource(Some(ProtocolObject::from_ref(&*src)));
        table.setDelegate(Some(ProtocolObject::from_ref(&*src)));
    }
    // Menu contextuel (clic droit, Contrôle-clic) : rempli à l'ouverture
    // par la couche métier (`crate::context_menu_opening`).
    let menu = objc2_app_kit::NSMenu::new(mtm);
    let t = table.clone();
    let delegate = crate::classes::MenuDelegate::new(mtm, move |menu| {
        let row = t.clickedRow();
        let p = t.window().map(|w| t.convertPoint_fromView(w.mouseLocationOutsideOfEventStream(), None)).unwrap_or_default();
        crate::context_menu_opening(id, menu, (row >= 0).then_some(row as usize), p.x as f32, p.y as f32);
    });
    menu.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // SAFETY: objet du même arbre de vues, sur le thread principal.
    unsafe { table.setMenu(Some(&menu)) };
    let scroll = NSScrollView::new(mtm);
    scroll.setDocumentView(Some(&table));
    scroll.setHasVerticalScroller(true);
    scroll.setDrawsBackground(false);
    Built {
        view: Retained::into_super(scroll),
        inner: Some(Retained::into_super(Retained::into_super(table))),
        retain: vec![Retained::into_super(delegate)],
        source: Some(src),
    }
}

pub(crate) fn set_items(view: &NSView, items: &[String]) {
    if let Some(p) = view.downcast_ref::<NSPopUpButton>() {
        p.removeAllItems();
        for t in items {
            p.addItemWithTitle(&ns(t));
        }
    } else if let Some(s) = view.downcast_ref::<NSSegmentedControl>() {
        s.setSegmentCount(items.len() as isize);
        for (i, t) in items.iter().enumerate() {
            s.setLabel_forSegment(&ns(t), i as isize);
        }
    }
}

fn nav_item(i: usize, it: &ListItem) -> NavItem {
    NavItem {
        id: i.to_string(),
        title: format!("{}{}", "    ".repeat(it.indent as usize), it.title),
        icon: it.icon,
        badge: it.subtitle.clone(),
        tint: it.tint,
        subtitle: None,
        avatar: None,
        menu: None,
    }
}

/// `Prop::ListItemsSplice` : le tableau ne recharge que les lignes retirées
/// ou insérées (`removeRows`/`insertRows`), l'index sélectionné est conservé.
pub(crate) fn splice_list_items(table: &NSView, src: &SidebarSource, index: usize, remove: usize, insert: &[ListItem]) {
    let nav: Vec<NavItem> = insert.iter().enumerate().map(|(k, it)| nav_item(index + k, it)).collect();
    src.ivars_suppress(true);
    let (index, removed) = src.splice_items(index, remove, nav);
    if let Some(t) = table.downcast_ref::<NSTableView>() {
        let sel = t.selectedRow();
        let none = objc2_app_kit::NSTableViewAnimationOptions::empty();
        if removed > 0 {
            t.removeRowsAtIndexes_withAnimation(&NSIndexSet::indexSetWithIndexesInRange(NSRange::new(index, removed)), none);
        }
        if !insert.is_empty() {
            t.insertRowsAtIndexes_withAnimation(&NSIndexSet::indexSetWithIndexesInRange(NSRange::new(index, insert.len())), none);
        }
        let len = t.numberOfRows();
        if sel >= 0 && sel < len {
            if t.selectedRow() != sel {
                t.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(sel as usize), false);
            }
        } else if t.selectedRow() >= 0 {
            t.deselectRow(t.selectedRow());
        }
    }
    src.ivars_suppress(false);
}

pub(crate) fn set_list_items(table: &NSView, src: &SidebarSource, items: &[ListItem]) {
    let nav: Vec<NavItem> = items.iter().enumerate().map(|(i, it)| nav_item(i, it)).collect();
    src.ivars_suppress(true);
    src.set_items(nav);
    if let Some(t) = table.downcast_ref::<NSTableView>() {
        let sel = t.selectedRow();
        t.reloadData();
        if sel >= 0 && (sel as usize) < items.len() {
            t.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(sel as usize), false);
        }
    }
    src.ivars_suppress(false);
}

pub(crate) fn set_selected(view: &NSView, inner: Option<&NSView>, src: Option<&SidebarSource>, index: Option<usize>) {
    let i = index.map(|i| i as isize).unwrap_or(-1);
    if let Some(p) = view.downcast_ref::<NSPopUpButton>() {
        p.selectItemAtIndex(i);
    } else if let Some(s) = view.downcast_ref::<NSSegmentedControl>() {
        s.setSelectedSegment(i);
    } else if let (Some(t), Some(src)) = (inner.and_then(|v| v.downcast_ref::<NSTableView>()), src) {
        src.ivars_suppress(true);
        match index {
            Some(i) => t.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(i), false),
            // SAFETY: un émetteur absent est permis.
            None => unsafe { t.deselectAll(None) },
        }
        src.ivars_suppress(false);
    }
}

pub(crate) fn set_image(mtm: MainThreadMarker, view: &NSView, img: Option<&ImageData>) {
    let Some(iv) = view.downcast_ref::<NSImageView>() else { return };
    let Some(img) = img else {
        iv.setImage(None);
        return;
    };
    let (w, h) = (img.width as isize, img.height as isize);
    // SAFETY: plan nul : AppKit alloue lui-même `h` lignes de `w * 4` octets.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            w,
            h,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            w * 4,
            32,
        )
    };
    let Some(rep) = rep else { return };
    let dst = rep.bitmapData();
    if !dst.is_null() {
        let n = (w * h * 4) as usize;
        // SAFETY: `dst` compte `w * h * 4` octets (ci-dessus), `n` ; la copie
        // s'arrête aussi à la fin de la source, qui est un autre bloc.
        unsafe { std::ptr::copy_nonoverlapping(img.rgba.as_ptr(), dst, n.min(img.rgba.len())) };
    }
    let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(w as f64 / 2.0, h as f64 / 2.0));
    image.addRepresentation(&rep);
    let _ = mtm;
    iv.setImage(Some(&image));
}

pub(crate) fn set_text_view(inner: &NSView, text: &str) {
    if let Some(tv) = inner.downcast_ref::<NSTextView>() {
        if tv.string().to_string() != text {
            tv.setString(&ns(text));
        }
    }
}

pub(crate) fn set_monospace(inner: &NSView) {
    if let Some(tv) = inner.downcast_ref::<NSTextView>() {
        // SAFETY: constante du système, toujours définie.
        let f = objc2_app_kit::NSFont::monospacedSystemFontOfSize_weight(12.0, unsafe { objc2_app_kit::NSFontWeightRegular });
        tv.setFont(Some(&f));
    }
}

/// Retour à la ligne d'un `NSTextView` ; sans retour, défilement horizontal.
pub(crate) fn set_text_wrap(scroll: &objc2_app_kit::NSScrollView, tv: &NSTextView, wrap: bool) {
    scroll.setHasHorizontalScroller(!wrap);
    tv.setHorizontallyResizable(!wrap);
    // SAFETY: objet du même arbre de vues, sur le thread principal.
    if let Some(tc) = unsafe { tv.textContainer() } {
        tc.setWidthTracksTextView(wrap);
        if !wrap {
            tc.setContainerSize(objc2_foundation::NSSize::new(f64::MAX, f64::MAX));
        }
    }
    if !wrap {
        tv.setMaxSize(objc2_foundation::NSSize::new(f64::MAX, f64::MAX));
        tv.setAutoresizingMask(objc2_app_kit::NSAutoresizingMaskOptions::ViewWidthSizable | objc2_app_kit::NSAutoresizingMaskOptions::ViewHeightSizable);
    }
}
