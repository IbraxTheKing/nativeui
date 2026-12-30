//! `view!` : écrire un arbre de widgets comme il se lit.

use crate::{Card, Expander, FlowLayout, HBoxLayout, Overlay, ScrollArea, StackedWidget, VBoxLayout, Widget};

/// Widget qui reçoit des enfants l'un après l'autre, dans [`view!`](crate::view).
/// À implémenter pour un conteneur à soi.
pub trait Container {
    /// Ajoute `child` à la fin. Un conteneur à un seul enfant le remplace.
    fn add_child(&self, child: &impl Widget);
}

macro_rules! containers {
    ($method:ident: $($t:ty),+) => {$(
        impl Container for $t {
            fn add_child(&self, child: &impl Widget) {
                self.$method(child);
            }
        }
    )+};
}

containers!(add_widget: VBoxLayout, HBoxLayout, FlowLayout, Overlay, StackedWidget);
containers!(set_widget: Card, Expander, ScrollArea);

/// Assemble des widgets et rend celui du haut.
///
/// ```no_run
/// use nativeui::prelude::*;
///
/// let name = LineEdit::new();
/// let advanced = true;
/// let form = nativeui::view!(VBoxLayout::with_spacing(8) => {
///     Label::styled("Profil", TextStyle::Title);
///     HBoxLayout::with_spacing(6) => {
///         Label::new("Nom");
///         &name;
///     }
///     if advanced => {
///         CheckBox::new("Mode expert", false).configure(|c| c.set_enabled(false));
///     }
///     for label in ["Annuler", "Enregistrer"] => {
///         PushButton::new(label);
///     }
/// });
/// ```
///
/// Chaque ligne est une expression Rust ordinaire : un widget, ou `&widget`
/// pour garder celui qu'on a déjà nommé. `=> { … }` donne ses enfants à un
/// [`Container`]. L'arbre est construit une fois ; ce qui change ensuite passe
/// par les `Property`, comme ailleurs.
#[macro_export]
macro_rules! view {
    ($root:expr => { $($body:tt)* }) => {{
        let parent = $root;
        $crate::view!(@in parent; $($body)*);
        parent
    }};
    (@in $p:ident;) => {};
    (@in $p:ident; ; $($rest:tt)*) => { $crate::view!(@in $p; $($rest)*); };
    (@in $p:ident; if let $pat:pat = $e:expr => { $($body:tt)* } $($rest:tt)*) => {
        if let $pat = $e {
            $crate::view!(@in $p; $($body)*);
        }
        $crate::view!(@in $p; $($rest)*);
    };
    (@in $p:ident; if $cond:expr => { $($body:tt)* } $($rest:tt)*) => {
        if $cond {
            $crate::view!(@in $p; $($body)*);
        }
        $crate::view!(@in $p; $($rest)*);
    };
    (@in $p:ident; for $item:pat in $list:expr => { $($body:tt)* } $($rest:tt)*) => {
        for $item in $list {
            $crate::view!(@in $p; $($body)*);
        }
        $crate::view!(@in $p; $($rest)*);
    };
    (@in $p:ident; $child:expr => { $($body:tt)* } $($rest:tt)*) => {
        {
            let child = $child;
            $crate::view!(@in child; $($body)*);
            $crate::Container::add_child(&$p, &child);
        }
        $crate::view!(@in $p; $($rest)*);
    };
    (@in $p:ident; $child:expr; $($rest:tt)*) => {
        $crate::Container::add_child(&$p, &$child);
        $crate::view!(@in $p; $($rest)*);
    };
    (@in $p:ident; $child:expr) => { $crate::Container::add_child(&$p, &$child); };
}
