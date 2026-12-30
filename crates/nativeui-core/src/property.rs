//! Valeur observable (équivalent d'une `Q_PROPERTY` avec signal `NOTIFY`).
//!
//! Les widgets de l'API se « lient » à une `Property` : chaque `set` met à
//! jour l'interface native sans code supplémentaire.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use crate::signal::{Connection, Signal};

struct Inner<T: 'static> {
    value: RefCell<T>,
    /// Augmente à chaque changement : une notification dépassée s'arrête.
    version: Cell<u64>,
    changed: Signal<T>,
}

/// Valeur observable. Se clone : toutes les copies partagent la valeur.
pub struct Property<T: 'static> {
    inner: Rc<Inner<T>>,
}

impl<T: 'static> Clone for Property<T> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

impl<T: Clone + PartialEq + Default + 'static> Default for Property<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T: Clone + PartialEq + fmt::Debug + 'static> fmt::Debug for Property<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Property").field(&*self.inner.value.borrow()).finish()
    }
}

impl<T: Clone + PartialEq + 'static> Property<T> {
    /// Propriété et sa valeur de départ.
    pub fn new(value: T) -> Self {
        Self { inner: Rc::new(Inner { value: RefCell::new(value), version: Cell::new(0), changed: Signal::new() }) }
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
    ///
    /// Un abonné peut lui-même changer la propriété (borner une valeur, par
    /// exemple) : les autres reçoivent alors la dernière valeur seulement,
    /// jamais l'ancienne après la nouvelle. Celui qui l'a changée n'est pas
    /// rappelé.
    pub fn set(&self, value: T) {
        let before = {
            let mut cur = self.inner.value.borrow_mut();
            if *cur == value {
                return;
            }
            std::mem::replace(&mut *cur, value)
        };
        drop(before);
        let version = self.inner.version.get().wrapping_add(1);
        self.inner.version.set(version);
        let v = self.get();
        self.inner.changed.emit_while(&v, || self.inner.version.get() == version);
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
        // Copie : `f` peut changer la propriété.
        f(&self.get());
        self.inner.changed.connect(f)
    }

    /// Propriété dérivée, recalculée à chaque changement de celle-ci. La
    /// régler à la main ne remonte pas à la source.
    ///
    /// Elle vit tant qu'on la garde ou qu'elle a un abonné (un widget lié) ;
    /// ensuite, le premier changement de la source l'oublie.
    pub fn map<U: Clone + PartialEq + 'static>(&self, f: impl Fn(&T) -> U + 'static) -> Property<U> {
        let out = Property::new(self.with(&f));
        let o = out.clone();
        self.inner.changed.connect_while(move |v| o.follow(1, || f(v)));
        out
    }

    /// Combine deux propriétés en une troisième (durée de vie : voir
    /// [`Property::map`]).
    pub fn zip<U, R>(&self, other: &Property<U>, f: impl Fn(&T, &U) -> R + 'static) -> Property<R>
    where
        U: Clone + PartialEq + 'static,
        R: Clone + PartialEq + 'static,
    {
        let f = Rc::new(f);
        let out = Property::new(f(&self.get(), &other.get()));
        {
            let (o, b, f) = (out.clone(), other.clone(), f.clone());
            self.changed().connect_while(move |a| o.follow(2, || f(a, &b.get())));
        }
        {
            let (o, a) = (out.clone(), self.clone());
            other.changed().connect_while(move |b| o.follow(2, || f(&a.get(), b)));
        }
        out
    }

    /// Met à jour une propriété dérivée, tenue par `sources` abonnés de ses
    /// sources. `false` si plus personne d'autre ne la voit : l'abonné se
    /// retire, et une source durable n'accumule pas de dérivées mortes.
    fn follow(&self, sources: usize, value: impl FnOnce() -> T) -> bool {
        if Rc::strong_count(&self.inner) <= sources && self.inner.changed.slot_count() == 0 {
            return false;
        }
        self.set(value());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn nested_set_never_delivers_a_stale_value() {
        let p = Property::new(0);
        let seen = Rc::new(RefCell::new(Vec::new()));
        // Borne la valeur à 10, avant l'abonné qui affiche.
        let p2 = p.clone();
        p.changed().connect(move |v| p2.set((*v).min(10)));
        let s = seen.clone();
        p.changed().connect(move |v| s.borrow_mut().push(*v));
        p.set(50);
        assert_eq!((p.get(), seen.borrow().clone()), (10, vec![10]));
    }

    #[test]
    fn observe_can_set_the_property() {
        let p = Property::new(3);
        let p2 = p.clone();
        p.observe(move |v| p2.set(v + v % 2));
        assert_eq!(p.get(), 4);
        p.set(7);
        assert_eq!(p.get(), 8);
    }

    #[test]
    fn dead_derived_properties_are_forgotten() {
        let theme = Property::new(1);
        for _ in 0..100 {
            let derived = theme.map(|v| v * 2);
            let both = theme.zip(&derived, |a, b| a + b);
            assert_eq!(both.get(), 3);
        }
        let kept = theme.map(|v| v + 1);
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        // Dérivée que seul son abonné retient, comme `label.bind(&p.map(…))`.
        let c = theme.map(|v| v * 10).observe(move |v| h.set(*v));
        for v in 2..6 {
            theme.set(v);
        }
        assert_eq!((theme.changed().slot_count(), kept.get(), hits.get()), (2, 6, 50));
        c.disconnect();
        theme.set(6);
        assert_eq!(theme.changed().slot_count(), 1);
    }
}
