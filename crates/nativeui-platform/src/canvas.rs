//! Surface de dessin (« canvas ») pour les vues dessinées par l'application :
//! éditeur de code, terminal, minimap…
//!
//! La couche métier envoie une liste d'opérations ([`DrawOp`]) qui remplace
//! la précédente ; le backend la rend avec le moteur natif de l'OS :
//!
//! | Plateforme | Widget                                  | Texte                     |
//! |------------|-----------------------------------------|---------------------------|
//! | GNOME      | `GtkDrawingArea` + `GtkIMMulticontext`   | Pango (via Cairo)         |
//! | Windows    | `Canvas` XAML dans un `UserControl`      | `TextBlock` (DirectWrite) |
//! | macOS      | `NSView` dessinée (`drawRect:`)          | Core Text (`NSAttributedString`) |
//!
//! Le texte est rendu dans **une** police (souvent monospace) dont le
//! backend mesure les dimensions ([`CanvasMetrics`]) : l'application place
//! elle-même chaque ligne. Les coordonnées sont en pixels logiques, origine
//! en haut à gauche.

use crate::{Color, FontWeight, Key, Paint, Path, Rect, Stroke, TextAlign, TextBaseline};

/// Famille de police d'un canvas.
#[derive(Clone, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum FontFamily {
    /// Police à chasse fixe de l'OS (Cascadia Mono, SF Mono, Monospace).
    #[default]
    Monospace,
    /// Police d'interface de l'OS.
    Ui,
    /// Police nommée ; repli sur la police monospace si elle est absente.
    Named(String),
}

/// Police d'un canvas : famille et taille en pixels logiques.
#[derive(Clone, PartialEq, Debug)]
pub struct CanvasFont {
    /// Famille de police.
    pub family: FontFamily,
    /// Corps, en pixels logiques.
    pub size: f32,
}

impl Default for CanvasFont {
    fn default() -> Self {
        Self {
            family: FontFamily::Monospace,
            size: 14.0,
        }
    }
}

/// Dimensions de la police d'un canvas, mesurées par le backend.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct CanvasMetrics {
    /// Avance d'un caractère (police à chasse fixe).
    pub char_width: f32,
    /// Hauteur d'une ligne (interligne de la police).
    pub line_height: f32,
    /// Distance du haut de la ligne à la ligne de base.
    pub ascent: f32,
}

/// Apparence du système, pour que les vues dessinées suivent l'OS.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CanvasAppearance {
    /// Thème sombre actif.
    pub dark: bool,
    /// Couleur d'accentuation de l'utilisateur (sélection, curseur).
    pub accent: Color,
}

impl Default for CanvasAppearance {
    fn default() -> Self {
        Self {
            dark: false,
            accent: Color::rgb(0x35, 0x84, 0xe4),
        }
    }
}

/// Opération de dessin. Les opérations sont rendues dans l'ordre.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum DrawOp {
    /// Rectangle plein.
    /// Rectangle plein.
    #[allow(missing_docs)]
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Color,
    },
    /// Texte sur une ligne ; `y` est le **haut** de la ligne (la ligne de base
    /// est à `y + ascent`).
    /// Texte dans la police du `Canvas` ; `(x, y)` est le coin haut gauche de la ligne.
    #[allow(missing_docs)]
    Text {
        x: f32,
        y: f32,
        text: String,
        color: Color,
        bold: bool,
        italic: bool,
    },
    /// Chemin vectoriel rempli et/ou tracé (voir [`crate::Drawing`]).
    /// Tracé rempli, entouré, ou les deux.
    #[allow(missing_docs)]
    Path {
        path: Path,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    },
    /// Texte positionné dans la police de l'interface, avec sa taille, sa
    /// graisse et son alignement (indépendant de la police du canvas).
    TextAt {
        /// Abscisse du point d'ancrage.
        x: f64,
        /// Ordonnée du point d'ancrage.
        y: f64,
        /// Texte, sur une ligne.
        text: String,
        /// Corps, en pixels logiques.
        size: f64,
        /// Graisse.
        weight: FontWeight,
        /// Couleur du texte.
        color: Color,
        /// Alignement horizontal par rapport à `x`.
        align: TextAlign,
        /// Alignement vertical par rapport à `y`.
        baseline: TextBaseline,
        /// Chiffres à chasse fixe (tableaux, graduations).
        tabular: bool,
    },
    /// Restreint le dessin suivant au rectangle (jusqu'au `PopClip`).
    PushClip(Rect),
    /// Retire la dernière découpe.
    PopClip,
}

