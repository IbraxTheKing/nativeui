//! Touches d'un clavier physique.

use objc2_foundation::NSString;
use objc2_ui_kit::*;

use nativeui_platform::{Key, Modifiers, Shortcut};

pub fn modifiers(f: UIKeyModifierFlags) -> Modifiers {
    Modifiers {
        primary: f.contains(UIKeyModifierFlags::Command),
        shift: f.contains(UIKeyModifierFlags::Shift),
        alt: f.contains(UIKeyModifierFlags::Alternate),
    }
}

pub fn flags(s: &Shortcut) -> UIKeyModifierFlags {
    let mut f = UIKeyModifierFlags::empty();
    f.set(UIKeyModifierFlags::Command, s.primary);
    f.set(UIKeyModifierFlags::Shift, s.shift);
    f.set(UIKeyModifierFlags::Alternate, s.alt);
    f
}

/// Touches de navigation, par code HID.
pub fn special(code: UIKeyboardHIDUsage) -> Option<Key> {
    use UIKeyboardHIDUsage as H;
    Some(match code {
        H::KeyboardReturnOrEnter | H::KeypadEnter => Key::Enter,
        H::KeyboardEscape => Key::Escape,
        H::KeyboardTab => Key::Tab,
        H::KeyboardDeleteForward => Key::Delete,
        H::KeyboardDeleteOrBackspace => Key::Backspace,
        H::KeyboardSpacebar => Key::Space,
        H::KeyboardLeftArrow => Key::Left,
        H::KeyboardRightArrow => Key::Right,
        H::KeyboardUpArrow => Key::Up,
        H::KeyboardDownArrow => Key::Down,
        H::KeyboardHome => Key::Home,
        H::KeyboardEnd => Key::End,
        H::KeyboardPageUp => Key::PageUp,
        H::KeyboardPageDown => Key::PageDown,
        H::KeyboardInsert => Key::Insert,
        c if (H::KeyboardF1.0..=H::KeyboardF12.0).contains(&c.0) => {
            Key::F((c.0 - H::KeyboardF1.0 + 1) as u8)
        }
        _ => return None,
    })
}

/// Touche d'un `UIKeyCommand`.
pub fn input(key: Key) -> Option<objc2::rc::Retained<NSString>> {
    let s = |s: &str| Some(NSString::from_str(s));
    let k = |s: &NSString| Some(objc2::Message::retain(s));
    // SAFETY : constantes d'UIKit.
    unsafe {
        match key {
            Key::Char(c) => s(&c.to_ascii_lowercase().to_string()),
            Key::Enter => s("\r"),
            Key::Escape => k(UIKeyInputEscape),
            Key::Tab => s("\t"),
            Key::Backspace => s("\u{8}"),
            Key::Delete => k(UIKeyInputDelete),
            Key::Space => s(" "),
            Key::Left => k(UIKeyInputLeftArrow),
            Key::Right => k(UIKeyInputRightArrow),
            Key::Up => k(UIKeyInputUpArrow),
            Key::Down => k(UIKeyInputDownArrow),
            Key::Home => k(UIKeyInputHome),
            Key::End => k(UIKeyInputEnd),
            Key::PageUp => k(UIKeyInputPageUp),
            Key::PageDown => k(UIKeyInputPageDown),
            Key::F(n) => Some(
                [
                    UIKeyInputF1,
                    UIKeyInputF2,
                    UIKeyInputF3,
                    UIKeyInputF4,
                    UIKeyInputF5,
                    UIKeyInputF6,
                    UIKeyInputF7,
                    UIKeyInputF8,
                    UIKeyInputF9,
                    UIKeyInputF10,
                    UIKeyInputF11,
                    UIKeyInputF12,
                ]
                .get((n as usize).checked_sub(1)?)
                .map(|s| objc2::Message::retain(*s))?,
            ),
            Key::Insert => None,
            _ => None,
        }
    }
}
