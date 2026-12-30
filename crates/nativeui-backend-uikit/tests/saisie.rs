//! Composition dans un `Canvas` : le test joue le rôle du clavier et appelle
//! `UITextInput` comme le ferait iOS, dans le simulateur :
//!
//! ```sh
//! cargo test -p nativeui-backend-uikit --target aarch64-apple-ios-sim --test saisie
//! ```

#[cfg(target_os = "ios")]
fn main() {
    // Une panique ne rend pas la main à `simctl` : elle donne le résultat.
    std::panic::set_hook(Box::new(|info| {
        println!("{info}\nNATIVEUI_SORTIE=1");
        std::process::exit(1)
    }));
    nativeui_backend_uikit::launch(|| {
        run();
        println!("saisie UIKit : ok\nNATIVEUI_SORTIE=0");
        std::process::exit(0)
    })
}

#[cfg(target_os = "ios")]
fn run() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use nativeui_backend_uikit::objc2::msg_send;
    use nativeui_backend_uikit::objc2::rc::Retained;
    use nativeui_backend_uikit::objc2_foundation::{NSRange, NSString};
    use nativeui_backend_uikit::objc2_ui_kit::{UITextPosition, UITextRange};
    use nativeui_platform::{Backend, Key, Mutation, Preedit, Prop, UiEvent, WidgetId, WidgetKind};

    let id = WidgetId(1);
    let backend = nativeui_backend_uikit::UiKitBackend::new().expect("UIKit ne démarre pas");
    let events: Rc<RefCell<Vec<UiEvent>>> = Rc::default();
    let sink = events.clone();
    backend.set_event_sink(Rc::new(move |e| {
        if matches!(e, UiEvent::TextInput(..) | UiEvent::TextPreedit(..) | UiEvent::KeyPressed(..)) {
            sink.borrow_mut().push(e);
        }
    }));
    backend.apply(Mutation::Create { id, kind: WidgetKind::Canvas });
    backend.apply(Mutation::Set { id, prop: Prop::CaretRect(10.0, 20.0, 2.0, 16.0) });
    let view = backend.view(id).expect("vue du canvas");

    let took = || std::mem::take(&mut *events.borrow_mut());
    let mark = |text: &str, at: usize| {
        let _: () = unsafe { msg_send![&view, setMarkedText: &*NSString::from_str(text), selectedRange: NSRange::new(at, 0)] };
    };
    let insert = |text: &str| {
        let _: () = unsafe { msg_send![&view, insertText: &*NSString::from_str(text)] };
    };
    let delete = || {
        let _: () = unsafe { msg_send![&view, deleteBackward] };
    };
    let marked = || -> Option<Retained<UITextRange>> { unsafe { msg_send![&view, markedTextRange] } };
    let read = |r: &UITextRange| -> String {
        let s: Option<Retained<NSString>> = unsafe { msg_send![&view, textInRange: r] };
        s.map(|s| s.to_string()).unwrap_or_default()
    };
    let text = |t: &str| UiEvent::TextInput(id, t.into());
    let preedit = |t: &str, cursor: usize| UiEvent::TextPreedit(id, Preedit { text: t.into(), cursor });
    let backspace = |e: &[UiEvent]| matches!(e, [UiEvent::KeyPressed(_, k)] if k.key == Key::Backspace);

    // Touche morte : « ^ » en attente, puis « ê ».
    mark("^", 1);
    assert!(marked().is_some());
    insert("ê");
    assert!(marked().is_none());
    assert_eq!(took(), [preedit("^", 1), preedit("", 0), text("ê")]);

    // Position en UTF-16, y compris après un caractère à deux unités ; UIKit
    // relit ce qu'il a écrit.
    mark("にほん", 2);
    mark("😀に", 2);
    assert_eq!(read(&marked().expect("composition")), "😀に");
    assert_eq!(took(), [preedit("にほん", 6), preedit("😀に", 4)]);

    // Validée telle quelle par le système.
    let _: () = unsafe { msg_send![&view, unmarkText] };
    assert_eq!(took(), [preedit("", 0), text("😀に")]);

    // Effacer raccourcit la composition, puis le texte de l'application.
    mark("かな", 2);
    delete();
    assert_eq!(took(), [preedit("かな", 6), preedit("か", 3)]);
    delete();
    assert_eq!(took(), [preedit("", 0)]);
    delete();
    assert!(backspace(&took()));

    // Coréen : le clavier remplace la fin de la composition.
    mark("하", 1);
    let r = marked().expect("composition");
    let _: () = unsafe { msg_send![&view, replaceRange: &*r, withText: &*NSString::from_str("한")] };
    assert_eq!(took(), [preedit("하", 3), preedit("한", 3)]);

    // Perdre le focus valide la composition.
    let _: bool = unsafe { msg_send![&view, resignFirstResponder] };
    assert_eq!(took(), [preedit("", 0), text("한")]);

    // Il y a toujours de quoi effacer, et la liste des candidats s'ouvre au
    // curseur de l'application.
    let start: Retained<UITextPosition> = unsafe { msg_send![&view, beginningOfDocument] };
    let end: Retained<UITextPosition> = unsafe { msg_send![&view, endOfDocument] };
    let len: isize = unsafe { msg_send![&view, offsetFromPosition: &*start, toPosition: &*end] };
    assert_eq!(len, 1);
    let caret: nativeui_backend_uikit::objc2_foundation::NSRect = unsafe { msg_send![&view, caretRectForPosition: &*end] };
    assert_eq!((caret.origin.x, caret.origin.y, caret.size.height), (10.0, 20.0, 16.0));

    // Hors composition : texte et retour à la ligne.
    insert("a\nb");
    assert!(matches!(&took()[..], [UiEvent::TextInput(_, a), UiEvent::KeyPressed(_, k), UiEvent::TextInput(_, b)] if a == "a" && k.key == Key::Enter && b == "b"));
}

#[cfg(not(target_os = "ios"))]
fn main() {}
