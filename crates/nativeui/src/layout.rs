//! Layouts façon Qt. Contrairement à Qt, un layout est lui-même un widget :
//! on peut l'insérer partout (fenêtre, carte, autre layout).

use nativeui_platform::{Margins, Orientation, Prop, WidgetId, WidgetKind};

use crate::widget::{ctx, impl_widget, Widget};

macro_rules! box_layout {
    ($name:ident, $orientation:expr, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone)]
        pub struct $name {
            id: WidgetId,
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl $name {
            /// Disposition vide.
            pub fn new() -> Self {
                let id = ctx().create(WidgetKind::Box($orientation));
                Self { id }
            }

            /// Crée le layout avec un espacement donné.
            pub fn with_spacing(spacing: i32) -> Self {
                let l = Self::new();
                l.set_spacing(spacing);
                l
            }

            /// Ajoute un widget à la fin.
            pub fn add_widget(&self, w: &impl Widget) {
                ctx().append(self.id, w.widget_id());
            }

            /// Alias de `add_widget` pour un sous-layout (lisibilité Qt).
            pub fn add_layout(&self, l: &impl Widget) {
                self.add_widget(l);
            }

            /// Insère un widget.
            pub fn insert_widget(&self, index: usize, w: &impl Widget) {
                ctx().insert(self.id, w.widget_id(), index);
            }

            /// Retire le widget sans le détruire.
            pub fn remove_widget(&self, w: &impl Widget) {
                ctx().remove(self.id, w.widget_id());
            }

            /// Espace extensible (`QBoxLayout::addStretch`).
            pub fn add_stretch(&self) {
                let s = ctx().create(WidgetKind::Spacer);
                ctx().append(self.id, s);
            }

            /// Espace fixe en pixels (`QBoxLayout::addSpacing`).
            pub fn add_spacing(&self, px: i32) {
                let s = ctx().create(WidgetKind::Spacer);
                ctx().set(
                    s,
                    Prop::MinSize {
                        width: px,
                        height: px,
                    },
                );
                ctx().append(self.id, s);
                ctx().set(s, Prop::HExpand(false));
                ctx().set(s, Prop::VExpand(false));
            }

            /// Espace entre les widgets.
            pub fn set_spacing(&self, spacing: i32) {
                ctx().set(self.id, Prop::Spacing(spacing));
            }

            /// Enfants de même taille.
            pub fn set_homogeneous(&self, v: bool) {
                ctx().set(self.id, Prop::Homogeneous(v));
            }

            /// Nombre de widgets.
            pub fn count(&self) -> usize {
                ctx().children(self.id).len()
            }

            /// Détruit tous les widgets contenus.
            pub fn clear(&self) {
                let c = ctx();
                for child in c.children(self.id) {
                    c.destroy(child);
                }
            }

            /// Marges intérieures uniformes.
            pub fn set_padding(&self, px: i32) {
                ctx().set(self.id, Prop::Margins(Margins::all(px)));
            }
        }

        impl_widget!($name);
    };
}

box_layout!(
    VBoxLayout,
    Orientation::Vertical,
    "Empile les widgets verticalement (`QVBoxLayout`)."
);
box_layout!(
    HBoxLayout,
    Orientation::Horizontal,
    "Aligne les widgets horizontalement (`QHBoxLayout`)."
);

/// Grille (`QGridLayout`).
#[derive(Clone)]
pub struct GridLayout {
    id: WidgetId,
}

impl Default for GridLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl GridLayout {
    /// Grille vide.
    pub fn new() -> Self {
        Self {
            id: ctx().create(WidgetKind::Grid),
        }
    }

    /// Détruit tous les widgets de la grille.
    pub fn clear(&self) {
        let c = ctx();
        for child in c.children(self.id) {
            c.destroy(child);
        }
    }

    /// Place un widget dans une case.
    pub fn add_widget(&self, w: &impl Widget, row: i32, column: i32) {
        self.add_widget_span(w, row, column, 1, 1);
    }

    /// Place un widget sur plusieurs cases.
    pub fn add_widget_span(
        &self,
        w: &impl Widget,
        row: i32,
        column: i32,
        row_span: i32,
        column_span: i32,
    ) {
        let c = ctx();
        c.set(
            w.widget_id(),
            Prop::GridCell {
                row,
                column,
                row_span,
                column_span,
            },
        );
        c.append(self.id, w.widget_id());
    }

    /// Déplace un widget déjà placé dans la grille (mise en page adaptative,
    /// voir [`crate::MainWindow::add_breakpoint`]). L'ordre des enfants est conservé.
    pub fn set_cell(
        &self,
        w: &impl Widget,
        row: i32,
        column: i32,
        row_span: i32,
        column_span: i32,
    ) {
        let c = ctx();
        let id = w.widget_id();
        let index = c.children(self.id).iter().position(|x| *x == id);
        if index.is_some() {
            c.remove(self.id, id);
        }
        c.set(
            id,
            Prop::GridCell {
                row,
                column,
                row_span,
                column_span,
            },
        );
        c.insert(
            self.id,
            id,
            index.unwrap_or(usize::MAX).min(c.children(self.id).len()),
        );
    }

    /// Espace entre les lignes et entre les colonnes.
    pub fn set_spacing(&self, s: i32) {
        ctx().set(self.id, Prop::Spacing(s));
    }
    /// Espace entre les colonnes.
    pub fn set_horizontal_spacing(&self, s: i32) {
        ctx().set(self.id, Prop::ColumnSpacing(s));
    }
    /// Espace entre les lignes.
    pub fn set_vertical_spacing(&self, s: i32) {
        ctx().set(self.id, Prop::RowSpacing(s));
    }
    /// Donne la même taille à toutes les cases.
    pub fn set_homogeneous(&self, v: bool) {
        ctx().set(self.id, Prop::Homogeneous(v));
    }
}

impl_widget!(GridLayout);
