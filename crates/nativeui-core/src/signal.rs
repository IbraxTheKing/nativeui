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

/// Un abonné. `connected` passe à `false` dès la déconnexion : un abonné
/// retiré pendant une émission n'est plus appelé par cette émission.
struct Slot<T> {
    connected: Cell<bool>,
    /// Renvoie `false` pour se déconnecter.
    call: RefCell<Box<dyn FnMut(&T) -> bool>>,
}

struct Inner<T> {
    slots: RefCell<Vec<Rc<Slot<T>>>>,
}

impl<T> Inner<T> {
    /// Retire un abonné. Sa closure est libérée hors de l'emprunt : ce
    /// qu'elle possède peut lui-même se déconnecter de ce signal.
    fn remove(&self, slot: &Rc<Slot<T>>) {
        slot.connected.set(false);
        let removed = {
            let mut slots = self.slots.borrow_mut();
            slots.iter().position(|s| Rc::ptr_eq(s, slot)).map(|i| slots.remove(i))
        };
        drop(removed);
    }
}

/// Signal émettant des valeurs de type `T`. Cloner un `Signal` partage le
/// même ensemble de slots.
pub struct Signal<T: 'static> {
    inner: Rc<Inner<T>>,
}

impl<T: 'static> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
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
        Self { inner: Rc::new(Inner { slots: RefCell::new(Vec::new()) }) }
    }

    /// Connecte un slot. Comme dans Qt, la connexion reste active tant
    /// qu'elle n'est pas explicitement déconnectée : [`Connection::disconnect`],
    /// [`Connection::scoped`], ou destruction du widget auquel elle a été
    /// confiée (`Context::own`).
    pub fn connect(&self, mut slot: impl FnMut(&T) + 'static) -> Connection {
        self.connect_while(move |v| {
            slot(v);
            true
        })
    }

    /// Comme [`Signal::connect`], mais le slot se déconnecte en renvoyant
    /// `false`.
    pub(crate) fn connect_while(&self, slot: impl FnMut(&T) -> bool + 'static) -> Connection {
        let slot = Rc::new(Slot { connected: Cell::new(true), call: RefCell::new(Box::new(slot)) });
        self.inner.slots.borrow_mut().push(slot.clone());
        let signal: Weak<Inner<T>> = Rc::downgrade(&self.inner);
        let slot = Rc::downgrade(&slot);
        Connection::new(move || {
            if let (Some(signal), Some(slot)) = (signal.upgrade(), slot.upgrade()) {
                signal.remove(&slot);
            }
        })
    }

    /// Appelle chaque slot, dans l'ordre de connexion.
    ///
    /// Un slot peut connecter ou déconnecter pendant l'émission : un slot
    /// ajouté ne reçoit que l'émission suivante, un slot retiré n'est plus
    /// appelé. Un slot qui ré-émet ce même signal n'est pas rappelé par cette
    /// émission imbriquée (pas de boucle infinie) ; les autres le sont.
    pub fn emit(&self, value: &T) {
        self.emit_while(value, || true);
    }

    /// Émission qui s'arrête dès que `current` renvoie `false`.
    pub(crate) fn emit_while(&self, value: &T, current: impl Fn() -> bool) {
        let slots: Vec<Rc<Slot<T>>> = self.inner.slots.borrow().clone();
        for slot in slots {
            if !current() {
                return;
            }
            if !slot.connected.get() {
                continue;
            }
            let keep = match slot.call.try_borrow_mut() {
                Ok(mut f) => f(value),
                Err(_) => true,
            };
            if !keep {
                self.inner.remove(&slot);
            }
        }
    }

    /// Nombre d'abonnés.
    pub fn slot_count(&self) -> usize {
        self.inner.slots.borrow().len()
    }
}

/// Ce qu'il faut défaire : un abonné ([`Signal::connect`]), la réception d'un
/// canal ([`Receiver::attach`](crate::Receiver::attach)) ou toute ressource
/// ([`Connection::new`]).
///
/// La laisser tomber **ne** déconnecte **pas** : `signal.connect(…);` suffit
/// pour un abonnement qui dure autant que le signal. Pour le reste, trois
/// façons de lier sa durée de vie :
///
/// - [`Connection::disconnect`], à la main ;
/// - [`Connection::scoped`] : jusqu'à la fin d'un bloc ou d'une structure ;
/// - `widget.own(connexion)` (`Context::own`) : jusqu'à la destruction du
///   widget.
pub struct Connection {
    disconnect: Option<Box<dyn FnOnce()>>,
}

