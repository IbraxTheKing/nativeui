//! Listes : virtualisation, recyclage, mises à jour incrémentales
//! (fiche d'évolution, phase 2, § 4).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Mutation, Prop, UiEvent, WidgetKind};

fn app() -> (Application, Rc<RecordingBackend>) {
    let b = RecordingBackend::new(presets::linux_gtk());
    (Application::with_backend("test.listes", b.clone()), b)
}

fn created(log: &[Mutation]) -> usize {
    log.iter()
        .filter(|m| {
            matches!(
                m,
                Mutation::Create {
                    kind: WidgetKind::Label,
                    ..
                }
            )
        })
        .count()
}

fn destroyed(log: &[Mutation]) -> usize {
    log.iter()
        .filter(|m| matches!(m, Mutation::Destroy { .. }))
        .count()
}

struct Fixture {
    b: Rc<RecordingBackend>,
    _app: Application,
    model: ListModel<String>,
    list: VirtualListView<String, Label>,
    binds: Rc<Cell<usize>>,
}

/// 100 000 lignes de 20 px, partie visible de 200 px.
fn fixture() -> Fixture {
    let (app, b) = app();
    let model = ListModel::from_vec((0..100_000).map(|i| format!("ligne {i}")).collect());
    let binds = Rc::new(Cell::new(0));
    let n = binds.clone();
    let list = VirtualListView::new(
        &model,
        20,
        || Label::new(""),
        move |l: &Label, item: &String, row| {
            n.set(n.get() + 1);
            l.set_text(if row.selected {
                format!("[{item}]")
            } else {
                item.clone()
            });
        },
    );
    list.set_overscan(2);
    b.fire(UiEvent::ViewportChanged {
        id: list.widget_id(),
        offset: 0.0,
        height: 200.0,
    });
    Fixture {
        b,
        _app: app,
        model,
        list,
        binds,
    }
}

#[test]
fn only_visible_rows_have_widgets() {
    let f = fixture();
    // 200 px / 20 px = 10 lignes visibles (+1 partielle) + 2 × 2 préchargées.
    assert_eq!(
        f.list.active_rows(),
        15,
        "{} lignes actives",
        f.list.active_rows()
    );
    assert_eq!(f.list.bound_range(), 0..15);
}

#[test]
fn scrolling_recycles_rows() {
    let f = fixture();
    f.b.take_log();
    let rows = f.list.active_rows();
    f.b.fire(UiEvent::ViewportChanged {
        id: f.list.widget_id(),
        offset: 50_000.0 * 20.0,
        height: 200.0,
    });
    let log = f.b.take_log();
    assert_eq!(created(&log), 0, "aucune ligne créée au défilement");
    assert_eq!(destroyed(&log), 0, "aucune ligne détruite au défilement");
    assert_eq!(f.list.active_rows(), rows);
    assert_eq!(f.list.bound_range(), 49_998..50_013);
    // Les espaces gardent la hauteur totale : 100 000 × 20 px.
    let spacer: i32 = log
        .iter()
        .filter_map(|m| match m {
            Mutation::Set {
                prop: Prop::MinSize { width: -1, height },
                ..
            } if *height > 20 => Some(*height),
            _ => None,
        })
        .sum();
    assert_eq!(spacer + 15 * 20, 2_000_000);
}

#[test]
fn nothing_is_built_before_the_viewport_is_known() {
    let (_app, b) = app();
    let model = ListModel::from_vec((0..1000).collect::<Vec<i32>>());
    let list = VirtualListView::new(
        &model,
        20,
        || Label::new(""),
        |l: &Label, v: &i32, _| l.set_text(v.to_string()),
    );
    assert_eq!(list.active_rows(), 0);
    b.fire(UiEvent::ViewportChanged {
        id: list.widget_id(),
        offset: 0.0,
        height: 100.0,
    });
    assert_eq!(list.bound_range(), 0..22);
    // La fenêtre rétrécit fortement : la réserve est libérée.
    b.fire(UiEvent::ViewportChanged {
        id: list.widget_id(),
        offset: 0.0,
        height: 20.0,
    });
    assert!(list.active_rows() <= 36);
}

#[test]
fn model_changes_only_touch_visible_rows() {
    let f = fixture();
    f.b.take_log();
    f.binds.set(0);
    // Modification hors écran : rien à relier.
    f.model.set(90_000, "autre".into());
    assert_eq!(f.binds.get(), 0);
    // Modification à l'écran : une seule ligne reliée.
    f.model.set(3, "trois".into());
    assert_eq!(f.binds.get(), 1);
    // Reset : seules les lignes visibles sont reliées, aucune n'est recréée.
    f.binds.set(0);
    f.model
        .replace_all((0..200_000).map(|i| format!("nouvelle {i}")).collect());
    assert!(f.binds.get() <= f.list.active_rows());
    let log = f.b.take_log();
    assert_eq!(created(&log) + destroyed(&log), 0);
}

#[test]
fn selection_follows_insertions_and_removals() {
    let f = fixture();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    f.list
        .selection_changed()
        .connect(move |i| s.borrow_mut().push(*i));
    f.list.set_selected(Some(5));
    f.model.insert_many(0, vec!["a".into(), "b".into()]);
    assert_eq!(f.list.selected(), Some(7));
    f.model.remove_range(0..1);
    assert_eq!(f.list.selected(), Some(6));
    f.model.remove(6);
    assert_eq!(f.list.selected(), None);
    assert_eq!(*seen.borrow(), vec![Some(5), Some(7), Some(6), None]);
}