/// Forme du pointeur au-dessus d'un canvas.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum CursorShape {
    /// Flèche du système.
    #[default]
    Default,
    /// Barre en I (texte).
    Text,
    /// Main (lien).
    Pointer,
}

/// Touches de modification. `primary` : Ctrl (Windows, Linux) ou ⌘ (macOS).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Modifiers {
    /// Ctrl, ou ⌘ sur macOS.
    pub primary: bool,
    /// Maj.
    pub shift: bool,
    /// Alt, ou ⌥ sur macOS.
    pub alt: bool,
}

/// Touche pressée dans un canvas qui a le focus.
///
/// Le texte tapé (lettres, accents, méthodes de saisie) arrive séparément en
/// [`crate::UiEvent::TextInput`] ; une touche de caractère n'est remontée ici
/// qu'avec `primary` ou `alt` (raccourci), jamais pour AltGr.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyEvent {
    /// Touche.
    pub key: Key,
    /// Modificateurs enfoncés.
    pub modifiers: Modifiers,
}

/// Composition en cours d'une méthode de saisie (IME : japonais, chinois,
/// coréen, touches mortes…) dans un canvas : texte provisoire à afficher au
/// curseur, souligné, tant qu'il n'est pas validé. Le texte validé arrive
/// ensuite en [`crate::UiEvent::TextInput`] ; une composition vide signifie
/// « fin de composition ». Capacité [`crate::Capability::CanvasIme`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Preedit {
    /// Texte en cours de composition ; vide quand elle est terminée.
    pub text: String,
    /// Position du curseur dans `text`, en octets (frontière de caractère).
    pub cursor: usize,
}

impl Preedit {
    /// Position donnée en unités UTF-16 (Cocoa, UIKit, Windows), ramenée à
    /// une frontière de caractère.
    pub fn from_utf16(text: impl Into<String>, utf16: usize) -> Self {
        let text = text.into();
        let mut units = 0;
        let cursor = text.char_indices().find(|(_, c)| {
            let here = units;
            units += c.len_utf16();
            here >= utf16
        });
        let cursor = cursor.map_or(text.len(), |(i, _)| i);
        Self { text, cursor }
    }

    /// Composition terminée ou annulée.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

/// Phase d'un événement de pointeur.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointerPhase {
    /// Bouton enfoncé.
    Down,
    /// Déplacement, bouton enfoncé ou non.
    Move,
    /// Bouton relâché.
    Up,
    /// Le pointeur entre dans le widget (survol).
    Enter,
    /// Le pointeur quitte le widget.
    Leave,
    /// Le geste est interrompu (capture perdue, défilement tactile).
    Cancel,
}

/// Bouton de souris.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum MouseButton {
    /// Aucun (survol).
    None,
    /// Bouton principal, gauche pour un droitier.
    Primary,
    /// Bouton du milieu.
    Middle,
    /// Bouton secondaire, droit pour un droitier.
    Secondary,
}

/// Événement de pointeur (souris, stylet, toucher) sur un canvas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointerEvent {
    /// Étape du geste.
    pub phase: PointerPhase,
    /// Abscisse dans le widget, en pixels logiques.
    pub x: f32,
    /// Ordonnée dans le widget, en pixels logiques.
    pub y: f32,
    /// Bouton concerné.
    pub button: MouseButton,
    /// Nombre de clics (1 simple, 2 double, 3 triple) pour `Down`.
    pub clicks: u8,
    /// Modificateurs enfoncés.
    pub modifiers: Modifiers,
}

#[cfg(test)]
mod tests {
    use super::Preedit;

    #[test]
    fn preedit_cursor_from_utf16() {
        let at = |text: &str, units| Preedit::from_utf16(text, units).cursor;
        assert_eq!(at("にほん", 2), 6);
        assert_eq!(at("😀に", 2), 4);
        // Au milieu d'un caractère, ou après la fin.
        assert_eq!(at("😀に", 1), 4);
        assert_eq!(at("é", 9), 2);
        assert_eq!(at("", 0), 0);
    }
}
