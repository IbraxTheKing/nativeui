//! Essais : une application sans écran, et des gestes simulés.
//!
//! Ces fonctions servent aux tests des programmes et des bindings. **Leur ABI
//! n'est pas garantie** d'une version à l'autre.

use std::ffi::c_char;

use nativeui::{Application, WidgetId};
use nativeui_platform::{DialogResponse, UiEvent};

use crate::headless::Headless;
use crate::registry::{self, context, get};
use crate::status::{err, invalid, pointer, status, NuiStatus, Res, NUI_ERROR_INVALID_STATE};
use crate::text::{opt_text, slice, text};
use crate::types::*;

/// Crée une application sans affichage, avec une vraie boucle d'événements,
/// des minuteurs, un presse-papiers et des dialogues simulés. Peut être
/// recréée dans le même processus après sa destruction.
#[no_mangle]
pub unsafe extern "C" fn nui_test_application_create(app_id: *const c_char) -> *mut NuiApplication {
    pointer(|| {
        let id = text(app_id, "app_id")?;
        registry::start(|| {
            let backend = Headless::new();
            Ok((Application::with_backend(&id, backend.clone()), Some(backend)))
        })
    })
}

/// Fait comme si l'utilisateur agissait. Marche aussi avec l'interface du
/// système, dont l'affichage ne change pas.
fn act(widget: *mut NuiWidget, event: impl FnOnce(WidgetId) -> Res<UiEvent>) -> NuiStatus {
    status(|| {
        let w = get(widget)?;
        let c = context()?;
        c.dispatch(event(w.0)?);
        Ok(())
    })
}

/// Clic.
#[no_mangle]
pub unsafe extern "C" fn nui_test_click(widget: *mut NuiWidget) -> NuiStatus {
    act(widget, |w| Ok(UiEvent::Clicked(w)))
}

/// Saisie : le champ contient maintenant `content`.
#[no_mangle]
pub unsafe extern "C" fn nui_test_type(widget: *mut NuiWidget, content: *const c_char) -> NuiStatus {
    act(widget, |w| Ok(UiEvent::TextChanged(w, text(content, "content")?)))
}

/// Touche Entrée.
#[no_mangle]
pub unsafe extern "C" fn nui_test_activate(widget: *mut NuiWidget) -> NuiStatus {
    act(widget, |w| Ok(UiEvent::Activated(w)))
}

/// Coche, décoche, déplie ou replie.
#[no_mangle]
pub unsafe extern "C" fn nui_test_toggle(widget: *mut NuiWidget, checked: NuiBool) -> NuiStatus {
    act(widget, |w| Ok(UiEvent::Toggled(w, checked != 0)))
}

/// Règle un curseur ou un champ numérique.
#[no_mangle]
pub unsafe extern "C" fn nui_test_set_value(widget: *mut NuiWidget, value: f64) -> NuiStatus {
    act(widget, |w| Ok(UiEvent::ValueChanged(w, value)))
}

/// Choisit un élément ; `NUI_NO_INDEX` : aucun.
#[no_mangle]
pub unsafe extern "C" fn nui_test_select(widget: *mut NuiWidget, position: i64) -> NuiStatus {
    act(widget, |w| Ok(UiEvent::SelectionChanged(w, index(position, usize::MAX)?)))
}

/// Choisit une commande de menu ou de barre, ou un bouton de dialogue.
#[no_mangle]
pub unsafe extern "C" fn nui_test_action(widget: *mut NuiWidget, id: *const c_char) -> NuiStatus {
    act(widget, |w| {
        let id = text(id, "id")?;
        Ok(match context()?.kind(w) {
            Some(nativeui_platform::WidgetKind::Dialog | nativeui_platform::WidgetKind::InfoBar) => UiEvent::DialogResponse(w, id),
            _ => UiEvent::ActionTriggered(w, id),
        })
    })
}

/// Ferme une fenêtre, un dialogue, une bulle ou un bandeau.
#[no_mangle]
pub unsafe extern "C" fn nui_test_close(widget: *mut NuiWidget) -> NuiStatus {
    act(widget, |w| Ok(UiEvent::CloseRequested(w)))
}

/// Répond au plus ancien message ouvert. Application sans affichage seulement.
#[no_mangle]
pub unsafe extern "C" fn nui_test_answer_dialog(button: i64, content: *const c_char) -> NuiStatus {
    status(|| {
        let r = DialogResponse { button: index(button, 3)?, text: opt_text(content, "content")?.unwrap_or_default() };
        answered(registry::headless()?.answer_dialog(r))
    })
}

/// Répond au plus ancien sélecteur de fichiers ouvert. Application sans
/// affichage seulement.
#[no_mangle]
pub unsafe extern "C" fn nui_test_answer_files(paths: *const *const c_char, count: usize) -> NuiStatus {
    status(|| {
        let mut all = Vec::new();
        for p in slice(paths, count, "paths")? {
            all.push(crate::text::path(*p, "paths")?);
        }
        answered(registry::headless()?.answer_files(all))
    })
}

fn answered(ok: bool) -> Res<()> {
    if ok { Ok(()) } else { err(NUI_ERROR_INVALID_STATE, "aucun dialogue de cette sorte n'est ouvert") }
}

/// Provoque un défaut interne : `NUI_ERROR_INTERNAL`, sans arrêter le
/// programme.
#[no_mangle]
pub extern "C" fn nui_test_panic() -> NuiStatus {
    status(|| if registry::is_ui_thread() { panic!("défaut provoqué par nui_test_panic") } else { invalid("sans application") })
}
