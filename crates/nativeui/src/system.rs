//! Dialogues, sélecteurs de fichiers et services de fichiers du système, et
//! menus contextuels.
//!
//! ```ignore
//! use nativeui::system::{self, Dialog, DialogButton, ButtonRole};
//!
//! system::show_dialog(Some(&window), Dialog {
//!     title: "Enregistrer les modifications ?".into(),
//!     buttons: vec![
//!         DialogButton { label: "Enregistrer".into(), role: ButtonRole::Default },
//!         DialogButton { label: "Ne pas enregistrer".into(), role: ButtonRole::Destructive },
//!         DialogButton { label: "Annuler".into(), role: ButtonRole::Cancel },
//!     ],
//!     ..Default::default()
//! }, |r| println!("{:?}", r.button));
//! ```

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use nativeui_platform::{PlatformError, PlatformResult, Prop, Shortcut, WidgetId};

pub use nativeui_platform::{Screen, ShareContent, SystemInfo};
pub use nativeui_platform::{
    ButtonRole, Dialog, DialogButton, DialogInput, DialogKind, DialogResponse, FileDialog, FileDialogMode,
};

use crate::widget::{ctx, Widget};
use crate::{Action, Menu};

/// Dialogue modal attaché à la fenêtre `parent` ; `done` est appelé une
/// fois le dialogue fermé (jamais pendant l'appel).
///
/// `Err` : aucun dialogue n'a été ouvert et `done` ne sera jamais appelé.
pub fn show_dialog(parent: Option<&dyn Widget>, dialog: Dialog, done: impl FnOnce(DialogResponse) + 'static) -> PlatformResult<()> {
    ctx().backend().show_dialog(parent.map(|w| w.widget_id()), dialog, Box::new(done))
}

/// Demande un texte (nom de fichier…) : `done` reçoit `Some(texte)` si
/// l'utilisateur valide, `None` s'il renonce.
pub fn ask_text(
    parent: Option<&dyn Widget>,
    title: &str,
    message: &str,
    accept: &str,
    input: DialogInput,
    done: impl FnOnce(Option<String>) + 'static,
) -> PlatformResult<()> {
    let dialog = Dialog {
        kind: DialogKind::Question,
        title: title.into(),
        message: message.into(),
        buttons: vec![
            DialogButton { label: accept.into(), role: ButtonRole::Default },
            DialogButton { label: cancel_label().into(), role: ButtonRole::Cancel },
        ],
        input: Some(input),
    };
    show_dialog(parent, dialog, move |r| done((r.button == Some(0)).then_some(r.text)))
}

/// Demande confirmation d'une action destructive : `done(true)` si
/// l'utilisateur confirme.
pub fn confirm(parent: Option<&dyn Widget>, title: &str, message: &str, accept: &str, done: impl FnOnce(bool) + 'static) -> PlatformResult<()> {
    let dialog = Dialog {
        kind: DialogKind::Warning,
        title: title.into(),
        message: message.into(),
        buttons: vec![
            DialogButton { label: accept.into(), role: ButtonRole::Destructive },
            DialogButton { label: cancel_label().into(), role: ButtonRole::Cancel },
        ],
        input: None,
    };
    show_dialog(parent, dialog, move |r| done(r.button == Some(0)))
}

/// Libellé « Annuler » de l'interface.
pub fn cancel_label() -> &'static str {
    "Annuler"
}

/// Sélecteur de fichiers ou de dossiers du système.
///
/// `Err` : aucun sélecteur n'a été ouvert et `done` ne sera jamais appelé.
pub fn show_file_dialog(parent: Option<&dyn Widget>, dialog: FileDialog, done: impl FnOnce(Vec<PathBuf>) + 'static) -> PlatformResult<()> {
    ctx().backend().show_file_dialog(parent.map(|w| w.widget_id()), dialog, Box::new(done))
}

/// Met `path` à la corbeille du système.
pub fn move_to_trash(path: &Path) -> PlatformResult<()> {
    ctx().backend().move_to_trash(path)
}

/// Montre `path` dans le gestionnaire de fichiers de l'OS.
pub fn reveal_in_file_manager(path: &Path) -> PlatformResult<()> {
    ctx().backend().reveal_in_file_manager(path)
}

// ── Partage, machine ────────────────────────────────────────────────────

/// Ouvre la feuille de partage du système (mobile, macOS et Windows).
///
/// `Ok` : elle est ouverte. Tous les systèmes ne disent pas ce que
/// l'utilisateur en a fait.
pub fn share(parent: Option<&dyn Widget>, content: &ShareContent) -> PlatformResult<()> {
    if content.text.is_none() && content.url.is_none() && content.files.is_empty() {
        return Err("rien à partager".into());
    }
    if let Some(f) = content.files.iter().find(|f| !f.exists()) {
        return Err(PlatformError::Failed(format!("{} n'existe pas", f.display())));
    }
    ctx().backend().share(parent.map(|w| w.widget_id()), content)
}

