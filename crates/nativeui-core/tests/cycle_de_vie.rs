//! Destruction : ordre, ressources, événements tardifs (sans la façade).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_core::{Connection, Context, Property};
use nativeui_platform::{Mutation, Orientation, Prop, UiEvent, WidgetId, WidgetKind};

fn context() -> (Context, Rc<RecordingBackend>) {
    let b = RecordingBackend::new(presets::linux_gtk());
    (Context::install(b.clone()), b)
}

fn destroyed(log: &[Mutation]) -> Vec<WidgetId> {
    log.iter().filter_map(|m| if let Mutation::Destroy { id } = m { Some(*id) } else { None }).collect()
}

#[test]
fn children_go_first_and_each_widget_once() {
    let (ctx, b) = context();
    let root = ctx.create(WidgetKind::Box(Orientation::Vertical));
    let inner = ctx.create(WidgetKind::Box(Orientation::Horizontal));
    let leaf = ctx.create(WidgetKind::Label);
    ctx.append(root, inner);
    ctx.append(inner, leaf);
    ctx.destroy(root);
    ctx.destroy(root);
    ctx.destroy(leaf);
    assert_eq!(destroyed(&b.take_log()), vec![leaf, inner, root]);
}

#[test]
fn owned_resources_are_released_before_the_native_widget() {
    let (ctx, b) = context();
    let id = ctx.create(WidgetKind::Label);
    let (b2, released) = (b.clone(), Rc::new(Cell::new(0)));
    let r = released.clone();
    b.take_log();
    ctx.own(id, Connection::new(move || {
        assert!(destroyed(&b2.take_log()).is_empty());
        r.set(r.get() + 1);
    }));
    ctx.destroy(id);
    ctx.destroy(id);
    assert_eq!(released.get(), 1);
    // Confiée trop tard : libérée tout de suite, jamais oubliée.
    let r = released.clone();
    ctx.own(id, Connection::new(move || r.set(r.get() + 1)));
    assert_eq!(released.get(), 2);
}

#[test]
fn a_release_may_destroy_other_widgets() {
    let (ctx, b) = context();
    let root = ctx.create(WidgetKind::Box(Orientation::Vertical));
    let (a, z) = (ctx.create(WidgetKind::Label), ctx.create(WidgetKind::Label));
    ctx.append(root, a);
    ctx.append(root, z);
    let c = ctx.clone();
    ctx.own(a, Connection::new(move || c.destroy(z)));
    ctx.destroy(root);
    let mut ids = destroyed(&b.take_log());
    ids.sort_by_key(|i| i.0);
    assert_eq!(ids, vec![root, a, z]);
}

#[test]
fn a_destroyed_widget_receives_and_sends_nothing() {
    let (ctx, b) = context();
    let id = ctx.create(WidgetKind::Label);
    let hits = Rc::new(Cell::new(0));
    let (h, p) = (hits.clone(), Property::new(0));
    ctx.on_event(id, Rc::new(move |_| h.set(h.get() + 1)));
    let c = ctx.clone();
    ctx.own(id, p.observe(move |v| c.set(id, Prop::Text(v.to_string()))));
    ctx.destroy(id);
    b.take_log();
    b.fire(UiEvent::Clicked(id));
    p.set(1);
    ctx.set(id, Prop::Text("trop tard".into()));
    assert_eq!((hits.get(), b.take_log().len(), p.changed().slot_count()), (0, 0, 0));
}

#[test]
fn a_handler_may_destroy_its_own_widget() {
    let (ctx, b) = context();
    let id = ctx.create(WidgetKind::Button);
    let order = Rc::new(RefCell::new(Vec::new()));
    let (c, o) = (ctx.clone(), order.clone());
    ctx.add_handler(id, Rc::new(move |_| {
        o.borrow_mut().push("premier");
        c.destroy(id);
    }));
    let o = order.clone();
    ctx.add_handler(id, Rc::new(move |_| o.borrow_mut().push("second")));
    b.fire(UiEvent::Clicked(id));
    assert_eq!(*order.borrow(), vec!["premier"]);
}

#[test]
fn a_handler_may_own_what_touches_the_tree() {
    struct DestroyOnDrop(Context, WidgetId);
    impl Drop for DestroyOnDrop {
        fn drop(&mut self) {
            self.0.destroy(self.1);
        }
    }
    let (ctx, _b) = context();
    let (id, other) = (ctx.create(WidgetKind::Button), ctx.create(WidgetKind::Label));
    let guard = DestroyOnDrop(ctx.clone(), other);
    ctx.on_event(id, Rc::new(move |_| {
        let _ = &guard;
    }));
    ctx.destroy(id);
    assert!(!ctx.exists(other));
}

#[test]
fn closing_a_guarded_window_is_the_application_choice() {
    let (ctx, b) = context();
    let w = ctx.create(WidgetKind::Window);
    ctx.set_close_guard(w, true);
    b.fire(UiEvent::CloseRequested(w));
    assert!(ctx.exists(w));
    ctx.close_window(w);
    assert!(!ctx.exists(w) && ctx.windows().is_empty());
}
