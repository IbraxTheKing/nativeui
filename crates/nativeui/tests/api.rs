//! Tests de l'API publique sur le backend headless (aucun affichage requis).

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Mutation, Prop, UiEvent, WidgetKind};

fn app() -> (Application, std::rc::Rc<RecordingBackend>) {
    let b = RecordingBackend::new(presets::windows11());
    (Application::with_backend("test", b.clone()), b)
}

fn texts(log: &[Mutation]) -> Vec<String> {
    log.iter()
        .filter_map(|m| match m {
            Mutation::Set { prop: Prop::Text(t), .. } => Some(t.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn label_follows_property() {
    let (_app, b) = app();
    let n = Property::new(1);
    let l = Label::new("");
    l.bind(&n, |v| format!("{v} élément(s)"));
    b.take_log();
    n.set(3);
    assert_eq!(texts(&b.take_log()), vec!["3 élément(s)"]);
    assert_eq!(l.text(), "3 élément(s)");
}

#[test]
fn list_view_mirrors_model_incrementally() {
    let (_app, b) = app();
    let model = ListModel::from_vec(vec!["a".to_string(), "b".to_string()]);
    let view = ListView::new(&model, |s: &String| Label::new(s));
    let _ = view;
    b.take_log();

    model.insert(1, "x".into());
    let log = b.take_log();
    assert!(log.iter().any(|m| matches!(m, Mutation::Create { kind: WidgetKind::Label, .. })));
    assert!(log.iter().any(|m| matches!(m, Mutation::Insert { index: 1, .. })));

    model.remove(0);
    let log = b.take_log();
    assert!(log.iter().any(|m| matches!(m, Mutation::Destroy { .. })));
    assert!(!log.iter().any(|m| matches!(m, Mutation::Create { .. })), "pas de reconstruction complète");
}

#[test]
fn button_click_and_material_resolution() {
    let (_app, b) = app();
    let btn = PushButton::new("OK");
    let hits = Property::new(0);
    let h = hits.clone();
    btn.clicked().connect(move |_| h.update(|v| *v += 1));
    b.fire(UiEvent::Clicked(btn.widget_id()));
    assert_eq!(hits.get(), 1);

    let w = MainWindow::new();
    assert_eq!(w.set_material(Material::Surface), NativeMaterial::Mica);
    let c = Card::new();
    assert_eq!(c.set_material(Material::Glass), NativeMaterial::Acrylic);
}

#[test]
fn line_edit_reports_user_text() {
    let (_app, b) = app();
    let e = LineEdit::search();
    let seen = Property::new(String::new());
    let s = seen.clone();
    e.text_changed().connect(move |t| s.set(t.clone()));
    b.fire(UiEvent::TextChanged(e.widget_id(), "srv".into()));
    assert_eq!(seen.get(), "srv");
    assert_eq!(e.text(), "srv");
}

#[test]
fn pages_drive_navigation_and_titles() {
    let (_app, b) = app();
    let w = MainWindow::new();
    w.add_page(NavItem::new("a", "Accueil", StandardIcon::Home), &Label::new("A"));
    w.add_page(NavItem::new("b", "Réseau", StandardIcon::Network), &Label::new("B"));
    assert_eq!(w.current_page().as_deref(), Some("a"));
    b.take_log();
    b.fire(UiEvent::NavigationSelected(w.widget_id(), "b".into()));
    let log = b.take_log();
    assert!(log.contains(&Mutation::Set { id: w.widget_id(), prop: Prop::PageTitle("Réseau".into()) }));
    assert!(log.iter().any(|m| matches!(m, Mutation::Set { prop: Prop::CurrentPage(1), .. })));
    assert_eq!(w.current_page().as_deref(), Some("b"));

    let add = Action::new("add", "Ajouter").with_icon(StandardIcon::Add);
    w.add_action(&add);
    let hits = Property::new(0);
    let h = hits.clone();
    add.triggered().connect(move |_| h.update(|v| *v += 1));
    b.fire(UiEvent::ActionTriggered(w.widget_id(), "add".into()));
    assert_eq!(hits.get(), 1);
}
