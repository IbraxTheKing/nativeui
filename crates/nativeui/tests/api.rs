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
            Mutation::Set {
                prop: Prop::Text(t),
                ..
            } => Some(t.clone()),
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
    assert!(log.iter().any(|m| matches!(
        m,
        Mutation::Create {
            kind: WidgetKind::Label,
            ..
        }
    )));
    assert!(log
        .iter()
        .any(|m| matches!(m, Mutation::Insert { index: 1, .. })));

    model.remove(0);
    let log = b.take_log();
    assert!(log.iter().any(|m| matches!(m, Mutation::Destroy { .. })));
    assert!(
        !log.iter().any(|m| matches!(m, Mutation::Create { .. })),
        "pas de reconstruction complète"
    );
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
    w.add_page(
        NavItem::new("a", "Accueil", StandardIcon::Home),
        &Label::new("A"),
    );
    w.add_page(
        NavItem::new("b", "Réseau", StandardIcon::Network),
        &Label::new("B"),
    );
    assert_eq!(w.current_page().as_deref(), Some("a"));
    b.take_log();
    b.fire(UiEvent::NavigationSelected(w.widget_id(), "b".into()));
    let log = b.take_log();
    assert!(log.contains(&Mutation::Set {
        id: w.widget_id(),
        prop: Prop::PageTitle("Réseau".into())
    }));
    assert!(log.iter().any(|m| matches!(
        m,
        Mutation::Set {
            prop: Prop::CurrentPage(1),
            ..
        }
    )));
    assert_eq!(w.current_page().as_deref(), Some("b"));

    let add = Action::new("add", "Ajouter").with_icon(StandardIcon::Add);
    w.add_action(&add);
    let hits = Property::new(0);
    let h = hits.clone();
    add.triggered().connect(move |_| h.update(|v| *v += 1));
    b.fire(UiEvent::ActionTriggered(w.widget_id(), "add".into()));
    assert_eq!(hits.get(), 1);
}

#[test]
fn breakpoints_cascade_like_media_queries() {
    let (_app, b) = app();
    let w = MainWindow::new();
    w.resize(1200, 800);
    let columns = Property::new(4);
    let (c1, c2) = (columns.clone(), columns.clone());
    w.add_breakpoint(900, move |narrow| c1.set(if narrow { 2 } else { 4 }));
    w.add_breakpoint(560, move |narrow| c2.set(if narrow { 1 } else { 2 }));
    assert_eq!(columns.get(), 4, "fenêtre large : rien n'est appliqué");

    let resize = |width| {
        b.fire(UiEvent::Resized {
            window: w.widget_id(),
            width,
            height: 600,
        })
    };
    resize(800);
    assert_eq!(columns.get(), 2);
    resize(500);
    assert_eq!(columns.get(), 1);
    resize(1000);
    assert_eq!(columns.get(), 4, "le plus étroit est défait en premier");
    resize(400);
    assert_eq!(columns.get(), 1, "le plus étroit a le dernier mot");
    resize(700);
    assert_eq!(columns.get(), 2);

    // Ajouté alors que la fenêtre est déjà étroite : appliqué tout de suite.
    let late = Property::new(false);
    let l = late.clone();
    w.add_breakpoint(720, move |narrow| l.set(narrow));
    assert!(late.get());
}

#[test]
fn grid_set_cell_moves_child_in_place() {
    let (_app, b) = app();
    let g = GridLayout::new();
    let (a, c) = (Label::new("a"), Label::new("c"));
    g.add_widget(&a, 0, 0);
    g.add_widget(&c, 0, 1);
    b.take_log();
    g.set_cell(&c, 1, 0, 1, 1);
    let log = b.take_log();
    assert!(log.contains(&Mutation::Set {
        id: c.widget_id(),
        prop: Prop::GridCell {
            row: 1,
            column: 0,
            row_span: 1,
            column_span: 1
        }
    }));
    assert!(log.contains(&Mutation::Insert {
        parent: g.widget_id(),
        child: c.widget_id(),
        index: 1
    }));
}

#[test]
fn list_view_asks_for_native_row_animations() {
    let (_app, b) = app();
    let model = ListModel::from_vec(vec!["a".to_string()]);
    let view = ListView::new(&model, |s: &String| Label::new(s));
    let log = b.take_log();
    assert!(log.contains(&Mutation::Set {
        id: view.widget_id(),
        prop: Prop::AnimatedChildren(true)
    }));
}

