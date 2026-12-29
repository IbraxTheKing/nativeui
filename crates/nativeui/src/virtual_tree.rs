//! Arborescence virtualisée pour les grands arbres (fiche d'évolution, § 4).
//!
//! [`VirtualTreeView`] aplatit l'arbre en une liste des **lignes visibles**
//! `(élément, profondeur, déplié)` affichée par une [`VirtualListView`] :
//!
//! - seules les lignes à l'écran ont un widget, recyclé au défilement ;
//! - les enfants sont **chargés à la demande**, au premier dépliage
//!   (`children`) ;
//! - déplier un nœud insère ses descendants visibles juste après lui
//!   (`ListModel::insert_many`), le replier les retire
//!   (`ListModel::remove_range`) : un seul changement de modèle, et seules
//!   les lignes visibles sont reliées ;
//! - l'état déplié est retenu par clé : il survit à un repli du parent et à
//!   [`VirtualTreeView::reload`].
//!
//! ```ignore
//! let tree = VirtualTreeView::new(
//!     24,
//!     |p: &PathBuf| hash(p),                        // clé stable
//!     |p| p.is_dir(),                               // a des enfants ?
//!     |parent| list_dir(parent.unwrap_or(&root)),   // enfants (racines si None)
//!     || HBoxLayout::new(),                         // ligne vide
//!     |row, path, state| { /* indentation state.depth, chevron state.expanded */ },
//! );
//! tree.row_activated().connect(move |&i| tree.toggle(i));
//! ```

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use nativeui_core::{ListModel, Signal};
use nativeui_platform::WidgetId;

use crate::virtual_list::{RowState, VirtualListView};
use crate::widget::Widget;

/// Ligne visible de l'arbre aplati.
#[derive(Clone, Debug)]
pub struct TreeRow<T> {
    /// Élément.
    pub item: T,
    /// 0 pour les racines.
    pub depth: usize,
    /// Déplié ?
    pub expanded: bool,
    /// A-t-il des enfants ?
    pub has_children: bool,
}

/// État d'une ligne au moment où le délégué la remplit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct TreeRowState {
    /// Position dans la liste des lignes visibles.
    pub index: usize,
    /// Profondeur, 0 pour une racine.
    pub depth: usize,
    /// Déplié ?
    pub expanded: bool,
    /// A-t-il des enfants ?
    pub has_children: bool,
    /// Sélectionné ?
    pub selected: bool,
}

type Key<T> = Rc<dyn Fn(&T) -> u64>;
type HasChildren<T> = Rc<dyn Fn(&T) -> bool>;
type Children<T> = Rc<dyn Fn(Option<&T>) -> Vec<T>>;

struct Inner<T: Clone + 'static> {
    rows: ListModel<TreeRow<T>>,
    key: Key<T>,
    has_children: HasChildren<T>,
    children: Children<T>,
    expanded: RefCell<HashSet<u64>>,
    expanded_changed: Signal<(usize, bool)>,
}

/// Arborescence virtualisée ; voir `docs/architecture/canaux-et-listes.md`.
pub struct VirtualTreeView<T: Clone + 'static, W: Widget + Clone + 'static> {
    list: VirtualListView<TreeRow<T>, W>,
    inner: Rc<Inner<T>>,
}

impl<T: Clone + 'static, W: Widget + Clone + 'static> Clone for VirtualTreeView<T, W> {
    fn clone(&self) -> Self {
        Self {
            list: self.list.clone(),
            inner: self.inner.clone(),
        }
    }
}

impl<T: Clone + 'static, W: Widget + Clone + 'static> VirtualTreeView<T, W> {
    /// - `row_height` : hauteur uniforme d'une ligne (pixels logiques) ;
    /// - `key` : identifiant stable d'un élément (état déplié, sélection) ;
    /// - `has_children` : l'élément peut-il être déplié (sans charger ses enfants) ;
    /// - `children` : enfants d'un élément, ou racines pour `None` ;
    /// - `create` / `bind` : délégué en deux temps, comme [`VirtualListView`].
    pub fn new(
        row_height: i32,
        key: impl Fn(&T) -> u64 + 'static,
        has_children: impl Fn(&T) -> bool + 'static,
        children: impl Fn(Option<&T>) -> Vec<T> + 'static,
        create: impl Fn() -> W + 'static,
        bind: impl Fn(&W, &T, TreeRowState) + 'static,
    ) -> Self {
        let key: Key<T> = Rc::new(key);
        let rows = ListModel::new();
        let list = VirtualListView::new(
            &rows,
            row_height,
            create,
            move |w: &W, row: &TreeRow<T>, st: RowState| {
                bind(
                    w,
                    &row.item,
                    TreeRowState {
                        index: st.index,
                        depth: row.depth,
                        expanded: row.expanded,
                        has_children: row.has_children,
                        selected: st.selected,
                    },
                )
            },
        );
        let k = key.clone();
        list.set_key(move |row| k(&row.item));
        let inner = Rc::new(Inner {
            rows,
            key,
            has_children: Rc::new(has_children),
            children: Rc::new(children),
            expanded: RefCell::new(HashSet::new()),
            expanded_changed: Signal::new(),
        });
        let tree = Self { list, inner };
        tree.reload();
        tree
    }

    /// Recharge l'arbre depuis les racines en gardant les nœuds dépliés et
    /// la sélection (un seul `Reset`, seules les lignes visibles sont reliées).
    pub fn reload(&self) {
        let roots = (self.inner.children)(None);
        let mut out = Vec::new();
        self.flatten(roots, 0, &mut out);
        self.inner.rows.replace_all(out);
    }

    /// Lignes visibles (modèle aplati).
    pub fn rows(&self) -> ListModel<TreeRow<T>> {
        self.inner.rows.clone()
    }

