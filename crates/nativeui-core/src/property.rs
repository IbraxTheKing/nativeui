//! Valeur observable (équivalent d'une `Q_PROPERTY` avec signal `NOTIFY`).
//!
//! Les widgets de l'API se « lient » à une `Property` : chaque `set` met à
//! jour l'interface native sans code supplémentaire.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::signal::{Connection, Signal};

struct Inner<T: 'static> {
    value: RefCell<T>,
    changed: Signal<T>,
}

/// Valeur observable. Se clone : toutes les copies partagent la valeur.
pub struct Property<T: 'static> {
    inner: Rc<Inner<T>>,
}

impl<T: 'static> Clone for Property<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T: Clone + PartialEq + Default + 'static> Default for Property<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T: Clone + PartialEq + fmt::Debug + 'static> fmt::Debug for Property<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Property")
            .field(&*self.inner.value.borrow())
            .finish()
    }
}

impl<T: Clone + PartialEq + 'static> Property<T> {
    /// Propriété et sa valeur de départ.
    pub fn new(value: T) -> Self {
        Self {
            inner: Rc::new(Inner {
                value: RefCell::new(value),
                changed: Signal::new(),
            }),
        }
    }

    /// Copie de la valeur.
    pub fn get(&self) -> T {
        self.inner.value.borrow().clone()
    }

    /// Lit la valeur sans la copier.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.inner.value.borrow())
    }

    /// Change la valeur ; n'émet `changed` que si elle est différente.
    pub fn set(&self, value: T) {
        {
            let mut cur = self.inner.value.borrow_mut();
            if *cur == value {
                return;
            }
            *cur = value;
        }
        let v = self.get();
        self.inner.changed.emit(&v);
    }

    /// Modifie la valeur en place puis notifie si elle a changé.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        let mut next = self.get();
        f(&mut next);
        self.set(next);
    }

    /// Émis quand la valeur change.
    pub fn changed(&self) -> &Signal<T> {
        &self.inner.changed
    }

    /// Appelle `f` immédiatement puis à chaque changement.
    pub fn observe(&self, mut f: impl FnMut(&T) + 'static) -> Connection {
        f(&self.inner.value.borrow());
        self.inner.changed.connect(f)
    }

    /// Propriété dérivée en lecture seule, recalculée à chaque changement.
    pub fn map<U: Clone + PartialEq + 'static>(
        &self,
        f: impl Fn(&T) -> U + 'static,
    ) -> Property<U> {
        let out = Property::new(self.with(&f));
        let o = out.clone();
        self.inner.changed.connect(move |v| o.set(f(v)));
        out
    }

    /// Combine deux propriétés en une troisième.
    pub fn zip<U, R>(&self, other: &Property<U>, f: impl Fn(&T, &U) -> R + 'static) -> Property<R>
    where
        U: Clone + PartialEq + 'static,
        R: Clone + PartialEq + 'static,
    {
        let f = Rc::new(f);
        let out = Property::new(f(&self.get(), &other.get()));
        {
            let (o, b, f) = (out.clone(), other.clone(), f.clone());
            self.changed().connect(move |a| o.set(f(a, &b.get())));
        }
        {
            let (o, a) = (out.clone(), self.clone());
            other.changed().connect(move |b| o.set(f(&a.get(), b)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn set_notifies_only_on_change() {
        let p = Property::new(1);
        let n = Rc::new(Cell::new(0));
        let n2 = n.clone();
        p.changed().connect(move |_| n2.set(n2.get() + 1));
        p.set(1);
        p.set(2);
        p.set(2);
        assert_eq!(n.get(), 1);
    }

    #[test]
    fn map_and_zip() {
        let cpu = Property::new(10.0_f64);
        let label = cpu.map(|v| format!("{v:.0} %"));
        assert_eq!(label.get(), "10 %");
        cpu.set(42.4);
        assert_eq!(label.get(), "42 %");

        let used = Property::new(4);
        let total = Property::new(16);
        let ratio = used.zip(&total, |u, t| *u as f64 / *t as f64);
        assert_eq!(ratio.get(), 0.25);
        total.set(8);
        assert_eq!(ratio.get(), 0.5);
    }
}