impl Connection {
    /// `release` sera appelée une fois, à la déconnexion. Avec `widget.own`,
    /// c'est le moyen de libérer une ressource (fichier, minuteur, thread de
    /// travail) en même temps qu'un composant.
    pub fn new(release: impl FnOnce() + 'static) -> Self {
        Self { disconnect: Some(Box::new(release)) }
    }

    /// Retire l'abonné, ou libère la ressource.
    pub fn disconnect(mut self) {
        if let Some(f) = self.disconnect.take() {
            f();
        }
    }

    /// Déconnexion automatique quand la valeur rendue est libérée.
    pub fn scoped(self) -> ScopedConnection {
        ScopedConnection(Some(self))
    }
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Connection")
    }
}

/// [`Connection`] qui se déconnecte quand elle est libérée. À garder dans une
/// variable ou un champ : `let _ = …` déconnecterait tout de suite.
#[must_use = "la connexion est défaite dès que cette valeur est libérée"]
#[derive(Debug)]
pub struct ScopedConnection(Option<Connection>);

impl ScopedConnection {
    /// Renonce à la déconnexion automatique.
    pub fn release(mut self) -> Connection {
        self.0.take().expect("présente jusqu'à la libération")
    }
}

impl Drop for ScopedConnection {
    fn drop(&mut self) {
        if let Some(c) = self.0.take() {
            c.disconnect();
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

    #[test]
    fn slot_disconnected_during_emit_is_not_called() {
        let s: Signal<()> = Signal::new();
        let second: Rc<RefCell<Option<Connection>>> = Rc::default();
        let sec = second.clone();
        s.connect(move |_| {
            if let Some(c) = sec.borrow_mut().take() {
                c.disconnect();
            }
        });
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        *second.borrow_mut() = Some(s.connect(move |_| h.set(h.get() + 1)));
        s.emit(&());
        assert_eq!((hits.get(), s.slot_count()), (0, 1));
    }

    #[test]
    fn slot_connected_during_emit_waits_for_the_next_one() {
        let s: Signal<()> = Signal::new();
        let hits = Rc::new(Cell::new(0));
        let (s2, h) = (s.clone(), hits.clone());
        let mut once = true;
        s.connect(move |_| {
            if std::mem::take(&mut once) {
                let h = h.clone();
                s2.connect(move |_| h.set(h.get() + 1));
            }
        });
        s.emit(&());
        assert_eq!(hits.get(), 0);
        s.emit(&());
        assert_eq!(hits.get(), 1);
    }

    #[test]
    fn scoped_connection_disconnects_on_drop() {
        let s: Signal<()> = Signal::new();
        let guard = s.connect(|_| {}).scoped();
        let other = s.clone();
        // La closure possède la garde d'un autre abonné du même signal : la
        // retirer ne doit pas paniquer.
        let c = s.connect(move |_| {
            let _ = (&guard, &other);
        });
        assert_eq!(s.slot_count(), 2);
        c.disconnect();
        assert_eq!(s.slot_count(), 0);
        let kept = s.connect(|_| {}).scoped().release();
        assert_eq!(s.slot_count(), 1);
        kept.disconnect();
    }

    #[test]
    fn slot_can_disconnect_itself() {
        let s: Signal<()> = Signal::new();
        let own: Rc<RefCell<Option<Connection>>> = Rc::default();
        let (o, hits) = (own.clone(), Rc::new(Cell::new(0)));
        let h = hits.clone();
        *own.borrow_mut() = Some(s.connect(move |_| {
            h.set(h.get() + 1);
            if let Some(c) = o.borrow_mut().take() {
                c.disconnect();
            }
        }));
        s.emit(&());
        s.emit(&());
        assert_eq!((hits.get(), s.slot_count()), (1, 0));
    }
}
