//! Chaînes et tableaux qui passent la frontière.

use std::ffi::{c_char, CStr, CString, OsStr};
use std::path::{Path, PathBuf};

use crate::status::{err, run, Res, NUI_ERROR_INVALID_UTF8, NUI_ERROR_NULL_ARGUMENT};

/// Chaîne obligatoire, copiée.
pub(crate) unsafe fn text(p: *const c_char, what: &str) -> Res<String> {
    match opt_text(p, what)? {
        Some(s) => Ok(s),
        None => err(NUI_ERROR_NULL_ARGUMENT, format!("{what} : NULL")),
    }
}

/// Chaîne facultative : NULL donne `None`.
pub(crate) unsafe fn opt_text(p: *const c_char, what: &str) -> Res<Option<String>> {
    if p.is_null() {
        return Ok(None);
    }
    match CStr::from_ptr(p).to_str() {
        Ok(s) => Ok(Some(s.to_owned())),
        Err(e) => err(NUI_ERROR_INVALID_UTF8, format!("{what} : {e}")),
    }
}

/// Tableau de `n` éléments ; NULL n'est admis que s'il est vide.
pub(crate) unsafe fn slice<'a, T>(p: *const T, n: usize, what: &str) -> Res<&'a [T]> {
    if n == 0 {
        Ok(&[])
    } else if p.is_null() {
        err(NUI_ERROR_NULL_ARGUMENT, format!("{what} : NULL pour {n} élément(s)"))
    } else {
        Ok(std::slice::from_raw_parts(p, n))
    }
}

/// Tableau de chaînes, copiées.
pub(crate) unsafe fn texts(p: *const *const c_char, n: usize, what: &str) -> Res<Vec<String>> {
    slice(p, n, what)?.iter().map(|s| text(*s, what)).collect()
}

/// Chemin : octets du système sous Unix, UTF-8 ailleurs.
pub(crate) unsafe fn opt_path(p: *const c_char, what: &str) -> Res<Option<PathBuf>> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let _ = what;
        Ok((!p.is_null()).then(|| PathBuf::from(OsStr::from_bytes(CStr::from_ptr(p).to_bytes()))))
    }
    #[cfg(not(unix))]
    Ok(opt_text(p, what)?.map(PathBuf::from))
}

pub(crate) unsafe fn path(p: *const c_char, what: &str) -> Res<PathBuf> {
    match opt_path(p, what)? {
        Some(p) => Ok(p),
        None => err(NUI_ERROR_NULL_ARGUMENT, format!("{what} : NULL")),
    }
}

/// Texte pour le C. Un caractère nul, qui le couperait, devient U+FFFD.
pub(crate) fn c_text(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new(s.replace('\0', "\u{FFFD}")).unwrap_or_default())
}

pub(crate) fn c_path(p: &Path) -> CString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        // Un chemin du système ne contient jamais d'octet nul.
        CString::new(p.as_os_str().as_bytes()).unwrap_or_default()
    }
    #[cfg(not(unix))]
    c_text(&<OsStr as AsRef<OsStr>>::as_ref(p.as_os_str()).to_string_lossy())
}

/// Chaîne donnée à l'appelant, à rendre par [`nui_string_free`].
pub(crate) fn give(s: &str) -> *mut c_char {
    c_text(s).into_raw()
}

/// Écrit un résultat dans la variable de l'appelant.
pub(crate) unsafe fn put<T>(out: *mut T, value: impl FnOnce() -> Res<T>) -> Res<()> {
    if out.is_null() {
        return err(NUI_ERROR_NULL_ARGUMENT, "résultat : NULL");
    }
    out.write(value()?);
    Ok(())
}

/// Libère une chaîne rendue par NativeUI (`char *`, jamais `const char *`).
/// NULL est accepté. Depuis n'importe quel thread.
#[no_mangle]
pub unsafe extern "C" fn nui_string_free(string: *mut c_char) {
    let _ = run(|| {
        if !string.is_null() {
            drop(CString::from_raw(string));
        }
        Ok(())
    });
}
