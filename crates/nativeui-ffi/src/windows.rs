//! Windows : la DLL d'amorçage du Windows App Runtime est livrée à côté de la
//! nôtre. Le système la cherche près de l'exécutable, qui est `python.exe` ou
//! `java.exe` pour un autre langage : on la charge donc d'abord d'ici.

use std::ffi::c_void;

const BOOTSTRAP: &str = "Microsoft.WindowsAppRuntime.Bootstrap.dll";
const FROM_ADDRESS: u32 = 0x4;
const UNCHANGED_REFCOUNT: u32 = 0x2;

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleExW(flags: u32, name: *const c_void, module: *mut *mut c_void) -> i32;
    fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
}

/// Sans effet si la DLL n'est pas là : le backend dira ce qui manque.
pub(crate) fn load_bootstrap() {
    let mut module = std::ptr::null_mut();
    let mut path = vec![0u16; 32_768];
    // SAFETY: l'adresse est celle d'une fonction de ce module, et `module` reçoit un handle qu'on ne libère pas.
    if unsafe { GetModuleHandleExW(FROM_ADDRESS | UNCHANGED_REFCOUNT, load_bootstrap as *const c_void, &mut module) } == 0 {
        return;
    }
    // SAFETY: `path` a la taille annoncée.
    let n = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) } as usize;
    let Some(end) = path[..n.min(path.len())].iter().rposition(|c| *c == u16::from(b'\\')) else { return };
    path.truncate(end + 1);
    path.extend(BOOTSTRAP.encode_utf16().chain([0]));
    // SAFETY: `path` finit par un zéro. Le module reste chargé : le backend le retrouve par son nom.
    unsafe { LoadLibraryW(path.as_ptr()) };
}
