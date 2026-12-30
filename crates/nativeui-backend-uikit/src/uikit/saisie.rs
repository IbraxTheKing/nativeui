//! Saisie d'un `Canvas` éditeur : positions et plages de `UITextInput`.
//!
//! Le texte appartient à l'application, UIKit n'en voit que ce qu'il lui
//! faut : un caractère invisible, pour qu'il y ait toujours de quoi effacer,
//! suivi de la composition en cours. Les positions sont en unités UTF-16.

use objc2::rc::Retained;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_ui_kit::*;

/// Ce qui précède la composition aux yeux d'UIKit (une unité UTF-16).
pub const BEFORE: &str = "\u{200B}";

define_class!(
    #[unsafe(super = UITextPosition)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUITextPosition"]
    #[ivars = usize]
    pub struct Position;
);

define_class!(
    #[unsafe(super = UITextRange)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUITextRange"]
    #[ivars = (usize, usize)]
    pub struct Range;

    impl Range {
        #[unsafe(method_id(start))]
        fn start_position(&self) -> Retained<UITextPosition> {
            position(self.mtm(), self.ivars().0)
        }

        #[unsafe(method_id(end))]
        fn end_position(&self) -> Retained<UITextPosition> {
            position(self.mtm(), self.ivars().1)
        }

        #[unsafe(method(isEmpty))]
        fn is_empty(&self) -> bool {
            self.ivars().0 == self.ivars().1
        }
    }
);

pub fn position(mtm: MainThreadMarker, at: usize) -> Retained<UITextPosition> {
    let this = Position::alloc(mtm).set_ivars(at);
    // SAFETY : `init` hérité de `NSObject`.
    let this: Retained<Position> = unsafe { msg_send![super(this), init] };
    this.into_super()
}

pub fn range(mtm: MainThreadMarker, a: usize, b: usize) -> Retained<UITextRange> {
    let this = Range::alloc(mtm).set_ivars((a.min(b), a.max(b)));
    // SAFETY : `init` hérité de `NSObject`.
    let this: Retained<Range> = unsafe { msg_send![super(this), init] };
    this.into_super()
}

/// Une position d'une autre provenance compte pour le début.
pub fn offset(p: &UITextPosition) -> usize {
    p.downcast_ref::<Position>().map_or(0, |p| *p.ivars())
}

pub fn offsets(r: &UITextRange) -> (usize, usize) {
    r.downcast_ref::<Range>().map_or((0, 0), |r| *r.ivars())
}

/// `text[a..b]` remplacé par `with`, en unités UTF-16 ; rend aussi la fin du
/// texte inséré.
pub fn splice(text: &str, a: usize, b: usize, with: &str) -> (String, usize) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (a, b) = (a.min(units.len()), b.min(units.len()));
    let with: Vec<u16> = with.encode_utf16().collect();
    let all = [&units[..a], &with, &units[b.max(a)..]].concat();
    (String::from_utf16_lossy(&all), a + with.len())
}
