//! Propriétés qu'un outil peut changer dans l'application en marche : celles
//! dont la valeur se remplace sans casser la structure ni la logique.

use nativeui_platform::*;
use serde_json::{json, Value};

const ALIGNS: [Align; 4] = [Align::Fill, Align::Start, Align::Center, Align::End];
const TONES: [Tone; 6] = [Tone::Neutral, Tone::Accent, Tone::Success, Tone::Warning, Tone::Error, Tone::Dim];
const TEXT_STYLES: [TextStyle; 9] = [
    TextStyle::LargeTitle,
    TextStyle::Title,
    TextStyle::Heading,
    TextStyle::Body,
    TextStyle::Caption,
    TextStyle::Numeric,
    TextStyle::Monospace,
    TextStyle::Display,
    TextStyle::Strong,
];
const BUTTON_STYLES: [ButtonStyle; 7] =
    [ButtonStyle::Standard, ButtonStyle::Accent, ButtonStyle::Flat, ButtonStyle::Destructive, ButtonStyle::Glass, ButtonStyle::Link, ButtonStyle::Tonal];

/// Réglables sur tout widget, même quand l'application n'en a rien dit.
pub const COMMON: [&str; 9] = ["Visible", "Enabled", "HExpand", "VExpand", "HAlign", "VAlign", "Margins", "MinSize", "Opacity"];

fn names<T: std::fmt::Debug>(all: &[T]) -> Value {
    json!({ "type": "choice", "options": all.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>() })
}

/// Éditeur qui convient à la propriété ; `None` : en lecture seule.
pub fn editor(name: &str) -> Option<Value> {
    Some(match name {
        "Text" | "Title" | "Subtitle" | "Placeholder" | "Tooltip" | "PageTitle" | "AccessibleName" | "AccessibleDescription" => json!({"type": "text"}),
        "Visible" | "Enabled" | "HExpand" | "VExpand" | "Checked" | "Wrap" | "Elided" | "Compact" | "Homogeneous" | "Expanded" | "Selectable" => json!({"type": "boolean"}),
        "Spacing" | "RowSpacing" | "ColumnSpacing" | "CornerRadius" | "IconSize" | "MaxWidth" => json!({"type": "integer", "min": 0, "max": 10_000}),
        "Value" => json!({"type": "number"}),
        "Opacity" => json!({"type": "number", "min": 0, "max": 1}),
        // Haut, droite, bas, gauche.
        "Margins" | "Padding" => json!({"type": "integers", "count": 4, "min": 0, "max": 10_000}),
        // Largeur, hauteur ; -1 : sans minimum.
        "MinSize" => json!({"type": "integers", "count": 2, "min": -1, "max": 10_000}),
        "HAlign" | "VAlign" => names(&ALIGNS),
        "Tone" => names(&TONES),
        "TextStyle" => names(&TEXT_STYLES),
        "ButtonStyle" => names(&BUTTON_STYLES),
        "Icon" => json!({"type": "icon"}),
        "Foreground" | "Background" => json!({"type": "color"}),
        _ => return None,
    })
}

