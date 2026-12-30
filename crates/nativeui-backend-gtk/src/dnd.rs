//! Glisser-déposer (`GtkDropTarget`, `GtkDragSource`) et défilement qui suit
//! la fin d'une `GtkScrolledWindow`.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};
use nativeui_platform::{UiEvent, WidgetId};

type Emit = Rc<dyn Fn(UiEvent)>;

/// Préfixe du texte porté par une ligne glissée dans une liste.
const ROW_PREFIX: &str = "nativeui-row:";

/// Fichiers que l'utilisateur emporte en glissant `w` vers une autre
/// application ; vide : plus rien.
pub(crate) fn offer(w: &gtk::Widget, files: Vec<std::path::PathBuf>) {
    const NAME: &str = "nativeui-fichiers";
    let old = w.observe_controllers().iter::<glib::Object>().flatten().filter_map(|c| c.downcast::<gtk::DragSource>().ok()).find(|c| c.name().as_deref() == Some(NAME));
    if let Some(c) = old {
        w.remove_controller(&c);
    }
    if files.is_empty() {
        return;
    }
    let files: Vec<gtk::gio::File> = files.iter().map(gtk::gio::File::for_path).collect();
    let source = gtk::DragSource::new();
    source.set_name(Some(NAME));
    source.set_actions(gdk::DragAction::COPY);
    source.set_content(Some(&gdk::ContentProvider::for_value(&gdk::FileList::from_array(&files).to_value())));
    w.add_controller(source);
}

/// Fichiers du système déposés sur `w` (fenêtre, canvas) ; sur une
/// `GtkListBox`, ligne visée, et lignes glissables d'une ligne à l'autre.
pub(crate) fn install(w: &gtk::Widget, id: WidgetId, emit: Emit) {
    let list = w.downcast_ref::<gtk::ListBox>().cloned();
    let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY | gdk::DragAction::MOVE);
    let mut types = vec![gdk::FileList::static_type()];
    if list.is_some() {
        types.push(glib::Type::STRING);
    }
    target.set_types(&types);
    target.set_preload(true);
    if let Some(l) = &list {
        let lw = l.downgrade();
        target.connect_motion(move |_, _, y| {
            if let Some(l) = lw.upgrade() {
                match l.row_at_y(y as i32) {
                    Some(r) => l.drag_highlight_row(&r),
                    None => l.drag_unhighlight_row(),
                }
            }
            gdk::DragAction::MOVE
        });
        let lw = l.downgrade();
        target.connect_leave(move |_| {
            if let Some(l) = lw.upgrade() {
                l.drag_unhighlight_row();
            }
        });
    }
    let lw = list.as_ref().map(|l| l.downgrade());
    target.connect_drop(move |_, value, _, y| {
        let list = lw.as_ref().and_then(|w| w.upgrade());
        if let Some(l) = &list {
            l.drag_unhighlight_row();
        }
        let row = list.as_ref().and_then(|l| l.row_at_y(y as i32)).map(|r| r.index() as usize);
        if let Ok(files) = value.get::<gdk::FileList>() {
            let paths: Vec<_> = files.files().iter().filter_map(|f| f.path()).collect();
            if paths.is_empty() {
                return false;
            }
            emit(UiEvent::FilesDropped { id, row, paths });
            return true;
        }
        if let Ok(text) = value.get::<String>() {
            if let Some(from) = parse_row(&text, id) {
                if Some(from) != row {
                    emit(UiEvent::RowDropped { id, from, to: row });
                }
                return true;
            }
        }
        false
    });
    w.add_controller(target);

    if let Some(l) = list {
        let source = gtk::DragSource::new();
        source.set_actions(gdk::DragAction::MOVE);
        let lw = l.downgrade();
        source.connect_prepare(move |src, _, y| {
            let l = lw.upgrade()?;
            let row = l.row_at_y(y as i32)?;
            let paintable = gtk::WidgetPaintable::new(Some(&row));
            src.set_icon(Some(&paintable), 12, 12);
            Some(gdk::ContentProvider::for_value(&format!("{ROW_PREFIX}{}:{}", id.0, row.index()).to_value()))
        });
        l.add_controller(source);
    }
}

/// Indice de la ligne glissée, si elle vient de la liste `id`.
fn parse_row(text: &str, id: WidgetId) -> Option<usize> {
    let rest = text.strip_prefix(ROW_PREFIX)?;
    let (list, row) = rest.split_once(':')?;
    (list.parse::<u64>().ok()? == id.0).then(|| row.parse().ok()).flatten()
}

/// La zone défilante reste en bas quand son contenu grandit, sauf si
/// l'utilisateur est remonté.
pub(crate) fn follow_end(s: &gtk::ScrolledWindow) {
    let adj = s.vadjustment();
    let at_end = Rc::new(Cell::new(true));
    let flag = at_end.clone();
    adj.connect_value_changed(move |a| {
        flag.set(a.value() + a.page_size() >= a.upper() - 4.0);
    });
    adj.connect_changed(move |a| {
        if at_end.get() {
            a.set_value(a.upper() - a.page_size());
        }
    });
}

/// Signale la partie visible (`UiEvent::ViewportChanged`) quand le
/// décalage ou la hauteur visible changent.
pub(crate) fn report_viewport(s: &gtk::ScrolledWindow, id: WidgetId, emit: Rc<dyn Fn(UiEvent)>) {
    let adj = s.vadjustment();
    let last = Rc::new(Cell::new((f64::NAN, f64::NAN)));
    let send = move |a: &gtk::Adjustment| {
        let now = (a.value(), a.page_size());
        if now != last.get() && now.1 > 0.0 {
            last.set(now);
            emit(UiEvent::ViewportChanged { id, offset: now.0, height: now.1 });
        }
    };
    let s2 = send.clone();
    adj.connect_value_changed(move |a| s2(a));
    adj.connect_changed(move |a| send(a));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_payload_belongs_to_its_list() {
        assert_eq!(parse_row("nativeui-row:7:3", WidgetId(7)), Some(3));
        assert_eq!(parse_row("nativeui-row:8:3", WidgetId(7)), None);
        assert_eq!(parse_row("autre", WidgetId(7)), None);
    }
}

/// Fait défiler jusqu'à `y`. Si le contenu n'est pas encore assez haut
/// (pas encore mis en page), la position est retenue et appliquée dès que
/// l'ajustement le permet : un `ScrollOffset` envoyé juste après la
/// création n'est pas perdu.
pub(crate) fn scroll_to(adj: &gtk::Adjustment, y: f64) {
    use std::cell::Cell;
    use std::rc::Rc;
    const KEY: &str = "nui-pending-scroll";
    let max = |a: &gtk::Adjustment| (a.upper() - a.page_size()).max(a.lower());
    // SAFETY : la donnée est toujours du même type, posée et lue ici seulement.
    let pending: Rc<Cell<Option<f64>>> = unsafe {
        match adj.data::<Rc<Cell<Option<f64>>>>(KEY) {
            Some(p) => p.as_ref().clone(),
            None => {
                let p: Rc<Cell<Option<f64>>> = Rc::default();
                adj.set_data(KEY, p.clone());
                let p2 = p.clone();
                adj.connect_changed(move |a| {
                    if let Some(want) = p2.get() {
                        a.set_value(want.clamp(a.lower(), max(a)));
                        if want <= max(a) {
                            p2.set(None);
                        }
                    }
                });
                p
            }
        }
    };
    adj.set_value(y.clamp(adj.lower(), max(adj)));
    pending.set((y > max(adj)).then_some(y));
}
