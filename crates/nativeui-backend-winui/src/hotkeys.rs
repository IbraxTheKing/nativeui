//! Raccourcis globaux (`RegisterHotKey`) : un thread par raccourci, qui ne
//! fait qu'attendre le message du système.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::{mpsc, Arc};

use nativeui_platform::{Dispatcher, GlobalShortcutToken, Key, PlatformResult, Shortcut};

#[repr(C)]
#[derive(Default)]
struct Msg {
    hwnd: usize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    x: i32,
    y: i32,
}

windows_core::link!("user32.dll" "system" fn RegisterHotKey(hwnd : *mut c_void, id : i32, modifiers : u32, vk : u32) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn UnregisterHotKey(hwnd : *mut c_void, id : i32) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn GetMessageW(msg : *mut Msg, hwnd : *mut c_void, min : u32, max : u32) -> i32);
windows_core::link!("user32.dll" "system" fn PostThreadMessageW(thread : u32, message : u32, wparam : usize, lparam : isize) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn VkKeyScanW(c : u16) -> i16);
windows_core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);

const WM_QUIT: u32 = 0x0012;
const WM_HOTKEY: u32 = 0x0312;
const MOD_ALT: u32 = 1;
const MOD_CONTROL: u32 = 2;
const MOD_SHIFT: u32 = 4;
const MOD_NOREPEAT: u32 = 0x4000;

struct Active {
    id: u32,
    thread: std::thread::JoinHandle<()>,
    pressed: Rc<dyn Fn()>,
}

thread_local! {
    static ACTIVE: RefCell<HashMap<u64, Active>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

/// Code virtuel de la touche, avec la disposition de l'utilisateur.
fn virtual_key(k: Key) -> Option<u32> {
    Some(match k {
        Key::Char(c) => {
            let mut buf = [0u16; 2];
            if c.encode_utf16(&mut buf).len() != 1 {
                return None;
            }
            // SAFETY : fonction pure.
            match unsafe { VkKeyScanW(buf[0]) } {
                -1 => return None,
                r => (r & 0xff) as u32,
            }
        }
        Key::F(n @ 1..=24) => 0x6f + n as u32,
        Key::Backspace => 0x08,
        Key::Tab => 0x09,
        Key::Enter => 0x0d,
        Key::Escape => 0x1b,
        Key::Space => 0x20,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::End => 0x23,
        Key::Home => 0x24,
        Key::Left => 0x25,
        Key::Up => 0x26,
        Key::Right => 0x27,
        Key::Down => 0x28,
        Key::Insert => 0x2d,
        Key::Delete => 0x2e,
        _ => return None,
    })
}

pub(crate) fn register(s: &Shortcut, dispatcher: Arc<dyn Dispatcher>, pressed: Rc<dyn Fn()>) -> PlatformResult<GlobalShortcutToken> {
    let vk = virtual_key(s.key).ok_or("cette touche n'existe pas sur le clavier actuel")?;
    let modifiers = [(s.primary, MOD_CONTROL), (s.alt, MOD_ALT), (s.shift, MOD_SHIFT)].iter().filter(|m| m.0).fold(MOD_NOREPEAT, |a, m| a | m.1);
    let token = NEXT.replace(NEXT.get() + 1);
    let (tx, rx) = mpsc::channel();
    let thread = std::thread::Builder::new()
        .name("nativeui-raccourci".into())
        .spawn(move || {
            // SAFETY : le raccourci appartient à ce thread, qui le prend, lit
            // ses messages et le rend ; `msg` a la forme de `MSG`.
            unsafe {
                if !RegisterHotKey(std::ptr::null_mut(), 1, modifiers, vk).as_bool() {
                    let _ = tx.send(Err(std::io::Error::last_os_error()));
                    return;
                }
                let _ = tx.send(Ok(GetCurrentThreadId()));
                let mut msg = Msg::default();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    if msg.message == WM_HOTKEY {
                        dispatcher.invoke(Box::new(move || {
                            let f = ACTIVE.with(|a| a.borrow().get(&token).map(|a| a.pressed.clone()));
                            if let Some(f) = f {
                                f();
                            }
                        }));
                    }
                }
                let _ = UnregisterHotKey(std::ptr::null_mut(), 1);
            }
        })
        .map_err(|e| format!("raccourci global : {e}"))?;
    let id = match rx.recv() {
        Ok(Ok(t)) => t,
        // ERROR_HOTKEY_ALREADY_REGISTERED
        Ok(Err(e)) if e.raw_os_error() == Some(1409) => return Err("raccourci déjà pris par une autre application".into()),
        Ok(Err(e)) => return Err(format!("RegisterHotKey : {e}").into()),
        Err(_) => return Err("raccourci global : thread arrêté".into()),
    };
    ACTIVE.with(|a| a.borrow_mut().insert(token, Active { id, thread, pressed }));
    Ok(GlobalShortcutToken(token))
}

pub(crate) fn unregister(token: GlobalShortcutToken) {
    let a = ACTIVE.with(|a| a.borrow_mut().remove(&token.0));
    if let Some(a) = a {
        // SAFETY : le thread vit jusqu'à ce message.
        let _ = unsafe { PostThreadMessageW(a.id, WM_QUIT, 0, 0) };
        // Attendre : le raccourci peut être redemandé tout de suite.
        let _ = a.thread.join();
    }
}
