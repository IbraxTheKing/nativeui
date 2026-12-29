//! Dialogues à contenu, arborescences, fichiers, apparence et animations :
//! décrits une fois, rendus par le contrôle natif de chaque système.
//!
//! | Élément          | Windows 11 (WinUI 3)              | macOS (AppKit)                  | GNOME (libadwaita)            |
//! |------------------|-----------------------------------|---------------------------------|-------------------------------|
//! | Dialogue         | `ContentDialog`                   | feuille (`beginSheet`)          | `AdwDialog`                   |
//! | Popover          | `Flyout`                          | `NSPopover`                     | `GtkPopover`                  |
//! | Arborescence     | `TreeView` (glisser-déposer)      | `NSOutlineView`                 | `GtkListBox` à niveaux        |
//! | Message éphémère | `InfoBar` (dans la fenêtre)       | bandeau                         | `AdwToast`                    |

use crate::{ButtonRole, Color, StandardIcon, Tone};

/// Bouton d'un dialogue à contenu ([`WidgetKind::Dialog`](crate::WidgetKind)).
#[derive(Clone, PartialEq, Debug)]
pub struct ContentButton {
    /// Identifiant renvoyé par le dialogue.
    pub id: String,
    /// Texte.
    pub label: String,
    /// Rôle : place et apparence selon le système.
    pub role: ButtonRole,
    /// Peut-on l'activer ?
    pub enabled: bool,
}

impl ContentButton {
    /// Bouton actif.
    pub fn new(id: &str, label: &str, role: ButtonRole) -> Self {
        Self { id: id.into(), label: label.into(), role, enabled: true }
    }
}

/// Nœud d'une arborescence, donnée à plat : chaque nœud désigne son parent.
#[derive(Clone, PartialEq, Debug)]
pub struct TreeItem {
    /// Identifiant, unique dans l'arborescence.
    pub id: u64,
    /// Identifiant du parent ; `None` : racine.
    pub parent: Option<u64>,
    /// Texte principal.
    pub title: String,
    /// Texte secondaire.
    pub subtitle: Option<String>,
    /// Icône.
    pub icon: Option<StandardIcon>,
    /// Pastille à droite (température, état).
    pub badge: Option<(String, Tone)>,
    /// Déplié à l'affichage.
    pub expanded: bool,
    /// Peut être déplacé par glisser-déposer.
    pub draggable: bool,
    /// Accepte des enfants déposés.
    pub drop_target: bool,
}

/// Raccourci clavier de fenêtre.
#[derive(Clone, PartialEq, Debug)]
pub struct FileFilter {
    /// Nom affiché (« Images »).
    pub name: String,
    /// Extensions sans point (« png », « jpg »).
    pub extensions: Vec<String>,
}

impl FileFilter {
    /// Construit un filtre.
    pub fn new(name: &str, extensions: &[&str]) -> Self {
        Self { name: name.into(), extensions: extensions.iter().map(|s| s.to_string()).collect() }
    }
}

/// Apparence du système : thème, accent, préférences d'accessibilité.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Appearance {
    /// Thème sombre affiché (après le choix de l'app : système, clair, sombre).
    pub dark: bool,
    /// Couleur d'accent du système, s'il en a une.
    pub accent: Option<Color>,
    /// L'utilisateur demande moins d'animations.
    pub reduced_motion: bool,
    /// Contraste élevé demandé.
    pub high_contrast: bool,
}

/// Transition d'une pile de pages ([`Prop::StackTransition`](crate::Prop)).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum StackTransition {
    /// Changement de section, selon la plateforme : Frame WinUI (la page
    /// monte et apparaît), fondu GNOME, page immédiate sur macOS.
    #[default]
    Platform,
    /// Changement immédiat.
    None,
    /// Fondu enchaîné.
    Crossfade,
    /// Navigation en profondeur, selon la plateforme : la page entre par le
    /// bord et recouvre la précédente (GNOME, macOS), court glissement
    /// (WinUI).
    SlideForward,
    /// Glissement de retour.
    SlideBack,
}

/// Sens d'un geste de navigation (`UiEvent::PageSwiped`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SwipeDirection {
    /// Vers la page précédente.
    Back,
    /// Vers la page dont on vient de revenir.
    Forward,
}

/// Pages qu'un balayage à deux doigts sur le pavé tactile atteint
/// ([`Prop::SwipePages`](crate::Prop)) : index dans la pile, `None` quand il
/// n'y a rien de ce côté. L'index de la page affichée est permis (une page de
/// détail qui en remplace une autre) : rien n'est alors montré dessous.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct SwipePages {
    /// Page précédente.
    pub back: Option<usize>,
    /// Page suivante.
    pub forward: Option<usize>,
}

impl SwipePages {
    /// Page atteinte dans ce sens.
    pub fn target(self, d: SwipeDirection) -> Option<usize> {
        match d {
            SwipeDirection::Back => self.back,
            SwipeDirection::Forward => self.forward,
        }
    }
}

/// Courbe d'une animation.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum Easing {
    /// Vitesse constante.
    Linear,
    /// Décélération (entrée d'un élément) — `FastOutSlowIn` de Fluent.
    #[default]
    Decelerate,
    /// Accélération (sortie d'un élément).
    Accelerate,
    /// Standard (déplacement d'un élément déjà visible).
    Standard,
    /// Bézier cubique libre (x1, y1, x2, y2).
    Cubic(f64, f64, f64, f64),
}

impl Easing {
    /// Progression 0…1 → valeur interpolée 0…1.
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            // Courbes de Fluent 2 (Windows) — proches de celles de GNOME et d'Apple.
            Easing::Decelerate => cubic_bezier(0.0, 0.0, 0.0, 1.0, t),
            Easing::Accelerate => cubic_bezier(1.0, 0.0, 1.0, 1.0, t),
            Easing::Standard => cubic_bezier(0.8, 0.0, 0.2, 1.0, t),
            Easing::Cubic(a, b, c, d) => cubic_bezier(a, b, c, d, t),
        }
    }
}

fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, t: f64) -> f64 {
    // Résout x(s) = t par Newton puis dichotomie, renvoie y(s).
    let bx = |s: f64| 3.0 * (1.0 - s) * (1.0 - s) * s * x1 + 3.0 * (1.0 - s) * s * s * x2 + s * s * s;
    let by = |s: f64| 3.0 * (1.0 - s) * (1.0 - s) * s * y1 + 3.0 * (1.0 - s) * s * s * y2 + s * s * s;
    let dx = |s: f64| 3.0 * (1.0 - s) * (1.0 - s) * x1 + 6.0 * (1.0 - s) * s * (x2 - x1) + 3.0 * s * s * (1.0 - x2);
    let mut s = t;
    for _ in 0..8 {
        let e = bx(s) - t;
        let d = dx(s);
        if e.abs() < 1e-6 || d.abs() < 1e-6 {
            break;
        }
        s = (s - e / d).clamp(0.0, 1.0);
    }
    if (bx(s) - t).abs() > 1e-4 {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..30 {
            s = (lo + hi) / 2.0;
            if bx(s) < t {
                lo = s
            } else {
                hi = s
            }
        }
    }
    by(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_ends() {
        for e in [Easing::Linear, Easing::Decelerate, Easing::Accelerate, Easing::Standard] {
            assert!(e.apply(0.0).abs() < 1e-6);
            assert!((e.apply(1.0) - 1.0).abs() < 1e-6);
        }
        assert!(Easing::Decelerate.apply(0.5) > 0.5);
        assert!(Easing::Accelerate.apply(0.5) < 0.5);
    }
}
