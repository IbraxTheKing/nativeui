//! Widgets d'atelier (IDE, éditeurs) : volets scindés (`GtkPaned`) et
//! onglets de documents (`AdwTabBar` + `AdwTabView`, comme GNOME Text
//! Editor et Builder).
//!
//! Comme ailleurs, les changements programmatiques passent sous `suppress`
//! et n'émettent aucun événement.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use nativeui_platform::{Orientation, SplitPane, TabItem, UiEvent, WidgetId};

use crate::extra::Emit;

/// État d'un `Splitter` : volet gardé et dernière taille connue.
pub(crate) struct SplitState {
    pub keep: Cell<SplitPane>,
    pub size: Cell<i32>,
    horizontal: bool,
    /// Vrai pendant la mise en place initiale : les positions que GTK
    /// choisit alors ne sont pas des déplacements de l'utilisateur.
    placing: Cell<bool>,
}

impl SplitState {
    /// Taille du volet gardé d'après la position de la poignée.
    fn kept_size(&self, p: &gtk::Paned) -> i32 {
        match self.keep.get() {
            SplitPane::Start => p.position(),
            SplitPane::End => {
                let total = if self.horizontal {
                    p.width()
                } else {
                    p.height()
                };
                (total - p.position()).max(0)
            }
        }
    }
}

pub(crate) fn splitter(
    o: Orientation,
    id: WidgetId,
    emit: Emit,
    suppress: Rc<Cell<bool>>,
) -> (gtk::Widget, Rc<SplitState>) {
    let horizontal = o == Orientation::Horizontal;
    let p = gtk::Paned::new(if horizontal {
        gtk::Orientation::Horizontal
    } else {
        gtk::Orientation::Vertical
    });
    p.set_wide_handle(false);
    p.set_shrink_start_child(false);
    p.set_shrink_end_child(false);
    let state = Rc::new(SplitState {
        keep: Cell::new(SplitPane::Start),
        size: Cell::new(-1),
        horizontal,
        placing: Cell::new(false),
    });
    apply_keep(&p, SplitPane::Start);
    let st = state.clone();
    p.connect_position_notify(move |p| {
        if suppress.get() || st.placing.get() || !p.is_mapped() {
            return;
        }
        let size = st.kept_size(p);
        if size != st.size.get() {
            st.size.set(size);
            emit(UiEvent::SplitMoved(id, size));
        }
    });
    (p.upcast(), state)
}

fn apply_keep(p: &gtk::Paned, keep: SplitPane) {
    p.set_resize_start_child(keep == SplitPane::End);
    p.set_resize_end_child(keep == SplitPane::Start);
}

pub(crate) fn set_keep(w: &gtk::Widget, state: &SplitState, keep: SplitPane) {
    state.keep.set(keep);
    if let Some(p) = w.downcast_ref::<gtk::Paned>() {
        apply_keep(p, keep);
    }
}

