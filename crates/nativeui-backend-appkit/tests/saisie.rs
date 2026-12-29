//! Composition dans un `Canvas` : le test joue le rôle de la méthode de
//! saisie et appelle `NSTextInputClient` comme le ferait macOS.
//!
//! Sans le harnais de test (`harness = false`) : AppKit exige le thread
//! principal.

#[cfg(target_os = "macos")]
fn main() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use nativeui_backend_appkit::objc2::msg_send;
    use nativeui_backend_appkit::objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
    use nativeui_backend_appkit::objc2_foundation::{NSNotFound, NSPoint, NSRange, NSString};
    use nativeui_backend_appkit::AppKitBackend;
    use nativeui_platform::{Backend, Key, Mutation, Preedit, UiEvent, WidgetId, WidgetKind};

    let id = WidgetId(1);
    let backend = AppKitBackend::new().expect("AppKit ne démarre pas");
    let events: Rc<RefCell<Vec<UiEvent>>> = Rc::default();
    let sink = events.clone();
    backend.set_event_sink(Rc::new(move |e| {
        if matches!(
            e,
            UiEvent::TextInput(..) | UiEvent::TextPreedit(..) | UiEvent::KeyPressed(..)
        ) {
            sink.borrow_mut().push(e);
        }
    }));
    backend.apply(Mutation::Create {
        id,
        kind: WidgetKind::Canvas,
    });
    let view = backend.native_focus_view(id).expect("vue du canvas");
    let took = || std::mem::take(&mut *events.borrow_mut());
    let nowhere = NSRange::new(NSNotFound as usize, 0);
    let mark = |text: &str, at: usize| {
        let _: () = unsafe {
            msg_send![&view, setMarkedText: &*NSString::from_str(text), selectedRange: NSRange::new(at, 0), replacementRange: nowhere]
        };
    };
    let insert = |text: &str| {
        let _: () = unsafe {
            msg_send![&view, insertText: &*NSString::from_str(text), replacementRange: nowhere]
        };
    };
    let composing = || -> bool { unsafe { msg_send![&view, hasMarkedText] } };
    let press = |chars: &str| {
        let e = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::new(0.0, 0.0), NSEventModifierFlags::empty(), 0.0, 0, None,
            &NSString::from_str(chars), &NSString::from_str(chars), false, 0,
        ).expect("événement clavier");
        view.keyDown(&e);
    };
    let text = |t: &str| UiEvent::TextInput(id, t.into());
    let preedit = |t: &str, cursor: usize| {
        UiEvent::TextPreedit(
            id,
            Preedit {
                text: t.into(),
                cursor,
            },
        )
    };

    // Touche morte : « ^ » en attente, puis « ê ».
    mark("^", 1);
    assert!(composing());
    insert("ê");
    assert!(!composing());
    assert_eq!(took(), [preedit("^", 1), preedit("", 0), text("ê")]);

    // Position en UTF-16, y compris après un caractère à deux unités.
    mark("にほん", 2);
    mark("😀に", 2);
    let range: NSRange = unsafe { msg_send![&view, markedRange] };
    assert_eq!((range.location, range.length), (0, 3));
    assert_eq!(took(), [preedit("にほん", 6), preedit("😀に", 4)]);

    // Validée telle quelle par le système.
    let _: () = unsafe { msg_send![&view, unmarkText] };
    assert_eq!(took(), [preedit("", 0), text("😀に")]);

    // Perdre le focus valide aussi la composition.
    mark("か", 1);
    let _: bool = unsafe { msg_send![&view, resignFirstResponder] };
    assert_eq!(took(), [preedit("か", 3), preedit("", 0), text("か")]);

    // Hors composition, le clavier marche comme avant.
    press("a");
    assert_eq!(took(), [text("a")]);
    press("\u{F702}");
    assert!(matches!(took()[..], [UiEvent::KeyPressed(_, k)] if k.key == Key::Left));
    println!("saisie AppKit : ok");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
