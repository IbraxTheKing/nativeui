//! Pile de pages : transitions et geste de navigation, dans une vraie fenêtre.
//!
//! Sans le harnais de test (`harness = false`) : AppKit exige le thread
//! principal.

#[cfg(target_os = "macos")]
fn main() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use nativeui_backend_appkit::objc2::msg_send;
    use nativeui_backend_appkit::objc2::rc::Retained;
    use nativeui_backend_appkit::objc2_app_kit::NSView;
    use nativeui_backend_appkit::AppKitBackend;
    use nativeui_platform::{Backend, Mutation, Orientation, Prop, StackTransition, SwipeDirection, SwipePages, UiEvent, WidgetId, WidgetKind};

    let backend = AppKitBackend::new().expect("AppKit ne démarre pas");
    let swiped: Rc<RefCell<Vec<SwipeDirection>>> = Rc::default();
    let sink = swiped.clone();
    backend.set_event_sink(Rc::new(move |e| {
        if let UiEvent::PageSwiped(_, d) = e {
            sink.borrow_mut().push(d);
        }
    }));
    let (window, stack) = (WidgetId(1), WidgetId(2));
    backend.apply(Mutation::Create { id: window, kind: WidgetKind::Window });
    backend.apply(Mutation::Set { id: window, prop: Prop::DefaultSize { width: 500, height: 300 } });
    backend.apply(Mutation::Create { id: stack, kind: WidgetKind::Stack });
    for i in 0..3 {
        let id = WidgetId(10 + i);
        backend.apply(Mutation::Create { id, kind: WidgetKind::Box(Orientation::Vertical) });
        backend.apply(Mutation::Insert { parent: stack, child: id, index: i as usize });
    }
    backend.apply(Mutation::Insert { parent: window, child: stack, index: 0 });
    backend.apply(Mutation::Present { window });

    // Comme une application : la boucle d'AppKit tourne, et un minuteur mène
    // l'essai (attente en millisecondes, puis étape).
    let pages: Vec<Retained<NSView>> = (0..3).map(|i| backend.native_focus_view(WidgetId(10 + i)).expect("vue")).collect();
    let host = unsafe { pages[0].superview() }.expect("pile");
    let b = backend.clone();
    let set = move |prop: Prop| b.apply(Mutation::Set { id: stack, prop });
    let (p, h) = (pages.clone(), host.clone());
    // Pages visibles, et abscisse de chacune.
    let state = move || (p.iter().map(|p| !p.isHidden()).collect::<Vec<_>>(), p.iter().map(|p| p.frame().origin.x).collect::<Vec<_>>());
    let swipe = move |forward: bool| {
        let _: () = unsafe { msg_send![&h, nuiSwipeForward: forward] };
    };
    let shown = {
        let state = state.clone();
        move || state().0
    };
    let still = move |visible: [bool; 3]| {
        let (v, x) = state();
        assert_eq!(v, visible);
        for (v, x) in v.iter().zip(x) {
            assert!(!v || x == 0.0, "page visible décalée de {x}");
        }
    };
    let b = backend.clone();
    let steps: Vec<(u64, Box<dyn Fn()>)> = vec![
        (400, {
            let (still, host) = (still.clone(), host.clone());
            Box::new(move || {
                // Une machine de CI n'affiche pas la fenêtre : personne n'y
                // demande la mise en page (comme `platform.rs` avant de mesurer).
                println!("avant la mise en page : {:.0} de large", host.bounds().size.width);
                if let Some(w) = host.window() {
                    let _: () = unsafe { msg_send![&w, layoutIfNeeded] };
                }
                let mut v = Some(host.clone());
                let mut chain = String::new();
                while let Some(x) = v {
                    let f = x.frame();
                    chain += &format!(" {:.0}×{:.0}", f.size.width, f.size.height);
                    v = unsafe { x.superview() };
                }
                println!("tailles, de la pile à la fenêtre :{chain}");
                assert!(host.bounds().size.width > 100.0, "la pile n'a pas de taille");
                still([true, false, false]);
            })
        }),
        // Une section s'affiche aussitôt ; une page de détail glisse.
        (0, {
            let (still, set, shown) = (still.clone(), set.clone(), shown.clone());
            Box::new(move || {
                set(Prop::CurrentPage(1));
                still([false, true, false]);
                set(Prop::StackTransition(StackTransition::SlideForward));
                set(Prop::CurrentPage(2));
                assert_eq!(shown(), [false, true, true], "la page quittée reste dessous");
            })
        }),
        // Deux changements d'affilée : le premier est abandonné proprement.
        (800, {
            let (still, set) = (still.clone(), set.clone());
            Box::new(move || {
                still([false, false, true]);
                set(Prop::StackTransition(StackTransition::SlideBack));
                set(Prop::CurrentPage(1));
            })
        }),
        (90, {
            let set = set.clone();
            Box::new(move || set(Prop::CurrentPage(0)))
        }),
        // Le geste : rien de ce côté.
        (800, {
            let (still, set, swipe) = (still.clone(), set.clone(), swipe.clone());
            Box::new(move || {
                still([true, false, false]);
                set(Prop::SwipePages(SwipePages { back: Some(1), forward: None }));
                swipe(true);
            })
        }),
        // Puis mené à son terme, annoncé une fois la page en place.
        (90, {
            let (still, shown, swipe, swiped) = (still.clone(), shown.clone(), swipe.clone(), swiped.clone());
            Box::new(move || {
                still([true, false, false]);
                swipe(false);
                assert_eq!(shown(), [true, true, false]);
                assert!(swiped.borrow().is_empty());
            })
        }),
        // Une page de détail qui en remplace une autre : même vue.
        (800, {
            let (still, set, swipe, swiped) = (still.clone(), set.clone(), swipe.clone(), swiped.clone());
            Box::new(move || {
                still([false, true, false]);
                assert_eq!(*swiped.borrow(), [SwipeDirection::Back]);
                set(Prop::SwipePages(SwipePages { back: Some(1), forward: None }));
                swipe(false);
            })
        }),
        (800, {
            let (still, swiped) = (still.clone(), swiped.clone());
            Box::new(move || {
                still([false, true, false]);
                assert_eq!(swiped.borrow().len(), 2);
                println!("pages AppKit : ok");
                b.quit();
            })
        }),
    ];
    let mut steps = steps.into_iter().enumerate().peekable();
    let mut since = Instant::now();
    backend.start_timer(
        20,
        Box::new(move || {
            let Some((_, (wait, _))) = steps.peek() else { return false };
            if since.elapsed() < Duration::from_millis(*wait) {
                return true;
            }
            let (n, (_, step)) = steps.next().unwrap();
            // Une assertion ne doit pas traverser AppKit.
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(step)).is_err() {
                eprintln!("pages AppKit : échec à l'étape {n}");
                std::process::exit(1);
            }
            since = Instant::now();
            true
        }),
    );
    backend.run();
}

#[cfg(not(target_os = "macos"))]
fn main() {}
