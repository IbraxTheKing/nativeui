//! Arborescence virtualisée : dépliage paresseux, état retenu, sélection
//! (fiche d'évolution, phase 2, § 4).

use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::UiEvent;

type Path = Vec<u32>;

fn key(p: &Path) -> u64 {
    let mut h = DefaultHasher::new();
    p.hash(&mut h);
    h.finish()
}

struct Fixture {
    b: Rc<RecordingBackend>,
    _app: Application,
    tree: VirtualTreeView<Path, Label>,
    /// Nombre d'appels à `children` (chargement paresseux).
    loads: Rc<Cell<usize>>,
    binds: Rc<Cell<usize>>,
    /// Enfants par nœud de profondeur < 3 (modifiable par les tests).
    fanout: Rc<Cell<u32>>,
}

/// 10 000 racines ; chaque nœud de profondeur < 3 a `fanout` enfants.
fn fixture() -> Fixture {
    let b = RecordingBackend::new(presets::linux_gtk());
    let app = Application::with_backend("test.arbres", b.clone());
    let loads = Rc::new(Cell::new(0));
    let binds = Rc::new(Cell::new(0));
    let fanout = Rc::new(Cell::new(5));
    let (l, n, f) = (loads.clone(), binds.clone(), fanout.clone());
    let tree = VirtualTreeView::new(
        20,
        key,
        |p: &Path| p.len() < 3,
        move |parent: Option<&Path>| {
            l.set(l.get() + 1);
            match parent {
                None => (0..10_000).map(|i| vec![i]).collect(),
                Some(p) => (0..f.get())
                    .map(|i| p.iter().copied().chain([i]).collect())
                    .collect(),
            }
        },
        || Label::new(""),
        move |w: &Label, p: &Path, st| {
            n.set(n.get() + 1);
            let chevron = if !st.has_children {
                " "
            } else if st.expanded {
                "v"
            } else {
                ">"
            };
            w.set_text(format!("{}{chevron} {p:?}", "  ".repeat(st.depth)));
        },
    );
    tree.set_overscan(2);
    b.fire(UiEvent::ViewportChanged {
        id: tree.widget_id(),
        offset: 0.0,
        height: 200.0,
    });
    Fixture {
        b,
        _app: app,
        tree,
        loads,
        binds,
        fanout,
    }
}

fn paths(t: &VirtualTreeView<Path, Label>, range: std::ops::Range<usize>) -> Vec<(Path, usize)> {
    range
        .filter_map(|i| t.row(i))
        .map(|r| (r.item, r.depth))
        .collect()
}

#[test]
fn roots_only_and_only_visible_rows_bound() {
    let f = fixture();
    assert_eq!(f.tree.rows().len(), 10_000);
    assert_eq!(f.loads.get(), 1, "seules les racines sont chargées");
    assert_eq!(f.tree.list().active_rows(), 15);
    assert!(f.binds.get() <= 15, "{} liaisons", f.binds.get());
}

#[test]
fn expand_loads_children_lazily_and_inserts_after_parent() {
    let f = fixture();
    let changes = Rc::new(RefCell::new(Vec::new()));
    let c = changes.clone();
    f.tree
        .rows()
        .changed()
        .connect(move |ch| c.borrow_mut().push(format!("{ch:?}")));
    f.binds.set(0);
    f.tree.expand(1);
    assert_eq!(f.loads.get(), 2);
    assert_eq!(f.tree.rows().len(), 10_005);
    assert_eq!(
        paths(&f.tree, 1..4),
        vec![(vec![1], 0), (vec![1, 0], 1), (vec![1, 1], 1)]
    );
    assert_eq!(f.tree.row(6).unwrap().item, vec![1, 4]);
    assert_eq!(f.tree.row(7).unwrap().item, vec![2]);
    assert!(f.tree.row(1).unwrap().expanded);
    // Une mise à jour de la ligne parente + une seule insertion.
    assert_eq!(changes.borrow().len(), 2, "{:?}", changes.borrow());
    // Ligne parente mise à jour (1) + lignes visibles décalées (15), rien de plus.
    assert!(
        f.binds.get() <= 16,
        "seules les lignes visibles sont reliées : {}",
        f.binds.get()
    );
}

#[test]
fn collapse_removes_whole_subtree_in_one_change() {
    let f = fixture();
    f.tree.expand(0);
    f.tree.expand(1); // [0,0]
    assert_eq!(f.tree.rows().len(), 10_010);
    let changes = Rc::new(Cell::new(0));
    let c = changes.clone();
    f.tree.rows().changed().connect(move |_| c.set(c.get() + 1));
    f.tree.collapse(0);
    assert_eq!(f.tree.rows().len(), 10_000);
    assert_eq!(changes.get(), 2, "un retrait + une mise à jour");
    assert_eq!(f.tree.row(1).unwrap().item, vec![1]);
}

#[test]
fn expanded_state_survives_parent_collapse_and_reload() {
    let f = fixture();
    f.tree.expand(0);
    f.tree.expand(2); // [0,1]
    f.tree.collapse(0);
    assert!(f.tree.is_expanded(key(&vec![0, 1])));
    f.tree.expand(0);
    assert_eq!(
        f.tree.rows().len(),
        10_010,
        "[0,1] redéplié avec son parent"
    );
    assert_eq!(
        paths(&f.tree, 2..4),
        vec![(vec![0, 1], 1), (vec![0, 1, 0], 2)]
    );
    f.tree.reload();
    assert_eq!(f.tree.rows().len(), 10_010, "reload garde l'état déplié");
    assert!(f.tree.row(0).unwrap().expanded);
}

#[test]
fn leaves_cannot_be_expanded() {
    let f = fixture();
    f.tree.expand(0);
    f.tree.expand(1);
    let leaf = f.tree.position(key(&vec![0, 0, 0])).unwrap();
    assert!(!f.tree.row(leaf).unwrap().has_children);
    let before = f.tree.rows().len();
    f.tree.toggle(leaf);
    assert_eq!(f.tree.rows().len(), before);
}

#[test]
fn selection_follows_item_across_expand_and_collapse() {
    let f = fixture();
    f.tree.set_selected(Some(3)); // [3]
    f.tree.expand(0);
    assert_eq!(f.tree.selected(), Some(8));
    assert_eq!(f.tree.selected_item(), Some(vec![3]));
    f.tree.collapse(0);
    assert_eq!(f.tree.selected_item(), Some(vec![3]));
    f.tree.reload();
    assert_eq!(
        f.tree.selected_item(),
        Some(vec![3]),
        "sélection retrouvée par clé"
    );
}

#[test]
fn refresh_children_reloads_only_that_subtree() {
    let f = fixture();
    f.tree.expand(0);
    f.tree.expand(6); // [1]
    assert_eq!(f.tree.rows().len(), 10_010);
    f.fanout.set(2);
    let pos = f.tree.position(key(&vec![1])).unwrap();
    f.tree.refresh_children(pos);
    assert_eq!(f.tree.rows().len(), 10_007, "seul [1] a été rechargé");
    assert_eq!(
        paths(&f.tree, pos..pos + 4),
        vec![(vec![1], 0), (vec![1, 0], 1), (vec![1, 1], 1), (vec![2], 0)]
    );
}

#[test]
fn expanded_changed_signal() {
    let f = fixture();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    f.tree
        .expanded_changed()
        .connect(move |&(i, open)| s.borrow_mut().push((i, open)));
    f.tree.toggle(4);
    f.tree.toggle(4);
    assert_eq!(*seen.borrow(), vec![(4, true), (4, false)]);
    drop(f.b);
}
