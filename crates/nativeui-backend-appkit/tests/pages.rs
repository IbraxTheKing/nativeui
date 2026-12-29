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
    use nativeui_backend_appkit::objc2_foundation::{NSDate, NSRunLoop};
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

    let spin = |ms: u64| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            // Sans `NSApplication::run`, la mise en page se demande.
            if let Some(w) = backend.native_window(window) {
                w.layoutIfNeeded();
            }
            NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
        }
    };
    let set = |prop: Prop| backend.apply(Mutation::Set { id: stack, prop });
    let pages: Vec<Retained<NSView>> = (0..3).map(|i| backend.native_focus_view(WidgetId(10 + i)).expect("vue")).collect();
    let host = unsafe { pages[0].superview() }.expect("pile");
    let shown = || pages.iter().map(|p| !p.isHidden()).collect::<Vec<_>>();
    let x = |i: usize| pages[i].frame().origin.x;
    spin(300);
    assert!(host.bounds().size.width > 100.0, "taille de la pile : {:?}, fenêtre {:?}", host.frame(), backend.native_window(window).map(|w| w.frame()));
    assert_eq!(shown(), [true, false, false]);

    // Une section s'affiche aussitôt ; une page de détail glisse.
    set(Prop::CurrentPage(1));
    assert_eq!(shown(), [false, true, false]);
    set(Prop::StackTransition(StackTransition::SlideForward));
    set(Prop::CurrentPage(2));
    assert_eq!(shown(), [false, true, true], "la page quittée reste dessous");
    spin(800);
    assert_eq!((shown(), x(2)), (vec![false, false, true], 0.0));

    // Deux changements d'affilée : le premier est abandonné proprement.
    set(Prop::StackTransition(StackTransition::SlideBack));
    set(Prop::CurrentPage(1));
    spin(60);
    set(Prop::CurrentPage(0));
    spin(800);
    assert_eq!((shown(), x(0), x(1)), (vec![true, false, false], 0.0, 0.0));

    // Le geste, annoncé une fois la page en place.
    set(Prop::SwipePages(SwipePages { back: Some(1), forward: None }));
    let swipe = |forward: bool| {
        let _: () = unsafe { msg_send![&host, nuiSwipeForward: forward] };
    };
    swipe(true);
    spin(50);
    assert_eq!(shown(), [true, false, false], "rien de ce côté");
    swipe(false);
    assert_eq!(shown(), [true, true, false]);
    assert!(swiped.borrow().is_empty());
    spin(800);
    assert_eq!((shown(), x(1)), (vec![false, true, false], 0.0));
    assert_eq!(*swiped.borrow(), [SwipeDirection::Back]);

    // Une page de détail qui en remplace une autre : même vue.
    set(Prop::SwipePages(SwipePages { back: Some(1), forward: None }));
    swipe(false);
    spin(800);
    assert_eq!((shown(), x(1)), (vec![false, true, false], 0.0));
    assert_eq!(swiped.borrow().len(), 2);
    println!("pages AppKit : ok");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