#[test]
fn selection_survives_reset_with_key() {
    let f = fixture();
    f.list.set_key(|s: &String| {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.hash(&mut h);
        h.finish()
    });
    f.list.set_selected(Some(42));
    let mut items = f.model.to_vec();
    items.reverse();
    f.model.replace_all(items);
    assert_eq!(f.list.selected(), Some(100_000 - 1 - 42));
}

#[test]
fn list_view_with_binder_reuses_rows_on_reset() {
    let (_app, b) = app();
    let model = ListModel::from_vec(vec![1, 2, 3]);
    let list = ListView::with_binder(
        &model,
        || Label::new(""),
        |l: &Label, v: &i32| l.set_text(v.to_string()),
    );
    let _ = list.widget_id();
    b.take_log();
    model.replace_all(vec![10, 20, 30, 40]);
    let log = b.take_log();
    assert_eq!(created(&log), 1, "une seule ligne ajoutée");
    assert_eq!(destroyed(&log), 0);
    model.set(0, 11);
    let log = b.take_log();
    assert_eq!(
        created(&log) + destroyed(&log),
        0,
        "modification sans recréation"
    );
}

// ── ListWidget natif : mises à jour incrémentales ──────────────────────

fn item(t: &str) -> ListItem {
    ListItem {
        title: t.into(),
        ..Default::default()
    }
}

fn items(ts: &[&str]) -> Vec<ListItem> {
    ts.iter().map(|t| item(t)).collect()
}

fn list_props(log: &[Mutation]) -> Vec<Prop> {
    log.iter()
        .filter_map(|m| match m {
            Mutation::Set {
                prop: p @ (Prop::ListItems(_) | Prop::ListItemsSplice { .. }),
                ..
            } => Some(p.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn list_widget_sends_only_the_difference() {
    let (_app, b) = app();
    let l = ListWidget::new();
    l.set_items(items(&["a", "b", "c", "d"]));
    assert!(
        matches!(&list_props(&b.take_log())[..], [Prop::ListItems(v)] if v.len() == 4),
        "première liste envoyée entière"
    );

    l.set_items(items(&["a", "b", "c", "d"]));
    assert!(
        list_props(&b.take_log()).is_empty(),
        "liste identique : rien n'est envoyé"
    );

    l.set_items(items(&["a", "x", "c", "d"]));
    assert_eq!(
        list_props(&b.take_log()),
        vec![Prop::ListItemsSplice {
            index: 1,
            remove: 1,
            insert: items(&["x"])
        }]
    );

    l.set_items(items(&["a", "x", "y", "z", "c", "d"]));
    assert_eq!(
        list_props(&b.take_log()),
        vec![Prop::ListItemsSplice {
            index: 2,
            remove: 0,
            insert: items(&["y", "z"])
        }]
    );

    l.remove_items(0..1);
    assert_eq!(
        list_props(&b.take_log()),
        vec![Prop::ListItemsSplice {
            index: 0,
            remove: 1,
            insert: vec![]
        }]
    );
    l.insert_items(99, items(&["e"]));
    assert_eq!(
        list_props(&b.take_log()),
        vec![Prop::ListItemsSplice {
            index: 5,
            remove: 0,
            insert: items(&["e"])
        }]
    );
    l.set_item(0, item("x"));
    assert!(
        list_props(&b.take_log()).is_empty(),
        "ligne identique : rien n'est envoyé"
    );
    l.set_item(0, item("X"));
    assert_eq!(
        list_props(&b.take_log()),
        vec![Prop::ListItemsSplice {
            index: 0,
            remove: 1,
            insert: items(&["X"])
        }]
    );
    assert_eq!(l.items(), items(&["X", "y", "z", "c", "d", "e"]));

    l.set_items(items(&["p", "q"]));
    assert!(
        matches!(&list_props(&b.take_log())[..], [Prop::ListItems(v)] if v.len() == 2),
        "tout remplacé : liste entière"
    );
    l.set_items(vec![]);
    assert!(matches!(&list_props(&b.take_log())[..], [Prop::ListItems(v)] if v.is_empty()));
}

#[test]
fn list_widget_falls_back_to_full_list_without_capability() {
    let mut caps = presets::linux_gtk();
    caps.features
        .remove(&nativeui_platform::Capability::IncrementalLists);
    let b = RecordingBackend::new(caps);
    let _app = Application::with_backend("test.listes.sans", b.clone());
    let l = ListWidget::new();
    l.set_items(items(&["a", "b"]));
    b.take_log();
    l.set_items(items(&["a", "c"]));
    assert!(matches!(&list_props(&b.take_log())[..], [Prop::ListItems(v)] if v.len() == 2));
}

#[test]
fn tree_view_skips_identical_items() {
    let (_app, b) = app();
    let t = TreeView::new();
    let node = |id, parent| TreeItem {
        id,
        parent,
        title: format!("n{id}"),
        subtitle: None,
        icon: None,
        badge: None,
        expanded: false,
        draggable: false,
        drop_target: false,
    };
    t.set_items(vec![node(1, None), node(2, Some(1))]);
    b.take_log();
    t.set_items(vec![node(1, None), node(2, Some(1))]);
    assert!(!b.take_log().iter().any(|m| matches!(
        m,
        Mutation::Set {
            prop: Prop::TreeItems(_),
            ..
        }
    )));
    t.set_items(vec![node(1, None)]);
    assert!(b.take_log().iter().any(|m| matches!(
        m,
        Mutation::Set {
            prop: Prop::TreeItems(_),
            ..
        }
    )));
}
