//! Services du système : impression, partage, raccourcis globaux,
//! informations sur la machine.

use std::path::PathBuf;

use crate::Rect;

/// Ce qu'une application confie au partage du système
/// ([`Capability::Share`](crate::Capability::Share)).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ShareContent {
    /// Titre de la feuille de partage, quand le système en montre un.
    pub title: String,
    /// Texte partagé.
    pub text: Option<String>,
    /// Adresse partagée.
    pub url: Option<String>,
    /// Fichiers partagés, qui doivent exister pendant tout le partage.
    pub files: Vec<PathBuf>,
}

/// Raccourci actif même quand l'application est en arrière-plan, rendu par
/// [`Backend::register_global_shortcut`](crate::Backend::register_global_shortcut).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GlobalShortcutToken(pub u64);

/// Un écran, en pixels logiques dans l'espace commun à tous les écrans.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Screen {
    /// Place et taille.
    pub bounds: Rect,
    /// Pixels physiques par pixel logique.
    pub scale: f64,
    /// Images par seconde, si le système le dit.
    pub refresh_rate: Option<f64>,
}

/// La machine et le système
/// ([`Backend::system_info`](crate::Backend::system_info)).
#[derive(Clone, PartialEq, Debug, Default)]
#[non_exhaustive]
pub struct SystemInfo {
    /// Nom du système tel qu'il se présente : « Ubuntu 24.04 LTS », « iOS ».
    pub os_name: String,
    /// Architecture du programme : « x86_64 », « aarch64 ».
    pub architecture: String,
    /// Modèle de l'appareil : « Pixel 9 », « iPhone ». `None` si inconnu.
    pub device_model: Option<String>,
    /// Cœurs utilisables par le programme.
    pub cpu_count: usize,
    /// Mémoire vive installée, en octets. `None` si inconnue.
    pub memory_bytes: Option<u64>,
    /// Écrans branchés ; vide si le backend ne sait pas les lister.
    pub screens: Vec<Screen>,
}

impl SystemInfo {
    /// Ce que la bibliothèque standard connaît, à compléter par le backend.
    pub fn basic(os_name: impl Into<String>) -> Self {
        Self {
            os_name: os_name.into(),
            architecture: std::env::consts::ARCH.into(),
            cpu_count: std::thread::available_parallelism().map_or(1, |n| n.get()),
            ..Self::default()
        }
    }
}
