//! Widgets de saisie et de sélection : TextEdit, Image, ComboBox,
//! Segmented (boutons liés GNOME), ItemList (`GtkListBox`).
//!
//! Les modifications programmatiques passent sous `suppress` : elles
//! n'émettent pas d'événement (pas de ré-entrance dans la couche métier).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};

use nativeui_platform::{Color, ImageData, ListItem, UiEvent, WidgetId, WidgetKind};

pub(crate) type Emit = Rc<dyn Fn(UiEvent)>;

/// Crée le widget ; renvoie (widget extérieur, widget interne éventuel).
pub(crate) fn create(
    kind: WidgetKind,
    id: WidgetId,
    emit: Emit,
    suppress: Rc<Cell<bool>>,
) -> Option<(gtk::Widget, Option<gtk::Widget>)> {
    Some(match kind {
        WidgetKind::TextEdit => {
            let tv = gtk::TextView::new();
            tv.set_wrap_mode(gtk::WrapMode::WordChar);
            tv.set_top_margin(8);
            tv.set_bottom_margin(8);
            tv.set_left_margin(8);
            tv.set_right_margin(8);
            let (e, s) = (emit, suppress);
            tv.buffer().connect_changed(move |b| {
                if !s.get() {
                    e(UiEvent::TextChanged(
                        id,
                        b.text(&b.start_iter(), &b.end_iter(), false).to_string(),
                    ));
                }
            });
            let scroll = gtk::ScrolledWindow::new();
            scroll.set_child(Some(&tv));
            scroll.set_min_content_height(80);
            scroll.add_css_class("card");
            (scroll.upcast(), Some(tv.upcast()))
        }
        WidgetKind::Image => {
            let p = gtk::Picture::new();
            p.set_can_shrink(true);
            p.set_content_fit(gtk::ContentFit::Contain);
            (p.upcast(), None)
        }
        WidgetKind::ComboBox => {
            let d = gtk::DropDown::from_strings(&[]);
            d.set_valign(gtk::Align::Center);
            let (e, s) = (emit, suppress);
            d.connect_selected_notify(move |d| {
                if !s.get() {
                    let i = d.selected();
                    e(UiEvent::SelectionChanged(
                        id,
                        (i != gtk::INVALID_LIST_POSITION).then_some(i as usize),
                    ));
                }
            });
            (d.upcast(), None)
        }
        WidgetKind::Segmented => {
            // Convention GNOME : boutons à bascule liés.
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            b.add_css_class("linked");
            b.set_halign(gtk::Align::Center);
            b.set_valign(gtk::Align::Center);
            (b.upcast(), None)
        }
        WidgetKind::ItemList => {
            let l = gtk::ListBox::new();
            l.add_css_class("navigation-sidebar");
            crate::system::list_context(&l, id, emit.clone());
            let (e, s) = (emit, suppress);
            l.connect_row_selected(move |_, row| {
                if !s.get() {
                    e(UiEvent::SelectionChanged(
                        id,
                        row.map(|r| r.index() as usize),
                    ));
                }
            });
            (l.upcast(), None)
        }
        _ => return None,
    })
}

pub(crate) fn set_text_edit(inner: &gtk::Widget, text: &str, suppress: &Cell<bool>) {
    if let Some(tv) = inner.downcast_ref::<gtk::TextView>() {
        let b = tv.buffer();
        if b.text(&b.start_iter(), &b.end_iter(), false) != text {
            suppress.set(true);
            b.set_text(text);
            suppress.set(false);
        }
    }
}

pub(crate) fn set_items(
    kind: WidgetKind,
    w: &gtk::Widget,
    items: &[String],
    id: WidgetId,
    emit: Emit,
    suppress: Rc<Cell<bool>>,
) {
    suppress.set(true);
    match kind {
        WidgetKind::ComboBox => {
            if let Some(d) = w.downcast_ref::<gtk::DropDown>() {
                let refs: Vec<&str> = items.iter().map(String::as_str).collect();
                d.set_model(Some(&gtk::StringList::new(&refs)));
            }
        }
        WidgetKind::Segmented => {
            if let Some(b) = w.downcast_ref::<gtk::Box>() {
                while let Some(c) = b.first_child() {
                    b.remove(&c);
                }
                let mut first: Option<gtk::ToggleButton> = None;
                for (i, label) in items.iter().enumerate() {
                    let t = gtk::ToggleButton::with_label(label);
                    if let Some(f) = &first {
                        t.set_group(Some(f));
                    } else {
                        first = Some(t.clone());
                    }
                    let (e, s) = (emit.clone(), suppress.clone());
                    t.connect_toggled(move |t| {
                        if t.is_active() && !s.get() {
                            e(UiEvent::SelectionChanged(id, Some(i)));
                        }
                    });
                    b.append(&t);
                }
            }
        }
        _ => {}
    }
    suppress.set(false);
}

thread_local! {
    static TINTS: RefCell<(Option<gtk::CssProvider>, HashSet<Color>, String)> = RefCell::new((None, HashSet::new(), String::new()));
}