/// La machine et le système : nom, modèle, mémoire, écrans. La version du
/// système est dans [`Capabilities`](nativeui_platform::Capabilities).
pub fn info() -> SystemInfo {
    ctx().backend().system_info()
}

// ── Raccourcis globaux ──────────────────────────────────────────────────

/// Raccourci clavier actif même quand l'application est en arrière-plan ;
/// rendu au système quand cette valeur est lâchée.
#[must_use = "le raccourci est rendu dès que cette valeur est lâchée"]
pub struct GlobalShortcut {
    token: nativeui_platform::GlobalShortcutToken,
}

impl GlobalShortcut {
    /// Réserve `shortcut` (« Primary+Shift+Space »). `ready` dit ensuite si le
    /// système a accepté : un raccourci déjà pris, ou refusé par
    /// l'utilisateur, donne `Err`. `description` peut lui être montrée.
    pub fn register(
        shortcut: &str,
        description: &str,
        pressed: impl Fn() + 'static,
        ready: impl FnOnce(PlatformResult<()>) + 'static,
    ) -> PlatformResult<Self> {
        let s = Shortcut::parse(shortcut).ok_or_else(|| PlatformError::Failed(format!("raccourci invalide : {shortcut:?}")))?;
        let token = ctx().backend().register_global_shortcut(&s, description, Rc::new(pressed), Box::new(ready))?;
        Ok(Self { token })
    }
}

impl Drop for GlobalShortcut {
    fn drop(&mut self) {
        if let Some(c) = nativeui_core::Context::try_current() {
            c.backend().unregister_global_shortcut(self.token);
        }
    }
}

// ── Fichiers temporaires ────────────────────────────────────────────────

/// Fichier temporaire, supprimé quand cette valeur est lâchée.
#[derive(Debug)]
pub struct TempFile(PathBuf);

/// Dossier temporaire, supprimé avec son contenu quand cette valeur est lâchée.
#[derive(Debug)]
pub struct TempDir(PathBuf);

/// Chemins « nom-<aléatoire>[.extension] » dans le dossier temporaire du système.
fn temp_path(name: &str, extension: &str) -> PathBuf {
    use std::hash::{BuildHasher, Hasher};
    // Graine aléatoire à chaque appel : un nom que personne ne peut deviner.
    let random = std::collections::hash_map::RandomState::new().build_hasher().finish();
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let dot = if extension.is_empty() { "" } else { "." };
    std::env::temp_dir().join(format!("{clean}-{random:016x}{dot}{extension}"))
}

impl TempFile {
    /// Crée un fichier vide, lisible par l'utilisateur seul. `name` aide à le
    /// reconnaître ; `extension` est sans point.
    pub fn new(name: &str, extension: &str) -> PlatformResult<Self> {
        for _ in 0..8 {
            let path = temp_path(name, extension);
            let mut o = std::fs::OpenOptions::new();
            // `create_new` : jamais un fichier ou un lien déposé là par un autre.
            o.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            match o.open(&path) {
                Ok(_) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err("aucun nom libre dans le dossier temporaire".into())
    }

    /// Emplacement du fichier.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Garde le fichier : il ne sera plus supprimé.
    pub fn keep(mut self) -> PathBuf {
        std::mem::take(&mut self.0)
    }
}

impl TempDir {
    /// Crée un dossier vide, accessible à l'utilisateur seul.
    pub fn new(name: &str) -> PlatformResult<Self> {
        let path = temp_path(name, "");
        #[allow(unused_mut)]
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(&path)?;
        Ok(Self(path))
    }

    /// Emplacement du dossier.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Garde le dossier : il ne sera plus supprimé.
    pub fn keep(mut self) -> PathBuf {
        std::mem::take(&mut self.0)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

// ── Menus contextuels ───────────────────────────────────────────────────

/// Actions du dernier menu contextuel ouvert sur un widget.
#[derive(Clone, Default)]
pub(crate) struct PopupActions(Rc<RefCell<Vec<Action>>>);

impl PopupActions {
    pub(crate) fn popup(&self, id: WidgetId, menu: &Menu, x: f32, y: f32) {
        let mut all = Vec::new();
        menu.actions(&mut all);
        *self.0.borrow_mut() = all;
        ctx().set(id, Prop::PopupMenu { menu: menu.to_platform(), x, y });
    }

    /// Déclenche l'action `aid` du menu ; `false` si elle n'en fait pas partie.
    pub(crate) fn trigger(&self, aid: &str) -> bool {
        let a = self.0.borrow().iter().find(|a| a.id() == aid).cloned();
        match a {
            Some(a) => {
                a.trigger();
                true
            }
            None => false,
        }
    }
}
