//! Apparence commune à tous les OS (facultative).
//!
//! Par défaut, chaque backend utilise les icônes et la police de son système.
//! Une application qui veut la même apparence partout (un IDE, par exemple)
//! choisit ici, **avant** `Application::new`, le jeu d'icônes embarqué et ses
//! propres polices. Les contrôles restent ceux de l'OS : seuls leurs
//! glyphes et leur police changent.

use std::path::PathBuf;
use std::sync::Mutex;

/// Jeu d'icônes utilisé pour les [`StandardIcon`](crate::StandardIcon).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum IconSet {
    /// Icônes du système : Adwaita, Segoe Fluent Icons, SF Symbols.
    #[default]
    System,
    /// Icônes embarquées dans NativeUI (Phosphor), identiques sur tous les OS.
    Bundled,
}

/// Choix d'apparence commune.
#[derive(Clone, Debug, Default)]
pub struct Look {
    pub icon_set: IconSet,
    /// Fichiers de police (TTF/OTF) chargés pour l'application seule.
    pub font_files: Vec<PathBuf>,
    /// Police de l'interface (famille, taille en points) ; `None` = police du système.
    pub ui_font: Option<(String, f32)>,
}

static LOOK: Mutex<Option<Look>> = Mutex::new(None);

/// Fixe l'apparence commune. À appeler avant la création du backend.
pub fn set_look(look: Look) {
    *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = Some(look);
}

/// Apparence commune en vigueur.
pub fn look() -> Look {
    LOOK.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// Jeu d'icônes en vigueur.
pub fn icon_set() -> IconSet {
    LOOK.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|l| l.icon_set).unwrap_or_default()
}
