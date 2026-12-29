//! `CodeEditorView` relié à un backend sans affichage.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui::editor::{Position, Selection};
use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Mutation, Prop, UiEvent};

fn setup() -> (Application, Rc<RecordingBackend>, CodeEditorView) {
    let b = RecordingBackend::new(presets::linux_gtk());
    let app = Application::with_backend("test.editeur", b.clone());
    let e = CodeEditorView::new();
    let id = e.widget_id();
    b.fire(UiEvent::CanvasMetrics(
        id,
        CanvasMetrics {
            char_width: 8.0,
            line_height: 18.0,
            ascent: 14.0,
        },
    ));
    b.fire(UiEvent::CanvasResized(id, 400.0, 200.0));
    b.fire(UiEvent::FocusChanged(id, true));
    (app, b, e)
}

fn press(b: &RecordingBackend, e: &CodeEditorView, key: Key, primary: bool) {
    b.fire(UiEvent::KeyPressed(
        e.widget_id(),
        KeyEvent {
            key,
            modifiers: Modifiers {
                primary,
                ..Default::default()
            },
        },
    ));
}

fn draws(b: &RecordingBackend) -> usize {
    b.take_log()
        .iter()
        .filter(|m| {
            matches!(
                m,
                Mutation::Set {
                    prop: Prop::DrawOps(_),
                    ..
                }
            )
        })
        .count()
}

#[test]
fn events_edit_the_text_and_emit_signals() {
    let (_app, b, e) = setup();
    let changes = Rc::new(Cell::new(0));
    let modified = Rc::new(RefCell::new(vec![]));
    let (c, m, view) = (changes.clone(), modified.clone(), e.clone());
    // Un abonné peut relire l'éditeur.
    e.text_changed()
        .connect(move |_| c.set(c.get() + view.text().len()));
    e.modified_changed()
        .connect(move |v| m.borrow_mut().push(*v));
    b.fire(UiEvent::TextInput(e.widget_id(), "ab".into()));
    press(&b, &e, Key::Enter, false);
    assert_eq!(e.text(), "ab\n");
    assert_eq!(changes.get(), 2 + 3);
    press(&b, &e, Key::Char('z'), true);
    press(&b, &e, Key::Char('z'), true);
    assert_eq!(e.text(), "");
    assert_eq!(*modified.borrow(), [true, false]);
}

#[test]
fn clipboard_goes_through_the_system() {
    let (_app, b, e) = setup();
    e.set_text("abc");
    press(&b, &e, Key::Char('a'), true);
    press(&b, &e, Key::Char('x'), true);
    assert_eq!(e.text(), "");
    press(&b, &e, Key::Char('v'), true);
    press(&b, &e, Key::Char('v'), true);
    assert_eq!(e.text(), "abcabc");
}

#[test]
fn hover_and_unchanged_frames_send_nothing() {
    let (_app, b, e) = setup();
    e.set_text("abc");
    b.take_log();
    let at = |phase| PointerEvent {
        phase,
        x: 80.0,
        y: 5.0,
        button: MouseButton::None,
        clicks: 0,
        modifiers: Default::default(),
    };
    b.fire(UiEvent::Pointer(e.widget_id(), at(PointerPhase::Move)));
    e.update(|e| e.set_selections(vec![Selection::caret(Position::new(0, 0))]));
    assert_eq!(draws(&b), 0);
    press(&b, &e, Key::Right, false);
    assert_eq!(draws(&b), 1);
}

#[test]
fn preedit_theme_and_key_filter() {
    let (_app, b, e) = setup();
    let id = e.widget_id();
    b.fire(UiEvent::TextPreedit(
        id,
        Preedit {
            text: "に".into(),
            cursor: 3,
        },
    ));
    assert_eq!(e.text(), "");
    b.fire(UiEvent::TextInput(id, "二".into()));
    assert_eq!(e.text(), "二");

    let light = e.with(|e| e.theme().background);
    b.fire(UiEvent::CanvasAppearance(
        id,
        CanvasAppearance {
            dark: true,
            ..Default::default()
        },
    ));
    assert_ne!(e.with(|e| e.theme().background), light);

    e.set_key_filter(|k| k.key == Key::Backspace);
    press(&b, &e, Key::Backspace, false);
    assert_eq!(e.text(), "二");
}
