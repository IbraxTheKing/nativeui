//! Codes d'erreur, dernière erreur du thread, arrêt des paniques.

use std::cell::RefCell;
use std::ffi::{c_char, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};

use nativeui::PlatformError;

/// Résultat d'une fonction : `NUI_OK`, ou un code `NUI_ERROR_…`.
pub type NuiStatus = i32;

/// La demande est faite.
pub const NUI_OK: NuiStatus = 0;
/// Un pointeur obligatoire vaut NULL.
pub const NUI_ERROR_NULL_ARGUMENT: NuiStatus = 1;
/// Valeur hors des bornes, constante inconnue, insertion impossible.
pub const NUI_ERROR_INVALID_ARGUMENT: NuiStatus = 2;
/// Une chaîne reçue n'est pas de l'UTF-8.
pub const NUI_ERROR_INVALID_UTF8: NuiStatus = 3;
/// L'objet est détruit, ou n'a jamais existé.
pub const NUI_ERROR_INVALID_HANDLE: NuiStatus = 4;
/// L'objet existe mais n'est pas du type attendu.
pub const NUI_ERROR_WRONG_TYPE: NuiStatus = 5;
/// Appel depuis un autre thread que celui de l'interface.
pub const NUI_ERROR_WRONG_THREAD: NuiStatus = 6;
/// Aucune application n'est créée.
pub const NUI_ERROR_NOT_INITIALIZED: NuiStatus = 7;
/// Une application existe déjà.
pub const NUI_ERROR_ALREADY_INITIALIZED: NuiStatus = 8;
/// Demande impossible à ce moment (détruire l'application pendant sa boucle…).
pub const NUI_ERROR_INVALID_STATE: NuiStatus = 9;
/// Ce système ne fournit pas la fonction ; voir `nui_application_support`.
pub const NUI_ERROR_UNSUPPORTED: NuiStatus = 10;
/// Le système a refusé ou échoué.
pub const NUI_ERROR_PLATFORM: NuiStatus = 11;
/// Défaut de NativeUI, arrêté à la frontière. À signaler.
pub const NUI_ERROR_INTERNAL: NuiStatus = 12;

#[derive(Debug)]
pub(crate) struct Error(pub NuiStatus, pub String);
pub(crate) type Res<T> = Result<T, Error>;

pub(crate) fn err<T>(code: NuiStatus, message: impl Into<String>) -> Res<T> {
    Err(Error(code, message.into()))
}

pub(crate) fn invalid<T>(message: impl Into<String>) -> Res<T> {
    err(NUI_ERROR_INVALID_ARGUMENT, message)
}

impl From<PlatformError> for Error {
    fn from(e: PlatformError) -> Self {
        Error(if e.is_unsupported() { NUI_ERROR_UNSUPPORTED } else { NUI_ERROR_PLATFORM }, e.to_string())
    }
}

thread_local! {
    static LAST: RefCell<(NuiStatus, CString)> = RefCell::new((NUI_OK, CString::default()));
}

fn record(Error(code, message): Error) -> NuiStatus {
    if nativeui_platform::strict_mode() {
        eprintln!("NativeUI (interface C) : erreur {code} : {message}");
    }
    let text = CString::new(message.replace('\0', "\u{FFFD}")).unwrap_or_default();
    // Pendant la fin d'un thread, sa mémoire locale peut avoir disparu.
    let _ = LAST.try_with(|l| *l.borrow_mut() = (code, text));
    code
}

/// Exécute `f`. Une panique devient `NUI_ERROR_INTERNAL`.
pub(crate) fn run<T>(f: impl FnOnce() -> Res<T>) -> Result<T, NuiStatus> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r.map_err(record),
        Err(panic) => {
            let text = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()));
            // Libérer la panique pourrait paniquer à son tour.
            std::mem::forget(panic);
            Err(record(Error(NUI_ERROR_INTERNAL, text.unwrap_or_else(|| "panique".into()))))
        }
    }
}

/// Fonction qui rend un statut.
pub(crate) fn status(f: impl FnOnce() -> Res<()>) -> NuiStatus {
    match run(f) {
        Ok(()) => NUI_OK,
        Err(code) => code,
    }
}

/// Fonction qui rend un pointeur, NULL en cas d'erreur.
pub(crate) fn pointer<T>(f: impl FnOnce() -> Res<*mut T>) -> *mut T {
    run(f).unwrap_or(std::ptr::null_mut())
}

/// Code de la dernière erreur de ce thread, `NUI_OK` s'il n'y en a pas eu. À
/// lire quand une fonction a rendu NULL ; un appel réussi ne l'efface pas.
#[no_mangle]
pub extern "C" fn nui_last_error() -> NuiStatus {
    LAST.try_with(|l| l.borrow().0).unwrap_or(NUI_ERROR_INTERNAL)
}

/// Description de la dernière erreur de ce thread, pour le développeur. Le
/// texte reste valable jusqu'à l'erreur suivante du même thread ; ne pas le
/// libérer.
#[no_mangle]
pub extern "C" fn nui_last_error_message() -> *const c_char {
    LAST.try_with(|l| l.borrow().1.as_ptr()).unwrap_or(c"".as_ptr())
}
