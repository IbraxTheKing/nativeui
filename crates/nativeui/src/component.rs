//! Composants assemblés : un état, un widget extérieur, une durée de vie.

use std::ops::Deref;
use std::rc::{Rc, Weak};

use nativeui_core::{Property, Signal};
use nativeui_platform::WidgetId;

use crate::widget::{ctx, Widget, WidgetExt};

struct Shared<S> {
    root: WidgetId,
    state: S,
}

/// Composant fait d'autres widgets : `S` garde ses parties et son état.
///
/// Il règle les trois questions d'un composant assemblé :
///
/// - **initialisation** : l'état est complet dès [`Component::new`], les
///   abonnements se font ensuite ;
/// - **état** : les clones partagent le même `S`, accessible directement
///   (`compteur.valeur`) ;
/// - **destruction** : les abonnements pris par [`Component::on`] et
///   [`Component::observe`] ne retiennent pas le composant et cessent avec son
///   widget. Le widget garde `S` en vie ; `S` est libéré quand le widget est
///   détruit et que l'application n'en tient plus de clone.
///
/// ```no_run
/// use nativeui::prelude::*;
///
/// struct CounterState { value: Property<i32>, label: Label }
///
/// #[derive(Clone)]
/// struct Counter(Component<CounterState>);
///
/// impl Counter {
///     fn new() -> Self {
///         let root = HBoxLayout::with_spacing(8);
///         let (label, more) = (Label::new("0"), PushButton::new("+"));
///         root.add_widget(&label);
///         root.add_widget(&more);
///         let me = Component::new(&root, CounterState { value: Property::new(0), label });
///         me.on(more.clicked(), |me, _| me.value.update(|v| *v += 1));
///         me.observe(&me.value, |me, v| me.label.set_text(&v.to_string()));
///         Self(me)
///     }
///     fn value(&self) -> &Property<i32> { &self.0.value }
/// }
///
/// impl Widget for Counter {
///     fn widget_id(&self) -> WidgetId { self.0.widget_id() }
/// }
/// ```
pub struct Component<S: 'static>(Rc<Shared<S>>);

/// Référence à un [`Component`] qui ne le garde pas en vie.
pub struct WeakComponent<S: 'static>(Weak<Shared<S>>);

impl<S> Component<S> {
    /// Composant dont `root` est le widget extérieur.
    pub fn new(root: &dyn Widget, state: S) -> Self {
        let me = Self(Rc::new(Shared { root: root.widget_id(), state }));
        // Le widget garde l'état : un composant posé dans une disposition vit
        // même si l'application n'en retient aucun clone.
        let kept = me.clone();
        me.on_destroy(move || drop(kept));
        me
    }

    /// Appelle `f` à chaque émission, tant que le widget existe. `f` reçoit le
    /// composant : ne pas en capturer un clone, qui se retiendrait lui-même.
    pub fn on<T: 'static>(&self, signal: &Signal<T>, f: impl Fn(&Self, &T) + 'static) {
        let me = self.downgrade();
        self.own(signal.connect(move |v| {
            if let Some(me) = me.upgrade() {
                f(&me, v);
            }
        }));
    }

    /// Comme [`Component::on`] pour une propriété, avec un premier appel
    /// immédiat pour la valeur actuelle.
    pub fn observe<T: Clone + PartialEq + 'static>(&self, property: &Property<T>, f: impl Fn(&Self, &T) + 'static) {
        let me = self.downgrade();
        self.own(property.observe(move |v| {
            if let Some(me) = me.upgrade() {
                f(&me, v);
            }
        }));
    }

    /// Référence faible, pour une closure donnée ailleurs (minuteur, canal).
    pub fn downgrade(&self) -> WeakComponent<S> {
        WeakComponent(Rc::downgrade(&self.0))
    }
}

impl<S> WeakComponent<S> {
    /// Le composant, si son widget existe encore.
    pub fn upgrade(&self) -> Option<Component<S>> {
        self.0.upgrade().filter(|s| ctx().exists(s.root)).map(Component)
    }
}

impl<S> Clone for Component<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<S> Clone for WeakComponent<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<S> Deref for Component<S> {
    type Target = S;
    fn deref(&self) -> &S {
        &self.0.state
    }
}

impl<S> Widget for Component<S> {
    fn widget_id(&self) -> WidgetId {
        self.0.root
    }
}