/// La propriété, si la valeur lui convient.
pub fn parse(name: &str, v: &Value) -> Result<Prop, String> {
    let editor = editor(name).ok_or_else(|| format!("{name} ne se modifie pas à chaud"))?;
    let wrong = || format!("{name} : valeur {v} refusée");
    let text = || v.as_str().map(String::from).ok_or_else(wrong);
    let flag = || v.as_bool().ok_or_else(wrong);
    let within = |n: f64| n.is_finite() && editor["min"].as_f64().is_none_or(|m| n >= m) && editor["max"].as_f64().is_none_or(|m| n <= m);
    let number = || v.as_f64().filter(|n| within(*n)).ok_or_else(wrong);
    let int_of = |v: &Value| v.as_i64().filter(|n| within(*n as f64)).map(|n| n as i32).ok_or_else(wrong);
    let int = || int_of(v);
    let ints = |count| -> Result<Vec<i32>, String> {
        let list = v.as_array().filter(|l| l.len() == count).ok_or_else(wrong)?;
        list.iter().map(int_of).collect()
    };
    let margins = || ints(4).map(|m| Margins { top: m[0], right: m[1], bottom: m[2], left: m[3] });
    let color = || match v {
        Value::Null => Ok(None),
        Value::String(s) => parse_color(s).map(Some).ok_or_else(wrong),
        _ => Err(wrong()),
    };
    Ok(match name {
        "Text" => Prop::Text(text()?),
        "Title" => Prop::Title(text()?),
        "Subtitle" => Prop::Subtitle(text()?),
        "Placeholder" => Prop::Placeholder(text()?),
        "Tooltip" => Prop::Tooltip(text()?),
        "PageTitle" => Prop::PageTitle(text()?),
        "AccessibleName" => Prop::AccessibleName(text()?),
        "AccessibleDescription" => Prop::AccessibleDescription(text()?),
        "Visible" => Prop::Visible(flag()?),
        "Enabled" => Prop::Enabled(flag()?),
        "HExpand" => Prop::HExpand(flag()?),
        "VExpand" => Prop::VExpand(flag()?),
        "Checked" => Prop::Checked(flag()?),
        "Wrap" => Prop::Wrap(flag()?),
        "Elided" => Prop::Elided(flag()?),
        "Compact" => Prop::Compact(flag()?),
        "Homogeneous" => Prop::Homogeneous(flag()?),
        "Expanded" => Prop::Expanded(flag()?),
        "Selectable" => Prop::Selectable(flag()?),
        "Spacing" => Prop::Spacing(int()?),
        "RowSpacing" => Prop::RowSpacing(int()?),
        "ColumnSpacing" => Prop::ColumnSpacing(int()?),
        "CornerRadius" => Prop::CornerRadius(int()?),
        "IconSize" => Prop::IconSize(int()?),
        "MaxWidth" => Prop::MaxWidth(int()?),
        "Value" => Prop::Value(number()?),
        "Opacity" => Prop::Opacity(number()?),
        "Margins" => Prop::Margins(margins()?),
        "Padding" => Prop::Padding(margins()?),
        "MinSize" => ints(2).map(|s| Prop::MinSize { width: s[0], height: s[1] })?,
        "HAlign" => Prop::HAlign(one_of(&ALIGNS, v).ok_or_else(wrong)?),
        "VAlign" => Prop::VAlign(one_of(&ALIGNS, v).ok_or_else(wrong)?),
        "Tone" => Prop::Tone(one_of(&TONES, v).ok_or_else(wrong)?),
        "TextStyle" => Prop::TextStyle(one_of(&TEXT_STYLES, v).ok_or_else(wrong)?),
        "ButtonStyle" => Prop::ButtonStyle(one_of(&BUTTON_STYLES, v).ok_or_else(wrong)?),
        "Icon" => Prop::Icon(v.as_str().and_then(StandardIcon::from_name).ok_or_else(wrong)?),
        "Foreground" => Prop::Foreground(color()?),
        "Background" => Prop::Background(color()?),
        _ => return Err(wrong()),
    })
}

fn one_of<T: Copy + std::fmt::Debug>(all: &[T], v: &Value) -> Option<T> {
    let name = v.as_str()?;
    all.iter().copied().find(|a| format!("{a:?}") == name)
}

/// `#rrggbb` ou `#rrggbbaa`.
fn parse_color(s: &str) -> Option<Color> {
    let hex = s.strip_prefix('#').filter(|h| h.is_ascii() && matches!(h.len(), 6 | 8))?;
    let at = |i: usize| hex.get(i..i + 2).map_or(Some(255), |h| u8::from_str_radix(h, 16).ok());
    Some(Color { r: at(0)?, g: at(2)?, b: at(4)?, a: at(6)? })
}

/// L'inverse, pour montrer une couleur comme on l'écrit.
pub fn color_text(c: Color) -> String {
    if c.a == 255 { format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b) } else { format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a) }
}

/// Valeur de départ d'une propriété commune que l'application n'a pas donnée.
pub fn default_of(name: &str) -> Option<Prop> {
    Some(match name {
        "Visible" => Prop::Visible(true),
        "Enabled" => Prop::Enabled(true),
        "Margins" => Prop::Margins(Margins::all(0)),
        "MinSize" => Prop::MinSize { width: -1, height: -1 },
        "Opacity" => Prop::Opacity(1.0),
        "HAlign" => Prop::HAlign(Align::Fill),
        "VAlign" => Prop::VAlign(Align::Fill),
        _ => return None,
    })
}
