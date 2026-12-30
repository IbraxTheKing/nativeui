//! Composants personnalisés : état, durée de vie, mesure, focus, vues natives.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Mutation, Prop, UiEvent};

fn setup() -> Rc<RecordingBackend> {
    let b = RecordingBackend::new(presets::android16());
    nativeui_core::Context::install(b.clone());
    b
}

struct CounterState {
    value: Property<i32>,
    label: Label,
    _alive: Rc<()>,
}

fn counter(alive: &Rc<()>) -> (Component<CounterState>, PushButton) {
    let root = HBoxLayout::new();
    let (label, more) = (Label::new("0"), PushButton::new("+"));
    root.add_widget(&label);
    root.add_widget(&more);
    let me = Component::new(&root, CounterState { value: Property::new(0), label, _alive: alive.clone() });
    me.on(more.clicked(), |me, _| me.value.update(|v| *v += 1));
    me.observe(&me.value, |me, v| me.label.set_text(&v.to_string()));
    (me, more)
}

#[test]
fn a_component_lives_with_its_widget_and_is_freed_with_it() {
    let b = setup();
    let alive = Rc::new(());
    let page = VBoxLayout::new();
    let (component, more) = counter(&alive);
    page.add_widget(&component);
    let (value, weak) = (component.value.clone(), component.downgrade());
    // Aucun clone gardé par l'application : le widget suffit.
    drop(component);
    b.fire(UiEvent::Clicked(more.widget_id()));
    assert_eq!(value.get(), 1);
    assert!(b.take_log().iter().any(|m| matches!(m, Mutation::Set { prop: Prop::Text(t), .. } if t == "1")));

    page.delete_later();
    assert!(weak.upgrade().is_none());
    assert_eq!(Rc::strong_count(&alive), 1, "état libéré, sans cycle");
    assert_eq!(value.changed().slot_count(), 0);
}

#[test]
fn a_kept_component_outlives_its_widget_without_reacting() {
    let _b = setup();
    let alive = Rc::new(());
    let (component, _) = counter(&alive);
    component.delete_later();
    assert!(!component.is_alive());
    component.value.set(5);
    assert_eq!(component.value.get(), 5);
    drop(component);
    assert_eq!(Rc::strong_count(&alive), 1);
}

#[test]
fn on_destroy_runs_once_children_first() {
    let _b = setup();
    let order = Rc::new(RefCell::new(Vec::new()));
    let (page, label) = (VBoxLayout::new(), Label::new("x"));
    page.add_widget(&label);
    for (w, name) in [(page.widget_id(), "page"), (label.widget_id(), "label")] {
        let o = order.clone();
        nativeui_core::Context::current().own(w, Connection::new(move || o.borrow_mut().push(name)));
    }
    page.delete_later();
    page.delete_later();
    assert_eq!(*order.borrow(), ["label", "page"]);
}

#[test]
fn focus_enters_and_leaves_a_group_once() {
    let b = setup();
    let window = MainWindow::new();
    let (page, group) = (VBoxLayout::new(), HBoxLayout::new());
    let (first, second, other) = (LineEdit::new(), LineEdit::new(), LineEdit::new());
    group.add_widget(&first);
    group.add_widget(&second);
    page.add_widget(&group);
    page.add_widget(&other);
    window.set_central_widget(&page);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    group.on_focus_changed(move |on| s.borrow_mut().push(on));

    let focus = |w: Option<&LineEdit>| b.fire(UiEvent::KeyboardFocus { window: window.widget_id(), widget: w.map(|w| w.widget_id()) });
    focus(Some(&first));
    focus(Some(&second));
    assert!(group.has_focus() && second.has_focus() && !first.has_focus());
    focus(Some(&other));
    focus(Some(&first));
    // Le widget qui a le focus disparaît : son groupe l'apprend du système.
    first.delete_later();
    assert!(!first.has_focus());
    focus(None);
    assert_eq!(*seen.borrow(), [true, false, true, false]);
}

#[test]
fn a_measured_canvas_follows_its_width() {
    let b = setup();
    let canvas = Canvas::new();
    let lines = Rc::new(Cell::new(1000.0));
    let l = lines.clone();
    // 1000 px de texte, 20 px par ligne.
    canvas.on_measure(move |w| (100.0, (l.get() / w.max(100.0)).ceil() * 20.0));
    let sizes = || -> Vec<(i32, i32)> {
        let log = b.take_log();
        log.iter().filter_map(|m| if let Mutation::Set { prop: Prop::MinSize { width, height }, .. } = m { Some((*width, *height)) } else { None }).collect()
    };
    assert_eq!(sizes(), [(100, 200)]);
    b.fire(UiEvent::CanvasResized(canvas.widget_id(), 500.0, 200.0));
    assert_eq!(sizes(), [(100, 40)]);
    // Même largeur : la nouvelle hauteur ne relance rien.
    b.fire(UiEvent::CanvasResized(canvas.widget_id(), 500.0, 40.0));
    assert!(sizes().is_empty());
    lines.set(2000.0);
    canvas.update_measure();
    assert_eq!(sizes(), [(100, 80)]);
}