#[test]
fn tab_widget_tracks_tabs_and_selection() {
    let (_app, b) = app();
    let tabs = TabWidget::new();
    let (a, z) = (Label::new("a"), Label::new("z"));
    assert_eq!(tabs.add_tab(&a, "a.rs"), 0);
    assert_eq!(tabs.current_index(), Some(0));
    assert_eq!(tabs.add_tab(&z, "z.rs"), 1);
    tabs.set_current_index(1);
    tabs.set_tab_modified(1, true);
    let log = b.take_log();
    assert!(log.iter().any(
        |m| matches!(m, Mutation::Set { prop: Prop::Tabs(t), .. } if t.len() == 2 && t[1].modified)
    ));

    // La fermeture est seulement demandée : l'application décide.
    let asked = std::rc::Rc::new(std::cell::Cell::new(None));
    let a2 = asked.clone();
    tabs.close_requested().connect(move |i| a2.set(Some(*i)));
    b.fire(UiEvent::TabCloseRequested(tabs.widget_id(), 1));
    assert_eq!(asked.get(), Some(1));
    assert_eq!(tabs.count(), 2);

    tabs.remove_tab(1);
    assert_eq!(tabs.count(), 1);
    assert_eq!(tabs.current_index(), Some(0));
    b.fire(UiEvent::SelectionChanged(tabs.widget_id(), Some(0)));
    assert_eq!(tabs.index_of(&a), Some(0));
}

#[test]
fn splitter_has_two_slots() {
    let (_app, b) = app();
    let s = Splitter::new(Orientation::Horizontal);
    let (a, z, y) = (Label::new("a"), Label::new("z"), Label::new("y"));
    s.set_start(&a);
    s.set_end(&z);
    s.set_end(&y);
    s.set_position(240);
    let log = b.take_log();
    assert!(log.iter().any(|m| matches!(
        m,
        Mutation::Create {
            kind: WidgetKind::Splitter(_),
            ..
        }
    )));
    assert!(log
        .iter()
        .any(|m| matches!(m, Mutation::Remove { child, .. } if *child == z.widget_id())));
    b.fire(UiEvent::SplitMoved(s.widget_id(), 300));
    assert_eq!(s.position(), 300);
}

