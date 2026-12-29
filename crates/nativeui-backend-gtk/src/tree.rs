//! Arborescence sous GNOME : `GtkListBox` en style `boxed-list`, une ligne
//! par nœud visible, indentée, avec le bouton de dépliage des listes
//! arborescentes GTK (`GtkTreeExpander`) ; glisser-déposer par
//! `GtkDragSource` / `GtkDropTarget` (un nœud déposé sur une ligne en
//! devient l'enfant, déposé dans le vide il passe à la racine).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};

use nativeui_platform::{Tone, TreeItem, UiEvent, WidgetId};

pub(crate) type Emit = Rc<dyn Fn(UiEvent)>;

pub(crate) struct TreeState {
    id: WidgetId,
    emit: Emit,
    pub list: gtk::ListBox,
    items: RefCell<Vec<TreeItem>>,
    expanded: RefCell<HashSet<u64>>,
    known: RefCell<HashSet<u64>>,
    rows: RefCell<Vec<u64>>,
    /// Lignes affichées, pour ne reconstruire que celles qui changent.
    shown: RefCell<Vec<RowSig>>,
    selected: Cell<Option<u64>>,
    suppress: Cell<bool>,
}

/// Ce qu'affiche une ligne : deux lignes de même signature sont identiques.
#[derive(Clone, PartialEq)]
struct RowSig {
    item: TreeItem,
    depth: i32,
    has_children: bool,
    open: bool,
}

pub(crate) fn create(id: WidgetId, emit: Emit) -> Rc<TreeState> {
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.add_css_class("nui-tree");
    list.set_selection_mode(gtk::SelectionMode::Single);
    let state = Rc::new(TreeState {
        id,
        emit,
        list: list.clone(),
        items: RefCell::new(Vec::new()),
        expanded: RefCell::new(HashSet::new()),
        known: RefCell::new(HashSet::new()),
        rows: RefCell::new(Vec::new()),
        shown: RefCell::new(Vec::new()),
        selected: Cell::new(None),
        suppress: Cell::new(false),
    });
    let st = Rc::downgrade(&state);
    list.connect_row_selected(move |_, row| {
        let Some(s) = st.upgrade() else { return };
        if s.suppress.get() {
            return;
        }
        let item = row.and_then(|r| s.rows.borrow().get(r.index() as usize).copied());
        s.selected.set(item);
        (s.emit)(UiEvent::TreeSelected(s.id, item));
    });
    let st = Rc::downgrade(&state);
    list.connect_row_activated(move |_, row| {
        let Some(s) = st.upgrade() else { return };
        let item = s.rows.borrow().get(row.index() as usize).copied();
        if let Some(item) = item {
            (s.emit)(UiEvent::TreeActivated(s.id, item));
        }
    });
    // Dépôt dans le vide de la liste : à la racine.
    let drop = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
    let st = Rc::downgrade(&state);
    drop.connect_drop(move |_, v, _, _| {
        let Some(s) = st.upgrade() else { return false };
        let Ok(t) = v.get::<String>() else {
            return false;
        };
        let Ok(item) = t.parse::<u64>() else {
            return false;
        };
        (s.emit)(UiEvent::TreeMoved {
            id: s.id,
            item,
            parent: None,
        });
        true
    });
    list.add_controller(drop);
    state
}

impl TreeState {
    pub fn set_items(self: &Rc<Self>, items: Vec<TreeItem>) {
        {
            let mut exp = self.expanded.borrow_mut();
            let mut known = self.known.borrow_mut();
            for i in &items {
                // L'état initial vient du métier ; ensuite c'est l'utilisateur qui décide.
                if known.insert(i.id) && i.expanded {
                    exp.insert(i.id);
                }
            }
        }
        *self.items.borrow_mut() = items;
        self.rebuild();
    }

    pub fn select(&self, item: Option<u64>) {
        self.selected.set(item);
        self.suppress.set(true);
        match item.and_then(|i| self.rows.borrow().iter().position(|r| *r == i)) {
            Some(i) => self
                .list
                .select_row(self.list.row_at_index(i as i32).as_ref()),
            None => self.list.unselect_all(),
        }
        self.suppress.set(false);
    }

    /// Met les lignes à jour : seules celles entre le préfixe et le suffixe
    /// communs avec l'affichage précédent sont recréées (déplier un nœud
    /// insère ses enfants sans toucher au reste).
    fn rebuild(self: &Rc<Self>) {
        let items = self.items.borrow().clone();
        let ids: HashSet<u64> = items.iter().map(|i| i.id).collect();
        let mut children: HashMap<Option<u64>, Vec<&TreeItem>> = HashMap::new();
        for i in &items {
            let p = i.parent.filter(|p| ids.contains(p));
            children.entry(p).or_default().push(i);
        }
        let mut sigs = Vec::new();
        self.add_level(&children, None, 0, &mut sigs);
        let Some(d) = nativeui_platform::Splice::between(&self.shown.borrow(), &sigs) else {
            return;
        };
        self.suppress.set(true);
        for _ in 0..d.remove {
            match self.list.row_at_index(d.index as i32) {
                Some(r) => self.list.remove(&r),
                None => break,
            }
        }
        for (k, sig) in sigs[d.insert.clone()].iter().enumerate() {
            self.list.insert(
                &self.row(&sig.item, sig.depth, sig.has_children, sig.open),
                (d.index + k) as i32,
            );
        }
        *self.rows.borrow_mut() = sigs.iter().map(|s| s.item.id).collect();
        *self.shown.borrow_mut() = sigs;
        self.suppress.set(false);
        let sel = self.selected.get();
        self.select(sel);
    }