    /// Ligne affichée à cet index.
    pub fn row(&self, index: usize) -> Option<TreeRow<T>> {
        self.inner.rows.get(index)
    }

    /// Index de la ligne visible de l'élément de clé `key`.
    pub fn position(&self, key: u64) -> Option<usize> {
        let k = self.inner.key.clone();
        self.inner.rows.position(|r| k(&r.item) == key)
    }

    /// Le nœud de cette clé est-il déplié ?
    pub fn is_expanded(&self, key: u64) -> bool {
        self.inner.expanded.borrow().contains(&key)
    }

    /// Déplie la ligne `index` : ses enfants sont chargés et insérés juste
    /// après elle, avec les descendants déjà dépliés.
    pub fn expand(&self, index: usize) {
        let Some(row) = self.inner.rows.get(index) else {
            return;
        };
        if row.expanded || !row.has_children {
            return;
        }
        self.inner
            .expanded
            .borrow_mut()
            .insert((self.inner.key)(&row.item));
        let kids = (self.inner.children)(Some(&row.item));
        let mut out = Vec::new();
        self.flatten(kids, row.depth + 1, &mut out);
        self.inner.rows.update(index, |r| r.expanded = true);
        self.inner.rows.insert_many(index + 1, out);
        self.inner.expanded_changed.emit(&(index, true));
    }

    /// Replie la ligne `index` : ses descendants visibles sont retirés en
    /// un seul changement. L'état déplié des descendants est retenu.
    pub fn collapse(&self, index: usize) {
        let Some(row) = self.inner.rows.get(index) else {
            return;
        };
        if !row.expanded {
            return;
        }
        self.inner
            .expanded
            .borrow_mut()
            .remove(&(self.inner.key)(&row.item));
        let end = self.subtree_end(index, row.depth);
        self.inner.rows.remove_range(index + 1..end);
        self.inner.rows.update(index, |r| r.expanded = false);
        self.inner.expanded_changed.emit(&(index, false));
    }

    /// Déplie ou replie la ligne `index`.
    pub fn toggle(&self, index: usize) {
        match self.inner.rows.get(index) {
            Some(r) if r.expanded => self.collapse(index),
            Some(_) => self.expand(index),
            None => {}
        }
    }

    /// Recharge les enfants de la ligne `index` (dossier modifié sur le
    /// disque…), sans toucher au reste de l'arbre.
    pub fn refresh_children(&self, index: usize) {
        let Some(row) = self.inner.rows.get(index) else {
            return;
        };
        let has = (self.inner.has_children)(&row.item);
        if row.expanded {
            let end = self.subtree_end(index, row.depth);
            self.inner.rows.remove_range(index + 1..end);
            if has {
                let kids = (self.inner.children)(Some(&row.item));
                let mut out = Vec::new();
                self.flatten(kids, row.depth + 1, &mut out);
                self.inner.rows.insert_many(index + 1, out);
            }
        }
        if has != row.has_children || (row.expanded && !has) {
            self.inner.rows.update(index, |r| {
                r.has_children = has;
                r.expanded = r.expanded && has;
            });
        }
    }

    /// (ligne, déplié) après `expand`, `collapse` ou `toggle`.
    pub fn expanded_changed(&self) -> &Signal<(usize, bool)> {
        &self.inner.expanded_changed
    }

    /// Index de la ligne sélectionnée.
    pub fn selected(&self) -> Option<usize> {
        self.list.selected()
    }

    /// Élément sélectionné.
    pub fn selected_item(&self) -> Option<T> {
        self.list
            .selected()
            .and_then(|i| self.inner.rows.get(i))
            .map(|r| r.item)
    }

    /// Sélectionne une ligne, ou aucune.
    pub fn set_selected(&self, index: Option<usize>) {
        self.list.set_selected(index);
    }

    /// La sélection change.
    pub fn selection_changed(&self) -> &Signal<Option<usize>> {
        self.list.selection_changed()
    }

    /// Fait défiler jusqu'à une ligne.
    pub fn scroll_to(&self, index: usize) {
        self.list.scroll_to(index);
    }

    /// Lignes préparées hors de la vue, de chaque côté.
    pub fn set_overscan(&self, rows: usize) {
        self.list.set_overscan(rows);
    }

    /// La liste virtualisée sous-jacente (lignes actives, plage liée…).
    pub fn list(&self) -> &VirtualListView<TreeRow<T>, W> {
        &self.list
    }

    /// Fin (exclue) du sous-arbre visible de la ligne `index`.
    fn subtree_end(&self, index: usize, depth: usize) -> usize {
        let n = self.inner.rows.len();
        let mut end = index + 1;
        while end < n && self.inner.rows.get(end).is_some_and(|r| r.depth > depth) {
            end += 1;
        }
        end
    }

    /// Lignes visibles de `items` et de leurs descendants dépliés.
    fn flatten(&self, items: Vec<T>, depth: usize, out: &mut Vec<TreeRow<T>>) {
        for item in items {
            let has_children = (self.inner.has_children)(&item);
            let expanded = has_children
                && self
                    .inner
                    .expanded
                    .borrow()
                    .contains(&(self.inner.key)(&item));
            let kids = expanded.then(|| (self.inner.children)(Some(&item)));
            out.push(TreeRow {
                item,
                depth,
                expanded,
                has_children,
            });
            if let Some(kids) = kids {
                self.flatten(kids, depth + 1, out);
            }
        }
    }
}

impl<T: Clone + 'static, W: Widget + Clone + 'static> Widget for VirtualTreeView<T, W> {
    fn widget_id(&self) -> WidgetId {
        self.list.widget_id()
    }
}