#[test]
fn menu_actions_are_routed_and_greyed() {
    let (_app, b) = app();
    let w = MainWindow::new();
    let save = Action::new("file.save", "Enregistrer").with_shortcut("Primary+S");
    let hits = std::rc::Rc::new(std::cell::Cell::new(0));
    let h = hits.clone();
    save.triggered().connect(move |_| h.set(h.get() + 1));
    w.set_menu_bar(&[Menu::new("Fichier")
        .action(&save)
        .separator()
        .submenu(Menu::new("Récents"))]);
    b.fire(UiEvent::ActionTriggered(w.widget_id(), "file.save".into()));
    assert_eq!(hits.get(), 1);
    b.take_log();
    w.set_action_enabled("file.save", false);
    let log = b.take_log();
    let menu = log.iter().find_map(|m| match m {
        Mutation::Set {
            prop: Prop::MenuBar(m),
            ..
        } => Some(m.clone()),
        _ => None,
    });
    let menu = menu.expect("menus renvoyés");
    match &menu[0].entries[0] {
        nativeui_platform::MenuEntry::Item(i) => {
            assert!(!i.enabled);
            assert!(i.shortcut.unwrap().primary);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn canvas_draws_once_and_routes_input() {
    let (_app, b) = app();
    let canvas = Canvas::new();
    let id = canvas.widget_id();
    canvas.set_font(CanvasFont {
        family: FontFamily::Monospace,
        size: 13.0,
    });
    canvas.capture_shortcuts(&["Primary+Z", "Primary+Shift+Left"]);
    b.take_log();

    let ops = vec![DrawOp::Rect {
        x: 0.0,
        y: 0.0,
        width: 4.0,
        height: 4.0,
        color: Color::hex("#ff0000"),
    }];
    canvas.draw(ops.clone());
    canvas.draw(ops);
    let sent = b
        .take_log()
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
        .count();
    assert_eq!(sent, 1, "liste identique : pas de nouvel envoi");

    let typed = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let t = typed.clone();
    canvas
        .text_input()
        .connect(move |s| t.borrow_mut().push_str(s));
    let keys = std::rc::Rc::new(std::cell::Cell::new(0));
    let k = keys.clone();
    canvas.key_pressed().connect(move |_| k.set(k.get() + 1));
    b.fire(UiEvent::TextInput(id, "é".into()));
    b.fire(UiEvent::KeyPressed(
        id,
        KeyEvent {
            key: Key::Left,
            modifiers: Modifiers::default(),
        },
    ));
    b.fire(UiEvent::CanvasResized(id, 300.0, 200.0));
    b.fire(UiEvent::CanvasMetrics(
        id,
        CanvasMetrics {
            char_width: 8.0,
            line_height: 18.0,
            ascent: 14.0,
        },
    ));
    b.fire(UiEvent::FocusChanged(id, true));
    assert_eq!(&*typed.borrow(), "é");
    assert_eq!(keys.get(), 1);
    assert_eq!(canvas.size(), (300.0, 200.0));
    assert_eq!(canvas.metrics().line_height, 18.0);
    assert!(canvas.has_focus());

    // Composition IME : signal seulement si elle change ; vide = terminée.
    let pre = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let p = pre.clone();
    canvas
        .preedit_changed()
        .connect(move |e| p.borrow_mut().push(e.clone()));
    let kana = Preedit {
        text: "かな".into(),
        cursor: "かな".len(),
    };
    b.fire(UiEvent::TextPreedit(id, kana.clone()));
    b.fire(UiEvent::TextPreedit(id, kana.clone()));
    assert_eq!(canvas.preedit(), kana);
    b.fire(UiEvent::TextPreedit(id, Preedit::default()));
    assert_eq!(pre.borrow().len(), 2);
    assert!(canvas.preedit().is_empty());

    clipboard::set_text("copié").unwrap();
    let got = std::rc::Rc::new(std::cell::RefCell::new(None));
    let g = got.clone();
    clipboard::request_text(move |t| *g.borrow_mut() = t).unwrap();
    assert_eq!(got.borrow().as_deref(), Some("copié"));
    let _ = WidgetKind::Canvas;
}

#[test]
fn context_menu_dialogs_and_close_guard() {
    use nativeui::system::{self, DialogInput};
    use nativeui_core::testing::{presets, RecordingBackend};
    use nativeui_platform::{Mutation, Prop, UiEvent};
    use std::cell::RefCell;
    use std::rc::Rc;

    let b = RecordingBackend::new(presets::linux_gtk());
    let _app = Application::with_backend("test.system", b.clone());
    let list = ListWidget::new();
    let window = MainWindow::new();

    // Clic droit : la liste signale la ligne, l'application ouvre un menu
    // dont l'entrée choisie déclenche son action.
    let asked = Rc::new(RefCell::new(None));
    let a = asked.clone();
    list.context_menu_requested()
        .connect(move |&(row, _, _)| *a.borrow_mut() = Some(row));
    b.fire(UiEvent::ContextMenuRequested {
        id: list.widget_id(),
        row: Some(2),
        x: 4.0,
        y: 5.0,
    });
    assert_eq!(*asked.borrow(), Some(Some(2)));
    let hit = Rc::new(RefCell::new(false));
    let h = hit.clone();
    let rename = Action::new("ctx.rename", "Renommer");
    rename.triggered().connect(move |_| *h.borrow_mut() = true);
    list.popup_menu(&Menu::new("").action(&rename), 4.0, 5.0);
    assert!(b.take_log().iter().any(|m| matches!(
        m,
        Mutation::Set {
            prop: Prop::PopupMenu { .. },
            ..
        }
    )));
    b.fire(UiEvent::ActionTriggered(
        list.widget_id(),
        "ctx.rename".into(),
    ));
    assert!(*hit.borrow());

    // Dialogue avec saisie.
    let got = Rc::new(RefCell::new(None));
    let g = got.clone();
    system::ask_text(
        Some(&window),
        "Renommer",
        "",
        "OK",
        DialogInput {
            text: "a.txt".into(),
            ..Default::default()
        },
        move |t| *g.borrow_mut() = Some(t),
    )
    .unwrap();
    assert!(b.answer_dialog(Some(0), "b.txt"));
    assert_eq!(*got.borrow(), Some(Some("b.txt".to_string())));

    // Fermeture gardée : la fenêtre reste ouverte jusqu'à `close()`.
    window.set_confirm_close(true);
    b.take_log();
    b.fire(UiEvent::CloseRequested(window.widget_id()));
    assert!(!b
        .take_log()
        .iter()
        .any(|m| matches!(m, Mutation::Close { .. })));
    window.close();
    assert!(b
        .take_log()
        .iter()
        .any(|m| matches!(m, Mutation::Close { .. })));
}