/// Classe CSS qui colore une icône symbolique (une règle par couleur).
fn tint_class(c: Color) -> String {
    let name = format!("nui-tint-{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a);
    TINTS.with(|t| {
        let mut t = t.borrow_mut();
        if t.1.insert(c) {
            t.2.push_str(&format!(
                ".{name} {{ color: rgba({}, {}, {}, {:.3}); }}\n",
                c.r,
                c.g,
                c.b,
                c.a as f32 / 255.0
            ));
            if t.0.is_none() {
                let p = gtk::CssProvider::new();
                if let Some(d) = gdk::Display::default() {
                    gtk::style_context_add_provider_for_display(
                        &d,
                        &p,
                        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 3,
                    );
                }
                t.0 = Some(p);
            }
            let css = t.2.clone();
            if let Some(p) = &t.0 {
                p.load_from_string(&css);
            }
        }
    });
    name
}

pub(crate) fn set_list_items(w: &gtk::Widget, items: &[ListItem], suppress: &Cell<bool>) {
    let Some(l) = w.downcast_ref::<gtk::ListBox>() else {
        return;
    };
    let selected = l.selected_row().map(|r| r.index());
    suppress.set(true);
    while let Some(r) = l.row_at_index(0) {
        l.remove(&r);
    }
    for it in items {
        l.append(&list_row(it));
    }
    if let Some(i) = selected {
        l.select_row(l.row_at_index(i).as_ref());
    }
    suppress.set(false);
}

/// `Prop::ListItemsSplice` : seules les lignes retirées ou insérées sont
/// touchées ; l'index sélectionné est conservé.
pub(crate) fn splice_list_items(
    w: &gtk::Widget,
    index: usize,
    remove: usize,
    insert: &[ListItem],
    suppress: &Cell<bool>,
) {
    let Some(l) = w.downcast_ref::<gtk::ListBox>() else {
        return;
    };
    let selected = l.selected_row().map(|r| r.index());
    suppress.set(true);
    for _ in 0..remove {
        match l.row_at_index(index as i32) {
            Some(r) => l.remove(&r),
            None => break,
        }
    }
    for (k, it) in insert.iter().enumerate() {
        l.insert(&list_row(it), (index + k) as i32);
    }
    let now = l.selected_row().map(|r| r.index());
    if now != selected {
        match selected.and_then(|i| l.row_at_index(i)) {
            Some(r) => l.select_row(Some(&r)),
            None => l.unselect_all(),
        }
    }
    suppress.set(false);
}

fn list_row(it: &ListItem) -> gtk::ListBoxRow {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    b.set_margin_start(it.indent as i32 * 18);
    if let Some(icon) = it.icon {
        let img = gtk::Image::from_icon_name(&crate::system::icon_name(icon));
        if let Some(c) = it.tint {
            img.add_css_class(&tint_class(c));
        }
        b.append(&img);
    }
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    col.set_valign(gtk::Align::Center);
    let t = gtk::Label::new(Some(&it.title));
    t.set_ellipsize(gtk::pango::EllipsizeMode::End);
    t.set_xalign(0.0);
    col.append(&t);
    if let Some(s) = &it.subtitle {
        let sl = gtk::Label::new(Some(s));
        sl.set_xalign(0.0);
        sl.add_css_class("caption");
        sl.add_css_class("dim-label");
        col.append(&sl);
    }
    b.append(&col);
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&b));
    row
}

pub(crate) fn set_selected(
    kind: WidgetKind,
    w: &gtk::Widget,
    index: Option<usize>,
    suppress: &Cell<bool>,
) {
    suppress.set(true);
    match kind {
        WidgetKind::ComboBox => {
            if let Some(d) = w.downcast_ref::<gtk::DropDown>() {
                d.set_selected(
                    index
                        .map(|i| i as u32)
                        .unwrap_or(gtk::INVALID_LIST_POSITION),
                );
            }
        }
        WidgetKind::Segmented => {
            let mut c = w.first_child();
            let mut n = 0;
            while let Some(child) = c {
                if let Some(t) = child.downcast_ref::<gtk::ToggleButton>() {
                    t.set_active(Some(n) == index);
                }
                n += 1;
                c = child.next_sibling();
            }
        }
        WidgetKind::ItemList => {
            if let Some(l) = w.downcast_ref::<gtk::ListBox>() {
                match index {
                    Some(i) => l.select_row(l.row_at_index(i as i32).as_ref()),
                    None => l.unselect_all(),
                }
            }
        }
        _ => {}
    }
    suppress.set(false);
}

pub(crate) fn set_image(w: &gtk::Widget, img: Option<&ImageData>) {
    let Some(p) = w.downcast_ref::<gtk::Picture>() else {
        return;
    };
    match img {
        Some(i) => {
            let bytes = glib::Bytes::from(&i.rgba[..]);
            let tex = gdk::MemoryTexture::new(
                i.width as i32,
                i.height as i32,
                gdk::MemoryFormat::R8g8b8a8,
                &bytes,
                i.width as usize * 4,
            );
            p.set_paintable(Some(&tex));
        }
        None => p.set_paintable(gdk::Paintable::NONE),
    }
}
