//! Couche mobile sur un backend simulé qui déclare les capacités du contrat.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_mobile::*;
use nativeui_platform::{LifecycleEvent, Mutation, Prop, UiEvent};

fn android() -> (Application, Rc<RecordingBackend>) {
    let b = RecordingBackend::new(presets::android16());
    (Application::with_backend("test.mobile", b.clone()), b)
}

fn touch(finger: u64, phase: TouchPhase, x: f32, y: f32, time_ms: u64) -> TouchEvent {
    TouchEvent {
        finger,
        phase,
        x,
        y,
        time_ms,
    }
}

/// Navigateur dont chaque écran note ses apparitions.
fn navigator() -> (Navigator, Rc<RefCell<Vec<String>>>) {
    let nav = Navigator::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    for name in ["liste", "note"] {
        let log = log.clone();
        nav.register(name, move |arg| {
            let label = format!("{name}{arg}");
            let (a, d) = (log.clone(), log.clone());
            let (la, ld) = (label.clone(), label.clone());
            Screen::new(label.clone(), &Label::new(&label))
                .on_appear(move || a.borrow_mut().push(format!("+{la}")))
                .on_disappear(move || d.borrow_mut().push(format!("-{ld}")))
        });
    }
    (nav, log)
}

fn take(log: &RefCell<Vec<String>>) -> Vec<String> {
    std::mem::take(&mut log.borrow_mut())
}

#[test]
fn screens_appear_and_disappear_in_order() {
    let (_app, b) = android();
    let (nav, log) = navigator();
    nav.push("liste").unwrap();
    nav.push("note/1").unwrap();
    assert_eq!(take(&log), ["+liste", "-liste", "+note1"]);
    assert_eq!(
        (nav.depth(), nav.title(), nav.route()),
        (2, "note1".into(), Some("note/1".into()))
    );

    b.fire(UiEvent::Lifecycle(LifecycleEvent::ApplicationSuspended));
    // Naviguer en arrière-plan n'affiche rien.
    nav.push("note/2").unwrap();
    assert_eq!(take(&log), ["-note1"]);
    b.fire(UiEvent::Lifecycle(LifecycleEvent::ApplicationResumed));
    assert_eq!(take(&log), ["+note2"]);

    assert!(nav.pop_to_root());
    assert_eq!(take(&log), ["-note2", "+liste"]);
    assert!(!nav.pop());
    assert_eq!(nav.push("absent/3"), Err(UnknownRoute("absent/3".into())));
}

