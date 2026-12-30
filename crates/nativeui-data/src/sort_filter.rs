//! Vue triée et filtrée d'un modèle.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use nativeui::prelude::*;

type Keep<T> = Box<dyn Fn(&T) -> bool>;
type Compare<T> = Box<dyn Fn(&T, &T) -> Ordering>;

/// Au-delà, tout recalculer coûte moins que d'insérer un par un.
const ONE_BY_ONE: usize = 64;

struct State<T: 'static> {
    source: ListModel<T>,
    view: ListModel<T>,
    /// Ligne de la vue → indice dans la source.
    rows: Vec<usize>,
    /// Taille de la source au dernier changement traité.
    len: usize,
    keep: Option<Keep<T>>,
    compare: Option<Compare<T>>,
}

/// Vue triée et filtrée d'un `ListModel`, elle-même un `ListModel` que toute
/// liste sait afficher.
///
/// Elle suit la source : une insertion, une suppression ou une modification ne
/// déplace que les lignes concernées. Deux éléments égaux gardent l'ordre de la
/// source. La source n'est jamais modifiée.
///
/// ```
/// use nativeui::ListModel;
/// use nativeui_data::SortFilter;
///
/// let numbers = ListModel::from_vec(vec![5, 1, 4, 2]);
/// let even = SortFilter::new(&numbers);
/// even.set_filter(|n| n % 2 == 0);
/// even.set_sort(|a, b| a.cmp(b));
/// numbers.push(0);
/// assert_eq!(even.view().to_vec(), [0, 2, 4]);
/// ```
pub struct SortFilter<T: Clone + 'static> {
    state: Rc<RefCell<State<T>>>,
    view: ListModel<T>,
    _connection: Rc<ScopedConnection>,
}

impl<T: Clone + 'static> Clone for SortFilter<T> {
    fn clone(&self) -> Self {
        Self { state: self.state.clone(), view: self.view.clone(), _connection: self._connection.clone() }
    }
}

