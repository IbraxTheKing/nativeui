//! Signaux / slots, dans l'esprit de Qt.
//!
//! ```
//! use nativeui_core::Signal;
//! let clicked: Signal<()> = Signal::new();
//! let c = clicked.connect(|_| println!("cliqué"));
//! clicked.emit(&());
//! c.disconnect();
//! ```

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

type Slot<T> = Rc<RefCell<dyn FnMut(&T)>>;

struct Inner<T> {
    slots: RefCell<Vec<(u64, Slot<T>)>>,
    next_id: Cell<u64>,
}

/// Signal émettant des valeurs de type `T`. Cloner un `Signal` partage le
/// même ensemble de slots.
pub struct Signal<T: 'static> {
    inner: Rc<Inner<T>>,
}

impl<T: 'static> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T: 'static> Default for Signal<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: 'static> Signal<T> {
    /// Signal sans abonné.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(Inner {
                slots: RefCell::new(Vec::new()),
                next_id: Cell::new(1),
            }),
        }
    }

    /// Connecte un slot. Comme dans Qt, la connexion reste active tant
    /// qu'elle n'est pas explicitement déconnectée (ou que le widget
    /// propriétaire n'est pas détruit).
    pub fn connect(&self, slot: impl FnMut(&T) + 'static) -> Connection {
        let id = self.inner.next_id.get();
        self.inner.next_id.set(id + 1);
        self.inner
            .slots
            .borrow_mut()
            .push((id, Rc::new(RefCell::new(slot))));
        let weak: Weak<Inner<T>> = Rc::downgrade(&self.inner);
        Connection::new(move || {
            if let Some(inner) = weak.upgrade() {
                inner.slots.borrow_mut().retain(|(sid, _)| *sid != id);
            }
        })
    }

    /// Appelle chaque slot. Un slot peut connecter/déconnecter pendant
    /// l'émission ; un slot ré-entrant (qui ré-émet ce même signal) est ignoré
    /// pour la ré-entrée afin d'éviter les boucles infinies.
    pub fn emit(&self, value: &T) {
        let slots: Vec<Slot<T>> = self
            .inner
            .slots
            .borrow()
            .iter()
            .map(|(_, s)| s.clone())
            .collect();
        for slot in slots {
            if let Ok(mut f) = slot.try_borrow_mut() {
                f(value);
            }
        }
    }

    /// Nombre d'abonnés.
    pub fn slot_count(&self) -> usize {
        self.inner.slots.borrow().len()
    }
}

/// Poignée de connexion. La laisser tomber **ne** déconnecte **pas**.
pub struct Connection {
    disconnect: Option<Box<dyn FnOnce()>>,
}

impl Connection {
    pub(crate) fn new(f: impl FnOnce() + 'static) -> Self {
        Self {
            disconnect: Some(Box::new(f)),
        }
    }

    /// Retire l'abonné.
    pub fn disconnect(mut self) {
        if let Some(f) = self.disconnect.take() {
            f();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emit_and_disconnect() {
        let s: Signal<i32> = Signal::new();
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        let c = s.connect(move |v| h.set(h.get() + v));
        s.emit(&2);
        s.emit(&3);
        assert_eq!(hits.get(), 5);
        c.disconnect();
        s.emit(&10);
        assert_eq!(hits.get(), 5);
        assert_eq!(s.slot_count(), 0);
    }

    #[test]
    fn reentrant_emit_does_not_loop() {
        let s: Signal<()> = Signal::new();
        let s2 = s.clone();
        let count = Rc::new(Cell::new(0));
        let c = count.clone();
        s.connect(move |_| {
            c.set(c.get() + 1);
            s2.emit(&());
        });
        s.emit(&());
        assert_eq!(count.get(), 1);
    }
}
