//! Types valeur simples (DTO) partagés par toutes les couches.

use std::fmt;

/// Identifiant opaque d'un widget, attribué par la couche métier.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(pub u64);

impl fmt::Debug for WidgetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// Couleur RGBA 8 bits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// `Color::hex("#3584e4")`, `"#3584e4cc"`, `"3584e4"`.
    pub fn hex(s: &str) -> Self {
        let s = s.trim_start_matches('#');
        let p = |i: usize| u8::from_str_radix(s.get(i..i + 2).unwrap_or("ff"), 16).unwrap_or(255);
        Self { r: p(0), g: p(2), b: p(4), a: if s.len() >= 8 { p(6) } else { 255 } }
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// Notation CSS `rgba(r,g,b,a)` — utile aux backends basés sur CSS.
    pub fn to_css(self) -> String {
        format!("rgba({},{},{},{:.3})", self.r, self.g, self.b, self.a as f32 / 255.0)
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Margins {
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub left: i32,
}

impl Margins {
    pub const fn all(v: i32) -> Self {
        Self { top: v, right: v, bottom: v, left: v }
    }
    pub const fn symmetric(vertical: i32, horizontal: i32) -> Self {
        Self { top: vertical, right: horizontal, bottom: vertical, left: horizontal }
    }
    pub const fn new(top: i32, right: i32, bottom: i32, left: i32) -> Self {
        Self { top, right, bottom, left }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    #[default]
    Fill,
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ColorScheme {
    /// Suit le réglage du système.
    #[default]
    System,
    Light,
    Dark,
}

/// Rôle typographique — chaque backend le traduit vers la typo du système
/// (Adwaita `title-1`, Fluent `TitleTextBlockStyle`, AppKit `.largeTitle`…).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TextStyle {
    LargeTitle,
    Title,
    Heading,
    #[default]
    Body,
    Caption,
    /// Chiffres à chasse fixe (tableaux de bord).
    Numeric,
    Monospace,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ButtonStyle {
    #[default]
    Standard,
    /// Action principale (couleur d'accent).
    Accent,
    /// Sans fond (barre latérale, barres d'outils).
    Flat,
    Destructive,
    /// Bouton en verre (Liquid Glass sur macOS 26 ; bouton standard ailleurs).
    Glass,
}

/// Ton sémantique (badges, textes d'état).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Error,
    Dim,
}