impl<T: Clone + 'static> SortFilter<T> {
    /// Vue complète, dans l'ordre de la source. Elle la suit tant qu'un clone
    /// de cette valeur existe.
    pub fn new(source: &ListModel<T>) -> Self {
        let view = ListModel::from_vec(source.to_vec());
        let len = source.len();
        let state = State { source: source.clone(), view: view.clone(), rows: (0..len).collect(), len, keep: None, compare: None };
        let state = Rc::new(RefCell::new(state));
        let weak = Rc::downgrade(&state);
        let connection = source.changed().connect(move |c| {
            if let Some(s) = weak.upgrade() {
                Self::follow(&s, *c);
            }
        });
        Self { state, view, _connection: Rc::new(connection.scoped()) }
    }

    /// Le modèle à afficher. Le modifier ne change pas la source : c'est elle
    /// qu'il faut modifier.
    pub fn view(&self) -> &ListModel<T> {
        &self.view
    }

    /// Le modèle d'origine.
    pub fn source(&self) -> ListModel<T> {
        self.state.borrow().source.clone()
    }

    /// Ne garde que les éléments acceptés par `keep`.
    pub fn set_filter(&self, keep: impl Fn(&T) -> bool + 'static) {
        self.state.borrow_mut().keep = Some(Box::new(keep));
        self.refresh();
    }

    /// Montre à nouveau tous les éléments.
    pub fn clear_filter(&self) {
        self.state.borrow_mut().keep = None;
        self.refresh();
    }

    /// Trie avec `compare`.
    pub fn set_sort(&self, compare: impl Fn(&T, &T) -> Ordering + 'static) {
        self.state.borrow_mut().compare = Some(Box::new(compare));
        self.refresh();
    }

    /// Revient à l'ordre de la source.
    pub fn clear_sort(&self) {
        self.state.borrow_mut().compare = None;
        self.refresh();
    }

    /// Recalcule tout : à appeler quand le filtre ou le tri dépend d'une valeur
    /// qui vient de changer (le texte d'une recherche).
    pub fn refresh(&self) {
        Self::rebuild(&self.state);
    }

    /// Indice dans la source de la ligne `row` de la vue.
    pub fn source_index(&self, row: usize) -> Option<usize> {
        self.state.borrow().rows.get(row).copied()
    }

    /// Ligne de la vue qui montre l'élément `index` de la source.
    pub fn row_of(&self, index: usize) -> Option<usize> {
        self.state.borrow().rows.iter().position(|i| *i == index)
    }

    fn rebuild(state: &RefCell<State<T>>) {
        let (view, items) = {
            let mut s = state.borrow_mut();
            let all = s.source.to_vec();
            let mut rows: Vec<usize> = (0..all.len()).filter(|i| s.keep.as_ref().is_none_or(|k| k(&all[*i]))).collect();
            if let Some(c) = &s.compare {
                rows.sort_by(|a, b| c(&all[*a], &all[*b]));
            }
            let items = rows.iter().map(|i| all[*i].clone()).collect();
            s.len = all.len();
            s.rows = rows;
            (s.view.clone(), items)
        };
        // Hors de l'emprunt : une vue peut lire la correspondance en se mettant à jour.
        view.replace_all(items);
    }

    fn follow(state: &RefCell<State<T>>, change: ListChange) {
        let (len, now) = {
            let s = state.borrow();
            (s.len, s.source.len())
        };
        match change {
            // La taille prouve que la source n'a pas encore changé une autre
            // fois, depuis un abonné servi avant celui-ci.
            ListChange::Inserted { index, count } if count <= ONE_BY_ONE && len + count == now => {
                {
                    let mut s = state.borrow_mut();
                    s.len = now;
                    s.rows.iter_mut().filter(|r| **r >= index).for_each(|r| *r += count);
                }
                (index..index + count).for_each(|i| Self::add(state, i));
            }
            ListChange::Removed { index, count } if count <= ONE_BY_ONE && now + count == len => {
                for i in index..index + count {
                    Self::take(state, i);
                }
                let mut s = state.borrow_mut();
                s.len = now;
                s.rows.iter_mut().filter(|r| **r >= index).for_each(|r| *r -= count);
            }
            ListChange::Changed { index } if len == now => Self::change(state, index),
            _ => Self::rebuild(state),
        }
    }

    /// Ligne où va l'élément `index`, `None` s'il est filtré.
    fn place(s: &State<T>, index: usize) -> Option<(usize, T)> {
        let item = s.source.get(index)?;
        if s.keep.as_ref().is_some_and(|k| !k(&item)) {
            return None;
        }
        let (mut low, mut high) = (0, s.rows.len());
        while low < high {
            let mid = (low + high) / 2;
            let order = match (&s.compare, s.view.get(mid)) {
                (Some(c), Some(other)) => c(&other, &item),
                _ => Ordering::Equal,
            };
            if order.then(s.rows[mid].cmp(&index)) == Ordering::Less {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        Some((low, item))
    }

    fn add(state: &RefCell<State<T>>, index: usize) {
        let job = {
            let mut s = state.borrow_mut();
            Self::place(&s, index).map(|(row, item)| {
                s.rows.insert(row, index);
                (s.view.clone(), row, item)
            })
        };
        if let Some((view, row, item)) = job {
            view.insert(row, item);
        }
    }

    fn take(state: &RefCell<State<T>>, index: usize) -> Option<usize> {
        let (view, row) = {
            let mut s = state.borrow_mut();
            let row = s.rows.iter().position(|r| *r == index)?;
            s.rows.remove(row);
            (s.view.clone(), row)
        };
        view.remove(row);
        Some(row)
    }

    fn change(state: &RefCell<State<T>>, index: usize) {
        // À la même place, la ligne garde son widget et sa sélection.
        let stays = {
            let s = state.borrow();
            s.rows.iter().position(|r| *r == index).and_then(|row| {
                let item = s.source.get(index)?;
                let kept = s.keep.as_ref().is_none_or(|k| k(&item));
                let ordered = |a: Option<T>, b: Option<T>, i: usize, j: usize| match (&s.compare, a, b) {
                    (Some(c), Some(a), Some(b)) => c(&a, &b).then(i.cmp(&j)) == Ordering::Less,
                    _ => true,
                };
                let before = row.checked_sub(1).is_none_or(|p| ordered(s.view.get(p), Some(item.clone()), s.rows[p], index));
                let after = s.rows.get(row + 1).is_none_or(|n| ordered(Some(item.clone()), s.view.get(row + 1), index, *n));
                (kept && before && after).then(|| (s.view.clone(), row, item))
            })
        };
        match stays {
            Some((view, row, item)) => view.set(row, item),
            None => {
                Self::take(state, index);
                Self::add(state, index);
            }
        }
    }
}

