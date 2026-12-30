//! Raccourcis globaux (`RegisterEventHotKey`) : la seule voie de macOS qui ne
//! demande pas à l'utilisateur d'autoriser l'écoute de tout son clavier.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_ulong, c_void};
use std::ptr::null_mut;
use std::rc::Rc;

use nativeui_platform::{GlobalShortcutToken, Key, PlatformResult, Shortcut};

#[repr(C)]
#[derive(Clone, Copy)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

type Handler = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[cfg_attr(target_os = "macos", link(name = "Carbon", kind = "framework"))]
extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(target: *mut c_void, handler: Handler, count: c_ulong, types: *const EventType, data: *mut c_void, out: *mut *mut c_void) -> i32;
    fn GetEventParameter(event: *mut c_void, name: u32, kind: u32, actual: *mut u32, size: c_ulong, out_size: *mut c_ulong, out: *mut c_void) -> i32;
    fn RegisterEventHotKey(code: u32, modifiers: u32, id: HotKeyId, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
    fn UnregisterEventHotKey(key: *mut c_void) -> i32;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut c_void;
    fn TISGetInputSourceProperty(source: *mut c_void, key: *const c_void) -> *const c_void;
    static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(layout: *const u8, code: u16, action: u16, modifiers: u32, keyboard: u32, options: u32, dead: *mut u32, max: c_ulong, len: *mut c_ulong, out: *mut u16) -> i32;
}

#[cfg_attr(target_os = "macos", link(name = "CoreFoundation", kind = "framework"))]
extern "C" {
    fn CFRelease(o: *const c_void);
    fn CFDataGetBytePtr(d: *const c_void) -> *const u8;
}

const fn code(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}

const SIGNATURE: u32 = code(b"NUI ");

struct Active {
    key: *mut c_void,
    pressed: Rc<dyn Fn()>,
}

thread_local! {
    static ACTIVE: RefCell<HashMap<u32, Active>> = RefCell::default();
    static NEXT: Cell<u32> = const { Cell::new(1) };
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
}

/// Code de la touche qui produit `c` avec la disposition de l'utilisateur : « A »
/// n'est pas au même endroit en AZERTY et en QWERTY.
fn char_code(c: char) -> Option<u32> {
    // SAFETY : la disposition vit tant que la source est retenue ; les
    // tampons ont la taille annoncée.
    unsafe {
        let source = TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return None;
        }
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        let mut found = None;
        if !data.is_null() {
            let layout = CFDataGetBytePtr(data);
            // Sans Maj d'abord ; les chiffres d'un clavier AZERTY en ont besoin.
            'search: for modifiers in [0u32, 2] {
                for code in 0u16..128 {
                    let (mut dead, mut len, mut out) = (0u32, 0 as c_ulong, [0u16; 4]);
                    let ok = UCKeyTranslate(layout, code, 0, modifiers, LMGetKbdType() as u32, 1, &mut dead, 4, &mut len, out.as_mut_ptr());
                    if ok == 0 && len == 1 && char::from_u32(out[0] as u32) == Some(c) {
                        found = Some(code as u32);
                        break 'search;
                    }
                }
            }
        }
        CFRelease(source);
        found
    }
}

fn key_code(k: Key) -> Option<u32> {
    const F: [u32; 20] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90];
    Some(match k {
        Key::Char(c) => return char_code(c),
        Key::F(n) => return F.get((n as usize).checked_sub(1)?).copied(),
        Key::Enter => 36,
        Key::Tab => 48,
        Key::Space => 49,
        Key::Backspace => 51,
        Key::Escape => 53,
        Key::Insert => 114,
        Key::Home => 115,
        Key::PageUp => 116,
        Key::Delete => 117,
        Key::End => 119,
        Key::PageDown => 121,
        Key::Left => 123,
        Key::Right => 124,
        Key::Down => 125,
        Key::Up => 126,
        _ => return None,
    })
}

unsafe extern "C" fn on_pressed(_call: *mut c_void, event: *mut c_void, _data: *mut c_void) -> i32 {
    let mut id = HotKeyId { signature: 0, id: 0 };
    let r = GetEventParameter(event, code(b"----"), code(b"hkid"), null_mut(), size_of::<HotKeyId>() as c_ulong, null_mut(), (&raw mut id).cast());
    if r == 0 && id.signature == SIGNATURE {
        let f = ACTIVE.with(|a| a.borrow().get(&id.id).map(|a| a.pressed.clone()));
        if let Some(f) = f {
            f();
        }
    }
    0
}

pub(crate) fn register(shortcut: &Shortcut, pressed: Rc<dyn Fn()>) -> PlatformResult<GlobalShortcutToken> {
    let code = key_code(shortcut.key).ok_or("cette touche n'existe pas sur le clavier actuel")?;
    let modifiers = [(shortcut.primary, 0x100), (shortcut.shift, 0x200), (shortcut.alt, 0x800)].iter().filter(|m| m.0).map(|m| m.1).sum();
    let id = NEXT.replace(NEXT.get() + 1);
    // SAFETY : thread principal ; le gestionnaire est une fonction statique et
    // reste installé jusqu'à la fin du processus.
    let key = unsafe {
        let target = GetApplicationEventTarget();
        if !INSTALLED.replace(true) {
            let kinds = EventType { class: self::code(b"keyb"), kind: 5 };
            InstallEventHandler(target, on_pressed, 1, &kinds, null_mut(), null_mut());
        }
        let mut key = null_mut();
        match RegisterEventHotKey(code, modifiers, HotKeyId { signature: SIGNATURE, id }, target, 0, &mut key) {
            0 => key,
            -9878 => return Err("raccourci déjà pris par une autre application".into()),
            e => return Err(format!("RegisterEventHotKey : code {e}").into()),
        }
    };
    ACTIVE.with(|a| a.borrow_mut().insert(id, Active { key, pressed }));
    Ok(GlobalShortcutToken(id as u64))
}

pub(crate) fn unregister(token: GlobalShortcutToken) {
    let a = ACTIVE.with(|a| a.borrow_mut().remove(&(token.0 as u32)));
    if let Some(a) = a {
        // SAFETY : rendu une seule fois, il vient d'être retiré.
        unsafe { UnregisterEventHotKey(a.key) };
    }
}