    fn add_level(
        &self,
        children: &HashMap<Option<u64>, Vec<&TreeItem>>,
        parent: Option<u64>,
        depth: i32,
        rows: &mut Vec<RowSig>,
    ) {
        let Some(list) = children.get(&parent) else {
            return;
        };
        for item in list {
            let has_children = children.get(&Some(item.id)).is_some_and(|c| !c.is_empty());
            let open = self.expanded.borrow().contains(&item.id);
            rows.push(RowSig {
                item: (*item).clone(),
                depth,
                has_children,
                open,
            });
            if has_children && open {
                self.add_level(children, Some(item.id), depth + 1, rows);
            }
        }
    }

    fn row(
        self: &Rc<Self>,
        item: &TreeItem,
        depth: i32,
        has_children: bool,
        open: bool,
    ) -> gtk::ListBoxRow {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        b.set_margin_start(6 + depth * 20);
        b.set_margin_end(10);
        b.set_margin_top(6);
        b.set_margin_bottom(6);
        if has_children {
            let t = gtk::Button::from_icon_name(if open {
                "pan-down-symbolic"
            } else {
                "pan-end-symbolic"
            });
            t.add_css_class("flat");
            t.add_css_class("circular");
            t.set_valign(gtk::Align::Center);
            let (st, iid) = (Rc::downgrade(self), item.id);
            t.connect_clicked(move |_| {
                let Some(s) = st.upgrade() else { return };
                let now = {
                    let mut e = s.expanded.borrow_mut();
                    if !e.remove(&iid) {
                        e.insert(iid);
                        true
                    } else {
                        false
                    }
                };
                (s.emit)(UiEvent::TreeExpanded {
                    id: s.id,
                    item: iid,
                    expanded: now,
                });
                let s2 = s.clone();
                glib::idle_add_local_once(move || s2.rebuild());
            });
            b.append(&t);
        } else {
            let pad = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            pad.set_size_request(34, -1);
            b.append(&pad);
        }
        if let Some(icon) = item.icon {
            let i = gtk::Image::from_icon_name(&crate::system::icon_name(icon));
            i.add_css_class("dim-label");
            b.append(&i);
        }
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
        texts.set_hexpand(true);
        texts.set_valign(gtk::Align::Center);
        let t = gtk::Label::new(Some(&item.title));
        t.set_xalign(0.0);
        t.set_ellipsize(gtk::pango::EllipsizeMode::End);
        texts.append(&t);
        if let Some(s) = &item.subtitle {
            let l = gtk::Label::new(Some(s));
            l.set_xalign(0.0);
            l.add_css_class("dim-label");
            l.add_css_class("caption");
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            texts.append(&l);
        }
        b.append(&texts);
        if let Some((text, tone)) = &item.badge {
            let l = gtk::Label::new(Some(text));
            l.add_css_class("nui-badge");
            l.add_css_class(match tone {
                Tone::Neutral => "nui-tone-neutral",
                Tone::Accent => "nui-tone-accent",
                Tone::Success => "nui-tone-success",
                Tone::Warning => "nui-tone-warning",
                Tone::Error => "nui-tone-error",
                Tone::Dim => "nui-tone-dim",
                _ => "nui-tone-neutral",
            });
            l.set_valign(gtk::Align::Center);
            b.append(&l);
        }
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&b));
        if item.draggable {
            let src = gtk::DragSource::new();
            src.set_actions(gdk::DragAction::MOVE);
            let id = item.id;
            src.connect_prepare(move |_, _, _| {
                Some(gdk::ContentProvider::for_value(&id.to_string().to_value()))
            });
            let title = item.title.clone();
            src.connect_drag_begin(move |s, _| {
                let l = gtk::Label::new(Some(&title));
                s.set_icon(Some(&gtk::WidgetPaintable::new(Some(&l))), 0, 0);
            });
            row.add_controller(src);
        }
        if item.drop_target {
            let drop = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
            let (st, target) = (Rc::downgrade(self), item.id);
            let r2 = row.clone();
            drop.connect_enter(move |_, _, _| {
                r2.add_css_class("nui-drop");
                gdk::DragAction::MOVE
            });
            let r2 = row.clone();
            drop.connect_leave(move |_| r2.remove_css_class("nui-drop"));
            let r2 = row.clone();
            drop.connect_drop(move |_, v, _, _| {
                r2.remove_css_class("nui-drop");
                let Some(s) = st.upgrade() else { return false };
                let Ok(t) = v.get::<String>() else {
                    return false;
                };
                let Ok(item) = t.parse::<u64>() else {
                    return false;
                };
                if item == target {
                    return false;
                }
                (s.emit)(UiEvent::TreeMoved {
                    id: s.id,
                    item,
                    parent: Some(target),
                });
                true
            });
            row.add_controller(drop);
        }
        row
    }
}
