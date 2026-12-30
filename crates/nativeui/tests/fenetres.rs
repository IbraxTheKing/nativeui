//! Plusieurs fenêtres : l'exemple `fenetres`, sans écran.

#[path = "../examples/fenetres.rs"]
#[allow(dead_code)]
mod exemple;

use std::rc::Rc;

use exemple::{Desk, Note};
use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_core::Context;
use nativeui_platform::{Mutation, Prop, UiEvent, WidgetKind};

fn created(log: &[Mutation], wanted: WidgetKind) -> Option<WidgetId> {
    log.iter().find_map(|m| match m {
        Mutation::Create { id, kind } if *kind == wanted => Some(*id),
        _ => None,
    })
}

#[test]
fn a_note_window_lives_on_its_own() {
    let b = RecordingBackend::new(presets::linux_gtk());
    let ctx = Context::install(b.clone());
    let note = |id, title: &str| Note { id, title: Property::new(title.into()), text: Property::default() };
    let (first, second) = (note(1, "Courses"), note(2, "Idées"));
    let desk = Rc::new(Desk::default());

    desk.show(&first);
    let log = b.take_log();
    let (window, title) = (created(&log, WidgetKind::Window).unwrap(), created(&log, WidgetKind::LineEdit).unwrap());
    desk.show(&second);
    desk.show(&first);
    assert_eq!(ctx.windows().len(), 2, "une note déjà ouverte n'a pas deux fenêtres");

    // Une modification retient la fenêtre ; revenir au départ la libère.
    b.fire(UiEvent::TextChanged(title, "Course".into()));
    b.fire(UiEvent::CloseRequested(window));
    assert_eq!(ctx.windows().len(), 2);
    b.fire(UiEvent::TextChanged(title, "Courses".into()));
    b.fire(UiEvent::CloseRequested(window));
    assert_eq!((ctx.windows().len(), desk.open.borrow().len()), (1, 1));

    // Fermée, elle ne suit plus la note ; rouverte, elle la montre.
    b.take_log();
    first.title.set("Marché".into());
    assert!(b.take_log().is_empty());
    desk.show(&first);
    assert!(b.take_log().iter().any(|m| matches!(m, Mutation::Set { prop: Prop::Text(t), .. } if t == "Marché")));

    // Détruites, les fenêtres rendent tout.
    ctx.windows().into_iter().for_each(|w| ctx.close_window(w));
    assert!(desk.open.borrow().is_empty());
    assert_eq!(Rc::strong_count(&desk), 1);
}
