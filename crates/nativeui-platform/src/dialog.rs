//! Boîtes de dialogue, sélecteurs de fichiers et opérations de fichiers du
//! système.
//!
//! | Élément     | Windows 11 (WinUI 3)          | macOS (AppKit)                   | GNOME (libadwaita)              |
//! |-------------|-------------------------------|----------------------------------|---------------------------------|
//! | Dialogue    | `ContentDialog`               | `NSAlert` (feuille)              | `AdwAlertDialog`                |
//! | Fichiers    | `IFileOpenDialog` / `IFileSaveDialog` | `NSOpenPanel` / `NSSavePanel` | `GtkFileDialog` (portail)  |
//! | Corbeille   | `SHFileOperationW` (annulable) | `NSFileManager.trashItem`       | `g_file_trash`                  |
//! | Révéler     | Explorateur (`/select`)       | Finder (`activateFileViewer…`)   | `GtkFileLauncher`               |

use std::path::PathBuf;

/// Gravité d'un dialogue (icône et ton selon l'OS).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[allow(missing_docs)]
pub enum DialogKind {
    #[default]
    Info,
    Question,
    Warning,
    Error,
}

/// Rôle d'un bouton : chaque backend en déduit l'ordre, la touche Entrée ou
/// Échap et l'apparence (bouton suggéré, destructif) selon la convention de
/// l'OS.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ButtonRole {
    /// Action recommandée (Entrée).
    Default,
    /// Bouton ordinaire.
    #[default]
    Normal,
    /// Action qui perd des données (« Ne pas enregistrer », « Supprimer »).
    Destructive,
    /// Renonce (Échap, fermeture du dialogue).
    Cancel,
}

#[derive(Clone, PartialEq, Debug)]
#[allow(missing_docs)]
pub struct DialogButton {
    pub label: String,
    pub role: ButtonRole,
}

/// Champ de saisie d'un dialogue (nom d'un fichier…).
#[derive(Clone, PartialEq, Debug, Default)]
#[allow(missing_docs)]
pub struct DialogInput {
    pub text: String,
    pub placeholder: String,
    /// Texte présélectionné, en caractères (`début..fin`) ; `None` : tout.
    pub selection: Option<(usize, usize)>,
}

/// Dialogue modal attaché à une fenêtre.
///
/// Les boutons sont donnés du plus recommandé au moins recommandé, le bouton
/// `Cancel` en dernier ; le backend les range selon l'OS (Annuler à gauche
/// sous GNOME, à droite sous Windows, « Ne pas enregistrer » à l'écart sous
/// macOS). Trois boutons au plus (limite de `ContentDialog`).
#[derive(Clone, PartialEq, Debug, Default)]
#[allow(missing_docs)]
pub struct Dialog {
    pub kind: DialogKind,
    pub title: String,
    pub message: String,
    pub buttons: Vec<DialogButton>,
    pub input: Option<DialogInput>,
}

/// Réponse d'un dialogue : indice du bouton choisi dans `Dialog::buttons`
/// (`None` : fermé sans choix, équivaut à Annuler) et texte saisi.
#[derive(Clone, PartialEq, Debug, Default)]
#[allow(missing_docs)]
pub struct DialogResponse {
    pub button: Option<usize>,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[allow(missing_docs)]
pub enum FileDialogMode {
    #[default]
    OpenFile,
    OpenFiles,
    OpenFolder,
    Save,
}

/// Sélecteur de fichiers ou de dossiers du système.
#[derive(Clone, PartialEq, Debug, Default)]
#[allow(missing_docs)]
pub struct FileDialog {
    pub mode: FileDialogMode,
    pub title: String,
    /// Dossier affiché à l'ouverture.
    pub directory: Option<PathBuf>,
    /// Nom proposé (enregistrement).
    pub file_name: Option<String>,
    /// Libellé du bouton d'acceptation (« Ouvrir », « Choisir »…).
    pub accept_label: Option<String>,
    /// Types de fichiers proposés (tous si vide).
    pub filters: Vec<crate::FileFilter>,
}