/// Place la poignée. La position d'un volet gardé en fin dépend de la
/// taille du `Paned`, et les `Paned` imbriqués reçoivent d'abord des tailles
/// provisoires : on replace la poignée à chaque rendu tant que la taille
/// totale change, puis on laisse la main à l'utilisateur.
pub(crate) fn set_position(
    w: &gtk::Widget,
    state: &Rc<SplitState>,
    size: i32,
    suppress: &Rc<Cell<bool>>,
) {
    let Some(p) = w.downcast_ref::<gtk::Paned>() else {
        return;
    };
    state.size.set(size);
    let place = {
        let (state, suppress) = (state.clone(), suppress.clone());
        move |p: &gtk::Paned, total: i32| {
            let pos = match state.keep.get() {
                SplitPane::Start => state.size.get(),
                SplitPane::End if total > 0 => total - state.size.get(),
                SplitPane::End => return,
            };
            suppress.set(true);
            p.set_position(pos.max(0));
            suppress.set(false);
        }
    };
    let total_of = {
        let horizontal = state.horizontal;
        move |p: &gtk::Paned| if horizontal { p.width() } else { p.height() }
    };
    place(p, total_of(p));
    if state.placing.replace(true) {
        return; // une mise en place est déjà en cours : elle lira la nouvelle taille
    }
    let (state, last, stable) = (state.clone(), Cell::new(-1), Cell::new(0));
    p.add_tick_callback(move |p, _| {
        let total = total_of(p);
        if total != last.get() {
            last.set(total);
            stable.set(0);
            place(p, total);
        } else {
            stable.set(stable.get() + 1);
        }
        if stable.get() > 8 && total > 0 && p.is_mapped() {
            state.placing.set(false);
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

pub(crate) fn insert_split(w: &gtk::Widget, child: &gtk::Widget, index: usize) {
    if let Some(p) = w.downcast_ref::<gtk::Paned>() {
        if index == 0 || p.start_child().is_none() {
            p.set_start_child(Some(child));
        } else {
            p.set_end_child(Some(child));
        }
    }
}

pub(crate) fn remove_split(w: &gtk::Widget, child: &gtk::Widget) {
    if let Some(p) = w.downcast_ref::<gtk::Paned>() {
        if p.start_child().as_ref() == Some(child) {
            p.set_start_child(gtk::Widget::NONE);
        } else if p.end_child().as_ref() == Some(child) {
            p.set_end_child(gtk::Widget::NONE);
        }
    }
}

// ── Onglets ─────────────────────────────────────────────────────────────

/// (boîte extérieure, `AdwTabView` interne).
pub(crate) fn tab_view(
    id: WidgetId,
    emit: Emit,
    suppress: Rc<Cell<bool>>,
) -> (gtk::Widget, gtk::Widget) {
    let view = adw::TabView::new();
    // Ctrl(+Maj)+Début/Fin restent aux éditeurs (début/fin du document) ;
    // Ctrl+PgPréc/PgSuiv et Alt+chiffre changent toujours d'onglet.
    view.remove_shortcuts(
        adw::TabViewShortcuts::CONTROL_HOME
            | adw::TabViewShortcuts::CONTROL_END
            | adw::TabViewShortcuts::CONTROL_SHIFT_HOME
            | adw::TabViewShortcuts::CONTROL_SHIFT_END,
    );
    view.set_vexpand(true);
    let bar = adw::TabBar::new();
    bar.set_view(Some(&view));
    bar.set_autohide(false);
    // Onglets à leur largeur naturelle, comme dans un IDE (pas étirés).
    bar.set_expand_tabs(false);
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    outer.append(&bar);
    outer.append(&view);

    let (e, s) = (emit.clone(), suppress.clone());
    view.connect_selected_page_notify(move |v| {
        if s.get() {
            return;
        }
        if let Some(p) = v.selected_page() {
            e(UiEvent::SelectionChanged(
                id,
                Some(v.page_position(&p).max(0) as usize),
            ));
        }
    });
    // La couche métier décide de la fermeture (document modifié…) : on
    // refuse ici et elle retire l'onglet elle-même.
    view.connect_close_page(move |v, page| {
        if suppress.get() {
            v.close_page_finish(page, true);
        } else {
            v.close_page_finish(page, false);
            emit(UiEvent::TabCloseRequested(
                id,
                v.page_position(page).max(0) as usize,
            ));
        }
        glib::Propagation::Stop
    });
    (outer.upcast(), view.upcast())
}

fn as_tab_view(inner: Option<&gtk::Widget>) -> Option<&adw::TabView> {
    inner.and_then(|i| i.downcast_ref::<adw::TabView>())
}

pub(crate) fn insert_tab(
    inner: Option<&gtk::Widget>,
    child: &gtk::Widget,
    index: usize,
    suppress: &Cell<bool>,
) {
    if let Some(v) = as_tab_view(inner) {
        suppress.set(true);
        let i = (index as i32).min(v.n_pages());
        v.insert(child, i);
        suppress.set(false);
    }
}

pub(crate) fn remove_tab(inner: Option<&gtk::Widget>, child: &gtk::Widget, suppress: &Cell<bool>) {
    if let Some(v) = as_tab_view(inner) {
        let page = v.page(child);
        suppress.set(true);
        v.close_page(&page);
        suppress.set(false);
    }
}

pub(crate) fn set_tabs(inner: Option<&gtk::Widget>, tabs: &[TabItem]) {
    let Some(v) = as_tab_view(inner) else { return };
    for (i, t) in tabs.iter().enumerate() {
        if i as i32 >= v.n_pages() {
            break;
        }
        let page = v.nth_page(i as i32);
        // Convention GNOME Text Editor : point devant le titre d'un document
        // modifié.
        let title = if t.modified {
            format!("• {}", t.title)
        } else {
            t.title.clone()
        };
        page.set_title(&title);
        page.set_tooltip(t.tooltip.as_deref().unwrap_or(""));
        page.set_icon(
            t.icon
                .map(|i| gio::ThemedIcon::new(&crate::system::icon_name(i)))
                .as_ref(),
        );
    }
}

pub(crate) fn select_tab(inner: Option<&gtk::Widget>, index: usize, suppress: &Cell<bool>) {
    if let Some(v) = as_tab_view(inner) {
        if (index as i32) < v.n_pages() {
            suppress.set(true);
            v.set_selected_page(&v.nth_page(index as i32));
            suppress.set(false);
        }
    }
}
