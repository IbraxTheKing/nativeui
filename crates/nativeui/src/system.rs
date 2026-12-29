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

use nativeui_platform::{PlatformResult, Prop, WidgetId};

pub use nativeui_platform::{
    ButtonRole, Dialog, DialogButton, DialogInput, DialogKind, DialogResponse, FileDialog,
    FileDialogMode,
};

use crate::widget::{ctx, Widget};
use crate::{Action, Menu};

/// Dialogue modal attaché à la fenêtre `parent` ; `done` est appelé une
/// fois le dialogue fermé (jamais pendant l'appel).
///
/// `Err` : aucun dialogue n'a été ouvert et `done` ne sera jamais appelé.
pub fn show_dialog(
    parent: Option<&dyn Widget>,
    dialog: Dialog,
    done: impl FnOnce(DialogResponse) + 'static,
) -> PlatformResult<()> {
    ctx()
        .backend()
        .show_dialog(parent.map(|w| w.widget_id()), dialog, Box::new(done))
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
            DialogButton {
                label: accept.into(),
                role: ButtonRole::Default,
            },
            DialogButton {
                label: cancel_label().into(),
                role: ButtonRole::Cancel,
            },
        ],
        input: Some(input),
    };
    show_dialog(parent, dialog, move |r| {
        done((r.button == Some(0)).then_some(r.text))
    })
}

/// Demande confirmation d'une action destructive : `done(true)` si
/// l'utilisateur confirme.
pub fn confirm(
    parent: Option<&dyn Widget>,
    title: &str,
    message: &str,
    accept: &str,
    done: impl FnOnce(bool) + 'static,
) -> PlatformResult<()> {
    let dialog = Dialog {
        kind: DialogKind::Warning,
        title: title.into(),
        message: message.into(),
        buttons: vec![
            DialogButton {
                label: accept.into(),
                role: ButtonRole::Destructive,
            },
            DialogButton {
                label: cancel_label().into(),
                role: ButtonRole::Cancel,
            },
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
pub fn show_file_dialog(
    parent: Option<&dyn Widget>,
    dialog: FileDialog,
    done: impl FnOnce(Vec<PathBuf>) + 'static,
) -> PlatformResult<()> {
    ctx()
        .backend()
        .show_file_dialog(parent.map(|w| w.widget_id()), dialog, Box::new(done))
}

/// Met `path` à la corbeille du système.
pub fn move_to_trash(path: &Path) -> PlatformResult<()> {
    ctx().backend().move_to_trash(path)
}

/// Montre `path` dans le gestionnaire de fichiers de l'OS.
pub fn reveal_in_file_manager(path: &Path) -> PlatformResult<()> {
    ctx().backend().reveal_in_file_manager(path)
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
        ctx().set(
            id,
            Prop::PopupMenu {
                menu: menu.to_platform(),
                x,
                y,
            },
        );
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