#[test]
fn popped_screens_are_destroyed_after_the_transition() {
    let (_app, b) = android();
    let (nav, _log) = navigator();
    nav.push("liste").unwrap();
    nav.push("note/1").unwrap();
    b.take_log();
    nav.pop();
    // Ouvrir un écran pendant que l'ancien finit sa transition.
    nav.push("note/2").unwrap();
    let destroyed = |log: &[Mutation]| {
        log.iter()
            .filter(|m| matches!(m, Mutation::Destroy { .. }))
            .count()
    };
    let log = b.take_log();
    assert_eq!(destroyed(&log), 0);
    let pages: Vec<_> = log
        .iter()
        .filter_map(|m| {
            if let Mutation::Set {
                prop: Prop::CurrentPage(i),
                ..
            } = m
            {
                Some(*i)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(pages, [0, 2]);
    b.fire_timers();
    assert_eq!(destroyed(&b.take_log()), 1);
}

#[test]
fn back_goes_to_the_screen_then_pops_then_exits() {
    let (_app, b) = android();
    let (nav, _log) = navigator();
    let window = MainWindow::new();
    window.set_central_widget(&nav);
    nav.handle_back(&window);
    let guard = Rc::new(Cell::new(true));
    let g = guard.clone();
    nav.register("saisie", move |_| {
        let g = g.clone();
        Screen::new("Saisie", &Label::new("")).on_back(move || g.get())
    });
    let exits = Rc::new(Cell::new(0));
    let e = exits.clone();
    nav.exit_requested().connect(move |_| e.set(e.get() + 1));

    nav.push("liste").unwrap();
    nav.push("saisie").unwrap();
    let back = || b.fire(UiEvent::BackRequested(window.widget_id()));
    back();
    assert_eq!(nav.depth(), 2);
    guard.set(false);
    back();
    assert_eq!((nav.depth(), exits.get()), (1, 0));
    back();
    assert_eq!((nav.depth(), exits.get()), (1, 1));
}

#[test]
fn stack_survives_a_restart() {
    let (_app, _b) = android();
    let (nav, _log) = navigator();
    nav.push("liste").unwrap();
    nav.push("note/7/annexe").unwrap();
    let saved = nav.save();

    let (again, log) = navigator();
    again.restore(&saved).unwrap();
    assert_eq!(again.save(), saved);
    // Les écrans recouverts n'apparaissent pas.
    assert_eq!(take(&log), ["+note7/annexe"]);
    assert!(again.restore(&["liste".into(), "disparu".into()]).is_err());
    assert_eq!(again.save(), saved);
}

#[test]
fn safe_area_follows_notch_keyboard_and_rotation() {
    let (_app, b) = android();
    let window = MainWindow::new();
    let info = ScreenInfo::of(&window);
    let area = SafeArea::new(&info, &Label::new("contenu"));
    window.set_central_widget(&area);
    let classes = Rc::new(RefCell::new(vec![]));
    let c = classes.clone();
    info.size_class_changed()
        .connect(move |v| c.borrow_mut().push(*v));
    b.take_log();

    let portrait = ScreenMetrics {
        width: 390.0,
        height: 844.0,
        safe_area: Insets::new(47.2, 0.0, 34.0, 0.0),
        ..Default::default()
    };
    let landscape = ScreenMetrics {
        width: 844.0,
        height: 390.0,
        orientation: ScreenOrientation::LandscapeLeft,
        safe_area: Insets::new(0.0, 47.0, 21.0, 47.0),
        keyboard: 0.0,
    };
    let fire = |metrics| {
        b.fire(UiEvent::ScreenChanged {
            window: window.widget_id(),
            metrics,
        })
    };
    fire(portrait);
    fire(portrait);
    fire(ScreenMetrics {
        keyboard: 336.0,
        ..portrait
    });
    assert!(info.keyboard_visible());
    fire(landscape);
    let margins: Vec<_> = b
        .take_log()
        .into_iter()
        .filter_map(|m| match m {
            Mutation::Set {
                id,
                prop: Prop::Margins(m),
            } if id == area.widget_id() => Some((m.top, m.right, m.bottom, m.left)),
            _ => None,
        })
        .collect();
    // Le clavier recouvre la zone du bas, il ne s'y ajoute pas.
    assert_eq!(margins, [(48, 0, 34, 0), (48, 0, 336, 0), (0, 47, 21, 47)]);
    assert_eq!(*classes.borrow(), [SizeClass::Expanded]);
}

#[test]
fn services_are_explicit_on_every_platform() {
    let (_app, b) = android();
    let window = MainWindow::new();
    let info = ScreenInfo::of(&window);
    info.set_keyboard_visible(true).unwrap();
    info.set_orientation_lock(OrientationLock::Portrait)
        .unwrap();
    assert_eq!(b.soft_keyboard.get(), Some((window.widget_id(), true)));
    assert_eq!(
        b.orientation_lock.get(),
        Some((window.widget_id(), OrientationLock::Portrait))
    );
    let got = Rc::new(Cell::new(None));
    let g = got.clone();
    request_permission(Permission::Camera, move |s| g.set(Some(s))).unwrap();
    let (asked, done) = b.permissions.borrow_mut().remove(0);
    assert_eq!(asked, Permission::Camera);
    done(PermissionStatus::Limited);
    assert_eq!(got.get(), Some(PermissionStatus::Limited));

    // Desktop : erreurs explicites, et la taille suffit à la classe.
    let d = RecordingBackend::new(presets::linux_gtk());
    let _app = Application::with_backend("test.desktop", d.clone());
    let window = MainWindow::new();
    let info = ScreenInfo::of(&window);
    assert!(matches!(
        info.set_keyboard_visible(true),
        Err(PlatformError::Unsupported(_))
    ));
    assert!(request_permission(Permission::Camera, |_| panic!("jamais appelé")).is_err());
    d.fire(UiEvent::Resized {
        window: window.widget_id(),
        width: 700,
        height: 500,
    });
    assert_eq!(info.size_class(), SizeClass::Medium);
    assert_eq!(info.metrics().insets(), Insets::default());
}

#[test]
fn taps_long_press_pan_and_swipe() {
    use TouchPhase::*;
    let mut r = GestureRecognizer::new(GestureSettings::default());
    let mut tap = |t, x| {
        [
            touch(1, Began, x, 5.0, t),
            touch(1, Ended, x + 3.0, 5.0, t + 50),
        ]
        .iter()
        .flat_map(|e| r.touch(e))
        .collect::<Vec<_>>()
    };
    assert_eq!(
        tap(0, 5.0),
        [Gesture::Tap {
            x: 8.0,
            y: 5.0,
            count: 1
        }]
    );
    assert_eq!(
        tap(200, 5.0),
        [Gesture::Tap {
            x: 8.0,
            y: 5.0,
            count: 2
        }]
    );
    assert_eq!(
        tap(900, 5.0),
        [Gesture::Tap {
            x: 8.0,
            y: 5.0,
            count: 1
        }]
    );
    assert_eq!(
        tap(1000, 200.0),
        [Gesture::Tap {
            x: 203.0,
            y: 5.0,
            count: 1
        }]
    );

    r.touch(&touch(1, Began, 5.0, 5.0, 2000));
    assert_eq!(r.tick(2499), None);
    assert_eq!(r.tick(2500), Some(Gesture::LongPress { x: 5.0, y: 5.0 }));
    // Relâcher après un appui long n'est pas un toucher.
    assert_eq!(r.touch(&touch(1, Ended, 5.0, 5.0, 2600)), []);

    r.touch(&touch(1, Began, 0.0, 0.0, 3000));
    assert_eq!(r.touch(&touch(1, Moved, 6.0, 0.0, 3010)), []);
    let g = r.touch(&touch(1, Moved, 40.0, 0.0, 3030));
    assert!(
        matches!(g[..], [Gesture::Pan { phase: GesturePhase::Began, .. }, Gesture::Pan { phase: GesturePhase::Changed, dx, .. }] if dx == 40.0)
    );
    let g = r.touch(&touch(1, Ended, 90.0, 0.0, 3050));
    assert!(
        matches!(g[..], [_, Gesture::Pan { phase: GesturePhase::Ended, dx, .. }, Gesture::Swipe { direction: Direction::Right, .. }] if dx == 90.0),
        "{g:?}"
    );

    // Le doigt s'arrête avant de se lever : pas de balayage.
    r.touch(&touch(1, Began, 0.0, 0.0, 4000));
    r.touch(&touch(1, Moved, 0.0, 90.0, 4050));
    let g = r.touch(&touch(1, Ended, 0.0, 90.0, 4600));
    assert!(
        matches!(
            g[..],
            [Gesture::Pan {
                phase: GesturePhase::Ended,
                ..
            }]
        ),
        "{g:?}"
    );
}

#[test]
fn pinch_and_cancel() {
    use TouchPhase::*;
    let mut r = GestureRecognizer::new(GestureSettings::default());
    r.touch(&touch(1, Began, 0.0, 0.0, 0));
    assert_eq!(
        r.touch(&touch(2, Began, 100.0, 0.0, 5)),
        [Gesture::Pinch {
            phase: GesturePhase::Began,
            x: 50.0,
            y: 0.0,
            scale: 1.0
        }]
    );
    assert_eq!(r.deadline(), None);
    assert_eq!(
        r.touch(&touch(2, Moved, 200.0, 0.0, 20)),
        [Gesture::Pinch {
            phase: GesturePhase::Changed,
            x: 100.0,
            y: 0.0,
            scale: 2.0
        }]
    );
    assert_eq!(
        r.touch(&touch(1, Ended, 0.0, 0.0, 30)),
        [Gesture::Pinch {
            phase: GesturePhase::Ended,
            x: 100.0,
            y: 0.0,
            scale: 2.0
        }]
    );
    // Le doigt restant ne commence pas un nouveau geste.
    assert_eq!(r.touch(&touch(2, Moved, 0.0, 0.0, 40)), []);
    assert_eq!(r.touch(&touch(2, Ended, 0.0, 0.0, 50)), []);

    r.touch(&touch(3, Began, 0.0, 0.0, 100));
    r.touch(&touch(3, Moved, 50.0, 0.0, 110));
    let g = r.touch(&touch(3, Cancelled, 50.0, 0.0, 120));
    assert!(matches!(
        g[..],
        [Gesture::Pan {
            phase: GesturePhase::Cancelled,
            ..
        }]
    ));
    r.touch(&touch(4, Began, 0.0, 0.0, 200));
    assert!(matches!(
        r.touch(&touch(4, Ended, 0.0, 0.0, 210))[..],
        [Gesture::Tap { count: 1, .. }]
    ));
}

#[test]
fn detector_uses_touch_on_mobile_and_mouse_on_desktop() {
    let (_app, b) = android();
    let label = Label::new("x");
    let seen = Rc::new(RefCell::new(vec![]));
    let s = seen.clone();
    b.take_log();
    GestureDetector::attach(&label)
        .recognized()
        .connect(move |g| s.borrow_mut().push(*g));
    assert!(b.take_log().iter().any(|m| matches!(
        m,
        Mutation::Set {
            prop: Prop::ReportTouch(true),
            ..
        }
    )));
    b.fire(UiEvent::Touch(
        label.widget_id(),
        touch(1, TouchPhase::Began, 1.0, 1.0, 10),
    ));
    b.fire_timers();
    assert_eq!(*seen.borrow(), [Gesture::LongPress { x: 1.0, y: 1.0 }]);

    let d = RecordingBackend::new(presets::windows11());
    let _app = Application::with_backend("test.desktop", d.clone());
    let canvas = Canvas::new();
    let s = seen.clone();
    GestureDetector::attach(&canvas)
        .recognized()
        .connect(move |g| s.borrow_mut().push(*g));
    assert!(!d.take_log().iter().any(|m| matches!(
        m,
        Mutation::Set {
            prop: Prop::ReportTouch(_),
            ..
        }
    )));
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        d.fire(UiEvent::Pointer(
            canvas.widget_id(),
            PointerEvent {
                phase,
                x: 2.0,
                y: 2.0,
                button: MouseButton::Primary,
                clicks: 1,
                modifiers: Default::default(),
            },
        ));
    }
    assert_eq!(
        seen.borrow().last(),
        Some(&Gesture::Tap {
            x: 2.0,
            y: 2.0,
            count: 1
        })
    );
}

/// Derniers `Prop::Visible` reçus, par widget.
fn visibility(log: &[Mutation]) -> Vec<bool> {
    let mut last: Vec<(WidgetId, bool)> = Vec::new();
    for m in log {
        if let Mutation::Set {
            id,
            prop: Prop::Visible(v),
        } = m
        {
            last.retain(|(w, _)| w != id);
            last.push((*id, *v));
        }
    }
    last.sort();
    last.into_iter().map(|(_, v)| v).collect()
}

fn resize(b: &RecordingBackend, window: &MainWindow, width: f32) {
    b.fire(UiEvent::ScreenChanged {
        window: window.widget_id(),
        metrics: ScreenMetrics {
            width,
            height: 800.0,
            ..Default::default()
        },
    });
}

#[test]
fn tabs_move_from_the_bottom_to_the_side() {
    let (_app, b) = android();
    let window = MainWindow::new();
    let info = ScreenInfo::of(&window);
    let tabs = AdaptiveTabs::new(&info);
    tabs.add_tab("Accueil", StandardIcon::Home, &Label::new("a"));
    tabs.add_tab("Réglages", StandardIcon::Settings, &Label::new("b"));
    assert_eq!(tabs.current(), Some(0));
    // Créés dans l'ordre : barre du bas, puis colonne.
    let log = b.take_log();
    let named = |name: &str| -> Vec<WidgetId> {
        log.iter()
            .filter_map(|m| match m {
                Mutation::Set {
                    id,
                    prop: Prop::AccessibleName(n),
                } if n == name => Some(*id),
                _ => None,
            })
            .collect()
    };
    let settings = named("Réglages");
    assert_eq!(visibility(&log), [true, false]);
    resize(&b, &window, 700.0);
    assert_eq!(visibility(&b.take_log()), [false, true]);
    resize(&b, &window, 1000.0); // Medium → Expanded : déjà sur le côté.
    assert_eq!(visibility(&b.take_log()), [false, true]);

    let seen = Rc::new(Cell::new(None));
    let s = seen.clone();
    tabs.changed().connect(move |i| s.set(Some(*i)));
    let kept = tabs.widget_id();
    window.set_central_widget(&tabs);
    drop(tabs);
    // La poignée est perdue, le widget vit toujours.
    assert!(nativeui_core::Context::current().exists(kept));
    b.fire(UiEvent::Clicked(settings[1]));
    assert_eq!(seen.get(), Some(1));
}

#[test]
fn back_follows_the_visible_tab() {
    let (_app, b) = android();
    let window = MainWindow::new();
    let info = ScreenInfo::of(&window);
    let (nav, _log) = navigator();
    nav.push("liste").unwrap();
    let tabs = AdaptiveTabs::new(&info);
    tabs.add_navigator("Notes", StandardIcon::Document, &nav);
    tabs.add_tab("Réglages", StandardIcon::Settings, &Label::new("b"));
    tabs.handle_back(&window);
    b.take_log();
    let shown = || {
        b.take_log().iter().rev().find_map(|m| match m {
            Mutation::Set {
                prop: Prop::BackEnabled(on),
                ..
            } => Some(*on),
            _ => None,
        })
    };
    let back = || b.fire(UiEvent::BackRequested(window.widget_id()));

    nav.push("note/7").unwrap();
    assert_eq!(shown(), Some(true));
    // L'autre onglet n'a pas de pile : le retour ne touche pas à celle qu'on
    // ne voit pas.
    tabs.set_current(1);
    assert_eq!(shown(), Some(false));
    back();
    assert_eq!((tabs.current(), nav.depth()), (Some(0), 2));
    assert_eq!(shown(), Some(true));
    back();
    assert_eq!(nav.depth(), 1);
}

#[test]
fn list_and_detail_share_a_wide_screen_only() {
    let (_app, b) = android();
    let window = MainWindow::new();
    let info = ScreenInfo::of(&window);
    resize(&b, &window, 390.0);
    let ld = ListDetail::new(&info, &Label::new("liste"), &Label::new("détail"));
    // Liste, séparateur, détail.
    assert_eq!(visibility(&b.take_log()), [true, false, false]);
    ld.show_detail();
    assert_eq!(visibility(&b.take_log()), [false, false, true]);
    resize(&b, &window, 1000.0);
    assert_eq!(visibility(&b.take_log()), [true, true, true]);
    assert!(!ld.back(), "rien à fermer quand tout est visible");
    ld.show_detail();
    resize(&b, &window, 390.0);
    assert!(ld.back());
    assert!(!ld.back());
}

#[test]
fn keyboard_hint_only_where_there_is_a_soft_keyboard() {
    let hint = |m: &Mutation| {
        matches!(
            m,
            Mutation::Set {
                prop: Prop::Keyboard(KeyboardHint {
                    input: KeyboardInput::Email,
                    return_key: ReturnKey::Next
                }),
                ..
            }
        )
    };
    let (_app, b) = android();
    LineEdit::new().set_keyboard(KeyboardInput::Email, ReturnKey::Next);
    assert!(b.take_log().iter().any(hint));

    let b = RecordingBackend::new(presets::linux_gtk());
    let _app = Application::with_backend("test.bureau", b.clone());
    LineEdit::new().set_keyboard(KeyboardInput::Email, ReturnKey::Next);
    assert!(!b.take_log().iter().any(hint));
}
