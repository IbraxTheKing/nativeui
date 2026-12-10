//! Petits utilitaires XAML : conversions de types, ressources de thème,
//! accès aux interfaces WinRT (les liaisons « minimales » exposent les
//! méthodes sur les interfaces, pas sur les classes).

use windows_collections::{IMap, IVector};
use windows_core::{IInspectable, Interface, Result};

use nativeui_platform::{Align, Color, Margins};

use crate::bindings::*;

/// Chaîne encapsulée par le système (`PropertyValue.CreateString`).
pub(crate) fn boxed(s: &str) -> Result<IInspectable> {
    PropertyValue::CreateString(s)
}

pub(crate) fn thickness(m: Margins) -> Thickness {
    Thickness {
        left: m.left as f64,
        top: m.top as f64,
        right: m.right as f64,
        bottom: m.bottom as f64,
    }
}

#[allow(dead_code)]
pub(crate) fn uniform(v: f64) -> Thickness {
    Thickness {
        left: v,
        top: v,
        right: v,
        bottom: v,
    }
}

pub(crate) fn corner(r: f64) -> CornerRadius {
    CornerRadius {
        top_left: r,
        top_right: r,
        bottom_right: r,
        bottom_left: r,
    }
}

pub(crate) fn star(v: f64) -> GridLength {
    GridLength {
        value: v,
        grid_unit_type: GridUnitType::Star,
    }
}

pub(crate) fn auto() -> GridLength {
    GridLength {
        value: 1.0,
        grid_unit_type: GridUnitType::Auto,
    }
}

pub(crate) fn win_color(c: Color) -> crate::bindings::Color {
    crate::bindings::Color {
        a: c.a,
        r: c.r,
        g: c.g,
        b: c.b,
    }
}

pub(crate) fn halign(a: Align) -> HorizontalAlignment {
    match a {
        Align::Fill => HorizontalAlignment::Stretch,
        Align::Start => HorizontalAlignment::Left,
        Align::Center => HorizontalAlignment::Center,
        Align::End => HorizontalAlignment::Right,
    }
}

pub(crate) fn valign(a: Align) -> VerticalAlignment {
    match a {
        Align::Fill => VerticalAlignment::Stretch,
        Align::Start => VerticalAlignment::Top,
        Align::Center => VerticalAlignment::Center,
        Align::End => VerticalAlignment::Bottom,
    }
}

pub(crate) fn fe(x: &impl Interface) -> Result<IFrameworkElement> {
    x.cast()
}

pub(crate) fn ui(x: &impl Interface) -> Result<IUIElement> {
    x.cast()
}

/// Enfants d'un `Panel` (Grid, StackPanel) sous forme de vecteur.
pub(crate) fn children(panel: &impl Interface) -> Result<IVector<UIElement>> {
    panel.cast::<IPanel>()?.Children()?.cast()
}

/// Ajoute un élément à la fin d'un `Panel`.
pub(crate) fn append(panel: &impl Interface, child: &impl Interface) -> Result<()> {
    children(panel)?.Append(&child.cast::<UIElement>()?)
}

/// Retire un élément d'un `Panel` s'il s'y trouve.
pub(crate) fn detach(panel: &impl Interface, child: &impl Interface) -> Result<()> {
    let v = children(panel)?;
    let c = child.cast::<UIElement>()?;
    let mut index = 0u32;
    if v.IndexOf(&c, &mut index)? {
        v.RemoveAt(index)?;
    }
    Ok(())
}

pub(crate) fn clear_children(panel: &impl Interface) -> Result<()> {
    children(panel)?.Clear()
}

/// Éléments d'un `ItemsControl` (ComboBox, ListView, NavigationView…).
pub(crate) fn items(control: &impl Interface) -> Result<IVector<IInspectable>> {
    control.cast::<IItemsControl>()?.Items()?.cast()
}

/// Ressource de l'application (styles NativeUI, pinceaux de thème).
pub(crate) fn resource(key: &str) -> Option<IInspectable> {
    let app = Application::Current().ok()?;
    let dict = app.cast::<IApplication>().ok()?.Resources().ok()?;
    let map: IMap<IInspectable, IInspectable> = dict.cast().ok()?;
    let k = boxed(key).ok()?;
    if map.HasKey(&k).ok()? {
        map.Lookup(&k).ok()
    } else {
        None
    }
}

pub(crate) fn style(key: &str) -> Option<Style> {
    resource(key).and_then(|r| r.cast().ok())
}

pub(crate) fn brush(key: &str) -> Option<Brush> {
    resource(key).and_then(|r| r.cast().ok())
}

pub(crate) fn solid(c: Color) -> Result<Brush> {
    let b = SolidColorBrush::new()?;
    b.cast::<ISolidColorBrush>()?.SetColor(win_color(c))?;
    b.cast()
}

pub(crate) fn transparent() -> Result<Brush> {
    solid(Color::rgba(0, 0, 0, 0))
}

/// Applique (ou retire) un style nommé du dictionnaire NativeUI.
pub(crate) fn set_style(el: &impl Interface, key: Option<&str>) -> Result<()> {
    let fe = fe(el)?;
    match key.and_then(style) {
        Some(s) => fe.SetStyle(&s),
        None => fe
            .cast::<IDependencyObject>()?
            .ClearValue(&FrameworkElement::StyleProperty()?),
    }
}

pub(crate) fn font_family(name: &str) -> Result<FontFamily> {
    FontFamily::CreateInstanceWithName(name)
}

pub(crate) fn icon(glyph: char, size: f64) -> Result<FontIcon> {
    let i = FontIcon::new()?;
    let fi = i.cast::<IFontIcon>()?;
    fi.SetGlyph(&glyph.to_string())?;
    fi.SetFontSize(size)?;
    Ok(i)
}

pub(crate) fn text_block(text: &str) -> Result<TextBlock> {
    let t = TextBlock::new()?;
    t.cast::<ITextBlock>()?.SetText(text)?;
    Ok(t)
}

/// Identité COM (pour comparer deux références au même objet).
pub(crate) fn same(a: &impl Interface, b: &impl Interface) -> bool {
    match (
        a.cast::<windows_core::IUnknown>(),
        b.cast::<windows_core::IUnknown>(),
    ) {
        (Ok(x), Ok(y)) => x.as_raw() == y.as_raw(),
        _ => false,
    }
}

/// Collection de transitions XAML (`TransitionCollection`).
pub(crate) fn transitions(list: &[Transition]) -> Result<TransitionCollection> {
    let c = TransitionCollection::new()?;
    let v: windows_collections::IVector<Transition> = c.cast()?;
    for t in list {
        v.Append(t)?;
    }
    Ok(c)
}
