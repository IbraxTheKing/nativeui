use nativeui_core::{Context, Material, Property};
use nativeui_platform::{Align, Color, Margins, NativeMaterial, Prop, WidgetId};

/// Tout ce qui peut être placé dans une interface (équivalent `QWidget`).
pub trait Widget {
    fn widget_id(&self) -> WidgetId;
}

impl<W: Widget + ?Sized> Widget for &W {
    fn widget_id(&self) -> WidgetId {
        (**self).widget_id()
    }
}

/// Méthodes communes à tous les widgets.
pub trait WidgetExt: Widget {
    fn set_visible(&self, v: bool) {
        ctx().set(self.widget_id(), Prop::Visible(v));
    }
    fn show(&self) {
        self.set_visible(true);
    }
    fn hide(&self) {
        self.set_visible(false);
    }
    fn set_enabled(&self, v: bool) {
        ctx().set(self.widget_id(), Prop::Enabled(v));
    }
    fn set_tool_tip(&self, text: &str) {
        ctx().set(self.widget_id(), Prop::Tooltip(text.into()));
    }
    /// Marges extérieures (gauche, haut, droite, bas — ordre Qt).
    fn set_contents_margins(&self, left: i32, top: i32, right: i32, bottom: i32) {
        ctx().set(self.widget_id(), Prop::Margins(Margins::new(top, right, bottom, left)));
    }
    fn set_margins(&self, m: Margins) {
        ctx().set(self.widget_id(), Prop::Margins(m));
    }
    fn set_hexpand(&self, v: bool) {
        ctx().set(self.widget_id(), Prop::HExpand(v));
    }
    fn set_vexpand(&self, v: bool) {
        ctx().set(self.widget_id(), Prop::VExpand(v));
    }
    fn set_alignment(&self, horizontal: Align, vertical: Align) {
        ctx().set(self.widget_id(), Prop::HAlign(horizontal));
        ctx().set(self.widget_id(), Prop::VAlign(vertical));
    }
    fn set_halign(&self, a: Align) {
        ctx().set(self.widget_id(), Prop::HAlign(a));
    }
    fn set_valign(&self, a: Align) {
        ctx().set(self.widget_id(), Prop::VAlign(a));
    }
    fn set_minimum_size(&self, width: i32, height: i32) {
        ctx().set(self.widget_id(), Prop::MinSize { width, height });
    }
    fn set_fixed_width(&self, width: i32) {
        ctx().set(self.widget_id(), Prop::MinSize { width, height: -1 });
    }
    /// Applique un matériau (verre, Mica…) ; renvoie celui retenu sur cet OS.
    fn set_material(&self, material: Material) -> NativeMaterial {
        ctx().set_material(self.widget_id(), &material)
    }
    fn set_tint(&self, color: Option<Color>) {
        ctx().set(self.widget_id(), Prop::Tint(color));
    }
    /// Classe de style propre au backend (échappatoire).
    fn add_style_class(&self, class: &str) {
        ctx().set(self.widget_id(), Prop::StyleClass(class.into()));
    }
    fn bind_visible(&self, p: &Property<bool>) {
        bind(self.widget_id(), p, |v| Prop::Visible(*v));
    }
    fn bind_enabled(&self, p: &Property<bool>) {
        bind(self.widget_id(), p, |v| Prop::Enabled(*v));
    }
    /// Détruit le widget et ses enfants (`QObject::deleteLater`).
    fn delete_later(&self) {
        ctx().destroy(self.widget_id());
    }
}

impl<W: Widget + ?Sized> WidgetExt for W {}

pub(crate) fn ctx() -> Context {
    Context::current()
}

/// Lie une propriété à une propriété native ; la liaison meurt avec le widget.
pub(crate) fn bind<T: Clone + PartialEq + 'static>(
    id: WidgetId,
    p: &Property<T>,
    to_prop: impl Fn(&T) -> Prop + 'static,
) {
    let c = ctx();
    let c2 = c.clone();
    let conn = p.observe(move |v| c2.set(id, to_prop(v)));
    c.own(id, conn);
}

macro_rules! impl_widget {
    ($($t:ty),* $(,)?) => {
        $(impl $crate::widget::Widget for $t {
            fn widget_id(&self) -> nativeui_platform::WidgetId { self.id }
        })*
    };
}
pub(crate) use impl_widget;
