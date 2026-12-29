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
    /// Rouge.
    pub r: u8,
    /// Vert.
    pub g: u8,
    /// Bleu.
    pub b: u8,
    /// Opacité : 0 transparent, 255 opaque.
    pub a: u8,
}

impl Color {
    /// Couleur opaque.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Couleur avec opacité.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// `Color::hex("#3584e4")`, `"#3584e4cc"`, `"3584e4"`.
    pub fn hex(s: &str) -> Self {
        let s = s.trim_start_matches('#');
        let p = |i: usize| u8::from_str_radix(s.get(i..i + 2).unwrap_or("ff"), 16).unwrap_or(255);
        Self {
            r: p(0),
            g: p(2),
            b: p(4),
            a: if s.len() >= 8 { p(6) } else { 255 },
        }
    }

    /// Même couleur, autre opacité.
    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// Notation CSS `rgba(r,g,b,a)` — utile aux backends basés sur CSS.
    pub fn to_css(self) -> String {
        format!(
            "rgba({},{},{},{:.3})",
            self.r,
            self.g,
            self.b,
            self.a as f32 / 255.0
        )
    }

    /// Écriture hexadécimale (`#RRGGBB`).
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Mélange linéaire (sRGB) : `t = 0` → `self`, `t = 1` → `other`.
    pub fn mix(self, other: Color, t: f64) -> Color {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| {
            (a as f64 + (b as f64 - a as f64) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Color {
            r: m(self.r, other.r),
            g: m(self.g, other.g),
            b: m(self.b, other.b),
            a: m(self.a, other.a),
        }
    }

    /// Luminance relative (WCAG), 0…1.
    pub fn luminance(self) -> f64 {
        let c = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * c(self.r) + 0.7152 * c(self.g) + 0.0722 * c(self.b)
    }

    /// Composantes 0…1.
    pub fn to_f32(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    /// Depuis HSL (h en degrés, s et l en 0…1).
    pub fn hsl(h: f64, s: f64, l: f64) -> Color {
        let h = h.rem_euclid(360.0) / 360.0;
        let q = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let p = 2.0 * l - q;
        let f = |mut t: f64| {
            if t < 0.0 {
                t += 1.0
            }
            if t > 1.0 {
                t -= 1.0
            }
            let v = if t < 1.0 / 6.0 {
                p + (q - p) * 6.0 * t
            } else if t < 0.5 {
                q
            } else if t < 2.0 / 3.0 {
                p + (q - p) * (2.0 / 3.0 - t) * 6.0
            } else {
                p
            };
            (v * 255.0).round().clamp(0.0, 255.0) as u8
        };
        Color::rgb(f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
    }
}

/// Marges, en pixels logiques.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[allow(missing_docs)]
pub struct Margins {
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub left: i32,
}

impl Margins {
    /// Même marge des quatre côtés.
    pub const fn all(v: i32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }
    /// Marges égales deux à deux.
    pub const fn symmetric(vertical: i32, horizontal: i32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }
    /// Construit des marges.
    pub const fn new(top: i32, right: i32, bottom: i32, left: i32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}

/// Taille, en pixels logiques.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[allow(missing_docs)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// Sens d'une disposition.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Orientation {
    /// De gauche à droite.
    Horizontal,
    /// De haut en bas.
    Vertical,
}

/// Place d'un widget dans l'espace qu'on lui donne.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    /// Occupe tout l'espace.
    #[default]
    Fill,
    /// Au début : à gauche ou en haut.
    Start,
    /// Au centre.
    Center,
    /// À la fin : à droite ou en bas.
    End,
}

/// Thème clair ou sombre.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ColorScheme {
    /// Suit le réglage du système.
    #[default]
    System,
    /// Toujours clair.
    Light,
    /// Toujours sombre.
    Dark,
}

/// Rôle typographique — chaque backend le traduit vers la typo du système
/// (Adwaita `title-1`, Fluent `TitleTextBlockStyle`, AppKit `.largeTitle`…).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum TextStyle {
    /// Grand titre de page.
    LargeTitle,
    /// Titre.
    Title,
    /// Intertitre.
    Heading,
    /// Texte courant.
    #[default]
    Body,
    /// Légende.
    Caption,
    /// Chiffres à chasse fixe (tableaux de bord).
    Numeric,
    /// Chasse fixe.
    Monospace,
    /// Très grands chiffres (température d'une salle, cadran).
    Display,
    /// Texte secondaire en gras (titre de carte, de ligne).
    Strong,
}

/// Apparence d'un bouton.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum ButtonStyle {
    /// Bouton ordinaire du système.
    #[default]
    Standard,
    /// Action principale (couleur d'accent).
    Accent,
    /// Sans fond (barre latérale, barres d'outils).
    Flat,
    /// Action qui détruit des données.
    Destructive,
    /// Bouton en verre (Liquid Glass sur macOS 26 ; bouton standard ailleurs).
    Glass,
    /// Lien (`HyperlinkButton`, bouton lien GNOME, `NSButton` inline).
    Link,
    /// Bouton « tonal » : fond léger (boutons secondaires de page).
    Tonal,
}

/// Ton sémantique (badges, textes d'état).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum Tone {
    /// Couleur ordinaire du texte.
    #[default]
    Neutral,
    /// Couleur d'accent.
    Accent,
    /// Réussite.
    Success,
    /// Avertissement.
    Warning,
    /// Erreur.
    Error,
    /// Texte secondaire.
    Dim,
}
