//! Durée de vie des objets.

use crate::registry;
use crate::status::{err, run, status, NuiStatus, NUI_ERROR_NULL_ARGUMENT};
use crate::types::*;

/// Détruit un objet et son contenu, tout de suite. Une fenêtre, un dialogue ou
/// une bulle se ferme ; un minuteur s'arrête ; un abonnement cesse. Détruire
/// l'application ferme tout et libère les données de tous les rappels ; ce
/// n'est pas permis pendant `nui_application_run`.
///
/// Un objet peut être détruit depuis son propre rappel.
#[no_mangle]
pub unsafe extern "C" fn nui_object_destroy(object: *mut NuiObject) -> NuiStatus {
    status(|| {
        registry::get(object)?;
        registry::destroy(object as usize)
    })
}

/// Le programme n'utilisera plus ce handle. L'objet reste s'il est dans une
/// fenêtre ou à l'écran, et disparaîtra avec elle ; sinon il est détruit.
///
/// Fait pour les ramasse-miettes : s'appelle **depuis n'importe quel thread**,
/// et n'échoue pas si l'objet ou l'application n'existent plus. Sans effet sur
/// l'application et les abonnements, qui se terminent autrement.
#[no_mangle]
pub unsafe extern "C" fn nui_object_release(object: *mut NuiObject) -> NuiStatus {
    status(|| {
        if object.is_null() {
            return err(NUI_ERROR_NULL_ARGUMENT, "NuiObject : NULL");
        }
        registry::release(object as usize);
        Ok(())
    })
}

/// L'objet existe-t-il encore ? 0 aussi depuis un autre thread que celui de
/// l'interface.
#[no_mangle]
pub unsafe extern "C" fn nui_object_is_alive(object: *mut NuiObject) -> NuiBool {
    run(|| Ok(registry::exists(object as usize))).is_ok_and(|v| v).into()
}
