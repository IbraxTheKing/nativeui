//! Liste observable — le modèle derrière les vues dynamiques (`ListView`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::signal::Signal;

/// Changement d'un [`ListModel`], émis **après** la modification : le modèle
/// contient déjà son nouveau contenu. Rejouer les changements dans l'ordre
/// sur une copie redonne le modèle (contrat testé dans `tests/modele.rs`).
///
/// Une variante inconnue doit être traitée comme [`ListChange::Reset`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum ListChange {
    /// `count` éléments insérés à partir de `index`.
    #[allow(missing_docs)]
    Inserted { index: usize, count: usize },
    /// `count` éléments retirés à partir de `index`.
    #[allow(missing_docs)]
    Removed { index: usize, count: usize },
    /// Élément `index` remplacé.
    #[allow(missing_docs)]
    Changed { index: usize },
    /// Tout le contenu a changé.
    Reset,
}

struct Inner<T: 'static> {
    items: RefCell<Vec<T>>,
    changed: Signal<ListChange>,
}

/// Liste observable : les vues suivent ses changements. Se clone sans copier les éléments.
pub struct ListModel<T: 'static> {
    inner: Rc<Inner<T>>,
}

impl<T: 'static> Clone for ListModel<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T: Clone + 'static> Default for ListModel<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + 'static> ListModel<T> {
    /// Liste vide.
    pub fn new() -> Self {
        Self::from_vec(Vec::new())
    }

    /// Liste remplie.
    pub fn from_vec(items: Vec<T>) -> Self {
        Self {
            inner: Rc::new(Inner {
                items: RefCell::new(items),
                changed: Signal::new(),
            }),
        }
    }

    /// Émis après chaque changement.
    pub fn changed(&self) -> &Signal<ListChange> {
        &self.inner.changed
    }

    /// Nombre d'éléments.
    pub fn len(&self) -> usize {
        self.inner.items.borrow().len()
    }

    /// La liste est-elle vide ?
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Copie d'un élément.
    pub fn get(&self, index: usize) -> Option<T> {
        self.inner.items.borrow().get(index).cloned()
    }

    /// Copie de tous les éléments.
    pub fn to_vec(&self) -> Vec<T> {
        self.inner.items.borrow().clone()
    }

    /// Ajoute un élément à la fin.
    pub fn push(&self, item: T) {
        let index = self.len();
        self.insert(index, item);
    }

    /// Insère un élément.
    pub fn insert(&self, index: usize, item: T) {
        let index = index.min(self.len());
        self.inner.items.borrow_mut().insert(index, item);
        self.inner
            .changed
            .emit(&ListChange::Inserted { index, count: 1 });
    }

    /// Insère plusieurs éléments à `index` : un seul `Inserted`.
    pub fn insert_many(&self, index: usize, items: Vec<T>) {
        if items.is_empty() {
            return;
        }
        let index = index.min(self.len());
        let count = items.len();
        self.inner.items.borrow_mut().splice(index..index, items);
        self.inner
            .changed
            .emit(&ListChange::Inserted { index, count });
    }

    /// Ajoute plusieurs éléments à la fin : un seul `Inserted`.
    pub fn extend(&self, items: Vec<T>) {
        self.insert_many(self.len(), items);
    }

    /// Supprime `range` (bornée à la longueur) : un seul `Removed`.
    pub fn remove_range(&self, range: std::ops::Range<usize>) -> Vec<T> {
        let len = self.len();
        let (start, end) = (range.start.min(len), range.end.min(len));
        if start >= end {
            return Vec::new();
        }
        let out: Vec<T> = self.inner.items.borrow_mut().drain(start..end).collect();
        self.inner.changed.emit(&ListChange::Removed {
            index: start,
            count: end - start,
        });
        out
    }

    /// Retire et renvoie un élément.
    pub fn remove(&self, index: usize) -> Option<T> {
        if index >= self.len() {
            return None;
        }
        let item = self.inner.items.borrow_mut().remove(index);
        self.inner
            .changed
            .emit(&ListChange::Removed { index, count: 1 });
        Some(item)
    }

    /// Remplace un élément.
    pub fn set(&self, index: usize, item: T) {
        if index < self.len() {
            self.inner.items.borrow_mut()[index] = item;
            self.inner.changed.emit(&ListChange::Changed { index });
        }
    }

    /// Modifie un élément sur place.
    pub fn update(&self, index: usize, f: impl FnOnce(&mut T)) {
        if index < self.len() {
            f(&mut self.inner.items.borrow_mut()[index]);
            self.inner.changed.emit(&ListChange::Changed { index });
        }
    }

    /// Supprime les éléments ne satisfaisant pas `keep` : un `Removed` par
    /// bloc d'éléments consécutifs, de la fin vers le début.
    pub fn retain(&self, mut keep: impl FnMut(&T) -> bool) {
        let flags: Vec<bool> = self.inner.items.borrow().iter().map(&mut keep).collect();
        let mut end = flags.len();
        while end > 0 {
            if flags[end - 1] {
                end -= 1;
                continue;
            }
            let mut start = end - 1;
            while start > 0 && !flags[start - 1] {
                start -= 1;
            }
            self.remove_range(start..end);
            end = start;
        }
    }

    /// Ne garde que les `len` premiers éléments.
    pub fn truncate(&self, len: usize) {
        self.remove_range(len..self.len());
    }

    /// Remplace tout le contenu.
    pub fn replace_all(&self, items: Vec<T>) {
        *self.inner.items.borrow_mut() = items;
        self.inner.changed.emit(&ListChange::Reset);
    }

    /// Vide la liste.
    pub fn clear(&self) {
        self.replace_all(Vec::new());
    }

    /// Index du premier élément qui satisfait `pred`.
    pub fn position(&self, pred: impl Fn(&T) -> bool) -> Option<usize> {
        self.inner.items.borrow().iter().position(pred)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn emits_precise_changes() {
        let m = ListModel::from_vec(vec![1, 2, 3, 4]);
        let log = Rc::new(RefCell::new(Vec::new()));
        let l = log.clone();
        m.changed().connect(move |c| l.borrow_mut().push(*c));
        m.push(5);
        m.retain(|v| v % 2 == 1);
        m.update(0, |v| *v = 10);
        assert_eq!(m.to_vec(), vec![10, 3, 5]);
        assert_eq!(
            *log.borrow(),
            vec![
                ListChange::Inserted { index: 4, count: 1 },
                ListChange::Removed { index: 3, count: 1 },
                ListChange::Removed { index: 1, count: 1 },
                ListChange::Changed { index: 0 },
            ]
        );
    }

    #[test]
    fn bulk_operations_emit_one_change_per_block() {
        let m = ListModel::from_vec((0..10).collect::<Vec<_>>());
        let log = Rc::new(RefCell::new(Vec::new()));
        let l = log.clone();
        m.changed().connect(move |c| l.borrow_mut().push(*c));
        m.retain(|v| !(2..5).contains(v) && *v != 7);
        m.extend(vec![10, 11]);
        m.insert_many(1, vec![100, 101, 102]);
        assert_eq!(m.remove_range(0..2), vec![0, 100]);
        m.truncate(3);
        assert_eq!(m.to_vec(), vec![101, 102, 1]);
        assert_eq!(
            *log.borrow(),
            vec![
                ListChange::Removed { index: 7, count: 1 },
                ListChange::Removed { index: 2, count: 3 },
                ListChange::Inserted { index: 6, count: 2 },
                ListChange::Inserted { index: 1, count: 3 },
                ListChange::Removed { index: 0, count: 2 },
                ListChange::Removed { index: 3, count: 6 },
            ]
        );
    }
}
