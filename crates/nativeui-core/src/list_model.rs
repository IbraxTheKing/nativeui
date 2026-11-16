//! Liste observable — le modèle derrière les vues dynamiques (`ListView`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::signal::Signal;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListChange {
    Inserted { index: usize, count: usize },
    Removed { index: usize, count: usize },
    Changed { index: usize },
    Reset,
}

struct Inner<T: 'static> {
    items: RefCell<Vec<T>>,
    changed: Signal<ListChange>,
}

pub struct ListModel<T: 'static> {
    inner: Rc<Inner<T>>,
}

impl<T: 'static> Clone for ListModel<T> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

impl<T: Clone + 'static> Default for ListModel<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + 'static> ListModel<T> {
    pub fn new() -> Self {
        Self::from_vec(Vec::new())
    }

    pub fn from_vec(items: Vec<T>) -> Self {
        Self { inner: Rc::new(Inner { items: RefCell::new(items), changed: Signal::new() }) }
    }

    pub fn changed(&self) -> &Signal<ListChange> {
        &self.inner.changed
    }

    pub fn len(&self) -> usize {
        self.inner.items.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, index: usize) -> Option<T> {
        self.inner.items.borrow().get(index).cloned()
    }

    pub fn to_vec(&self) -> Vec<T> {
        self.inner.items.borrow().clone()
    }

    pub fn push(&self, item: T) {
        let index = self.len();
        self.insert(index, item);
    }

    pub fn insert(&self, index: usize, item: T) {
        let index = index.min(self.len());
        self.inner.items.borrow_mut().insert(index, item);
        self.inner.changed.emit(&ListChange::Inserted { index, count: 1 });
    }

    pub fn remove(&self, index: usize) -> Option<T> {
        if index >= self.len() {
            return None;
        }
        let item = self.inner.items.borrow_mut().remove(index);
        self.inner.changed.emit(&ListChange::Removed { index, count: 1 });
        Some(item)
    }

    pub fn set(&self, index: usize, item: T) {
        if index < self.len() {
            self.inner.items.borrow_mut()[index] = item;
            self.inner.changed.emit(&ListChange::Changed { index });
        }
    }

    pub fn update(&self, index: usize, f: impl FnOnce(&mut T)) {
        if index < self.len() {
            f(&mut self.inner.items.borrow_mut()[index]);
            self.inner.changed.emit(&ListChange::Changed { index });
        }
    }

    /// Supprime les éléments ne satisfaisant pas `keep` (émet un `Removed`
    /// par bloc, de la fin vers le début).
    pub fn retain(&self, mut keep: impl FnMut(&T) -> bool) {
        let mut i = self.len();
        while i > 0 {
            i -= 1;
            let k = keep(&self.inner.items.borrow()[i]);
            if !k {
                self.remove(i);
            }
        }
    }

    pub fn truncate(&self, len: usize) {
        while self.len() > len {
            self.remove(self.len() - 1);
        }
    }

    pub fn replace_all(&self, items: Vec<T>) {
        *self.inner.items.borrow_mut() = items;
        self.inner.changed.emit(&ListChange::Reset);
    }

    pub fn clear(&self) {
        self.replace_all(Vec::new());
    }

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
}
