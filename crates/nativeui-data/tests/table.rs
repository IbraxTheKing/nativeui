//! Tableau et chargement, sans écran.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_data::{Column, Load, Resource, SortOrder, Table};
use nativeui_platform::{Mutation, Prop, UiEvent, WidgetKind};

fn setup() -> Rc<RecordingBackend> {
    let b = RecordingBackend::new(presets::linux_gtk());
    nativeui_core::Context::install(b.clone());
    b
}

fn people() -> ListModel<(u64, &'static str)> {
    ListModel::from_vec(vec![(1, "Zoé"), (2, "Ali"), (3, "Mia")])
}

fn table(model: &ListModel<(u64, &'static str)>) -> Table<(u64, &'static str)> {
    Table::new(
        model,
        |p| p.0,
        vec![Column::new("Nom", |p: &(u64, &'static str)| p.1.into()).sorted_by(|a, b| a.1.cmp(b.1)), Column::new("N°", |p: &(u64, &'static str)| p.0.to_string()).align_end()],
    )
}

#[test]
fn the_selection_follows_the_item_through_sort_and_filter() {
    let _b = setup();
    let model = people();
    let t = table(&model);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    t.selection_changed().connect(move |p| s.borrow_mut().push(p.map(|p| p.0)));
    t.select(Some(0));
    assert_eq!(t.selected(), Some((1, "Zoé")));
    t.sort().set(Some((0, SortOrder::Ascending)));
    assert_eq!(t.data().view().to_vec(), [(2, "Ali"), (3, "Mia"), (1, "Zoé")]);
    assert_eq!(t.selected(), Some((1, "Zoé")));
    model.push((4, "Bob"));
    assert_eq!(t.selected(), Some((1, "Zoé")));
    t.data().set_filter(|p| p.1 != "Zoé");
    assert_eq!(t.selected(), None);
    t.sort().set(Some((0, SortOrder::Descending)));
    assert_eq!(t.data().view().to_vec(), [(3, "Mia"), (4, "Bob"), (2, "Ali")]);
    t.sort().set(None);
    assert_eq!(t.data().view().to_vec(), [(2, "Ali"), (3, "Mia"), (4, "Bob")]);
    assert_eq!(seen.borrow().first(), Some(&Some(1)));
    assert_eq!(seen.borrow().last(), Some(&None));
    // Une colonne sans comparaison ne trie pas, et ne panique pas.
    t.sort().set(Some((1, SortOrder::Ascending)));
    t.sort().set(Some((9, SortOrder::Ascending)));
}

fn scroll_area(b: &RecordingBackend) -> WidgetId {
    let made = |m: &Mutation| match m {
        Mutation::Create { id, kind: WidgetKind::ScrollArea } => Some(*id),
        _ => None,
    };
    b.log.borrow().iter().find_map(made).expect("zone défilante")
}

#[test]
fn rows_are_chosen_by_click_and_by_keyboard() {
    let b = setup();
    let t = table(&people());
    b.fire(UiEvent::ViewportChanged { id: scroll_area(&b), offset: 0.0, height: 300.0 });
    let rows: Vec<WidgetId> = b.log.borrow().iter().filter_map(|m| match m {
        Mutation::Set { id, prop: Prop::Focusable(true) } => Some(*id),
        _ => None,
    }).collect();
    assert_eq!(rows.len(), 3);
    b.fire(UiEvent::Clicked(rows[1]));
    assert_eq!(t.selected(), Some((2, "Ali")));
    let window = rows[0];
    b.fire(UiEvent::KeyboardFocus { window, widget: Some(rows[2]) });
    assert_eq!(t.selected(), Some((3, "Mia")));
    b.fire(UiEvent::Clicked(rows[0]));
    b.fire(UiEvent::KeyboardFocus { window, widget: None });
    b.fire(UiEvent::KeyboardFocus { window, widget: Some(rows[2]) });
    assert_eq!(t.selected(), Some((1, "Zoé")), "retour à la fenêtre");
}

#[test]
fn a_destroyed_table_releases_its_model() {
    let b = setup();
    let model = people();
    let t = table(&model);
    // Un vrai affichage, donc des lignes créées.
    b.fire(UiEvent::ViewportChanged { id: scroll_area(&b), offset: 0.0, height: 300.0 });
    t.delete_later();
    drop(t);
    assert_eq!(model.changed().slot_count(), 0);
}

fn wait(b: &RecordingBackend, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10));
        b.run_pending();
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_resource_reports_success_failure_and_panic() {
    let b = setup();
    let r = Resource::new();
    r.load(|| Ok(7));
    assert_eq!(r.state().get(), Load::Loading(None));
    wait(&b, || !r.state().get().is_loading());
    assert_eq!(r.state().get(), Load::Ready(7));
    r.load(|| Err("absent".into()));
    assert_eq!(r.state().get().value(), Some(&7), "l'ancienne valeur reste affichable");
    wait(&b, || !r.state().get().is_loading());
    assert_eq!(r.state().get(), Load::Failed("absent".into()));
    r.load(|| panic!("cassé"));
    wait(&b, || !r.state().get().is_loading());
    assert_eq!(r.state().get(), Load::Failed("cassé".into()));
}

#[test]
fn a_late_answer_never_replaces_a_newer_one() {
    let b = setup();
    let r = Resource::new();
    let (go, wait_for) = std::sync::mpsc::channel::<()>();
    let (tell, ended) = std::sync::mpsc::channel::<()>();
    r.load(move || {
        wait_for.recv().unwrap();
        tell.send(()).unwrap();
        Ok(1)
    });
    r.load(|| Ok(2));
    wait(&b, || !r.state().get().is_loading());
    go.send(()).unwrap();
    ended.recv().unwrap();
    std::thread::sleep(Duration::from_millis(20));
    b.run_pending();
    assert_eq!(r.state().get(), Load::Ready(2));
    r.clear();
    assert_eq!(r.state().get(), Load::Idle);
}
