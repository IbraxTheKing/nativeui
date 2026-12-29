//! Geste de navigation : de vrais événements de défilement horizontal, envoyés
//! par `SendInput` comme le fait un pavé tactile, au-dessus d'une page qui
//! défile.
//!
//! Comme `conformite.rs`, seulement avec `NATIVEUI_CONFORMANCE=1` (il faut une
//! session Windows et le Windows App Runtime), et sans harnais de test.

#[cfg(windows)]
mod essai {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use nativeui_platform::{Backend, Mutation, Orientation, Prop, StackTransition, SwipeDirection, SwipePages, UiEvent, WidgetId, WidgetKind};

    #[repr(C)]
    struct Input {
        kind: u32,
        _pad: u32,
        dx: i32,
        dy: i32,
        data: i32,
        flags: u32,
        time: u32,
        _pad2: u32,
        extra: usize,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn GetForegroundWindow() -> isize;
        fn GetWindowRect(hwnd: isize, rect: *mut [i32; 4]) -> i32;
        fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
        fn WindowFromPoint(point: i64) -> isize;
        fn GetAncestor(hwnd: isize, flags: u32) -> isize;
        fn GetClassNameW(hwnd: isize, text: *mut u16, max: i32) -> i32;
        fn GetCursorPos(point: *mut [i32; 2]) -> i32;
    }

    const HWHEEL: u32 = 0x1000;
    const XDOWN: u32 = 0x0080;
    const XUP: u32 = 0x0100;

    fn send(flags: u32, data: i32) {
        let i = Input { kind: 0, _pad: 0, dx: 0, dy: 0, data, flags, time: 0, _pad2: 0, extra: 0 };
        // SAFETY : une seule entrée, à la taille d'INPUT sur 64 bits.
        let n = unsafe { SendInput(1, &i, std::mem::size_of::<Input>() as i32) };
        assert_eq!(n, 1, "SendInput refusé");
    }

    const WINDOW: WidgetId = WidgetId(1);
    const STACK: WidgetId = WidgetId(2);

    /// Une étape : attente (en battements de 30 ms), puis action.
    type Step = (u32, Box<dyn Fn(&dyn Backend, &[SwipeDirection])>);

    pub fn run(backend: Rc<dyn Backend>) {
        let swiped: Rc<RefCell<Vec<SwipeDirection>>> = Rc::default();
        let sink = swiped.clone();
        backend.set_event_sink(Rc::new(move |e| {
            if let UiEvent::PageSwiped(_, d) = e {
                sink.borrow_mut().push(d);
            }
        }));
        fn set(b: &dyn Backend, prop: Prop) {
            b.apply(Mutation::Set { id: STACK, prop });
        }
        fn shown(b: &dyn Backend) -> Vec<bool> {
            (0..3).map(|i| matches!(b.bounds(WidgetId(30 + i)), Ok(Some(r)) if r.width > 0.0)).collect()
        }
        fn wheel(delta: i32) {
            send(HWHEEL, delta);
        }
        let mut steps: Vec<Step> = Vec::new();
        steps.push((0, Box::new(|b, _| {
            b.apply(Mutation::Create { id: WINDOW, kind: WidgetKind::Window });
            b.apply(Mutation::Set { id: WINDOW, prop: Prop::Title("NativeUI gestes".into()) });
            b.apply(Mutation::Set { id: WINDOW, prop: Prop::DefaultSize { width: 700, height: 500 } });
            b.apply(Mutation::Create { id: STACK, kind: WidgetKind::Stack });
            for i in 0..3u64 {
                // Une page qui défile en hauteur, comme dans une application.
                let (scroll, column) = (WidgetId(10 + i), WidgetId(20 + i));
                b.apply(Mutation::Create { id: scroll, kind: WidgetKind::ScrollArea });
                b.apply(Mutation::Create { id: column, kind: WidgetKind::Box(Orientation::Vertical) });
                b.apply(Mutation::Insert { parent: scroll, child: column, index: 0 });
                for n in 0..60u64 {
                    let id = if n == 0 { WidgetId(30 + i) } else { WidgetId(1000 + i * 100 + n) };
                    b.apply(Mutation::Create { id, kind: WidgetKind::Label });
                    b.apply(Mutation::Set { id, prop: Prop::Text(format!("page {i}, ligne {n}")) });
                    b.apply(Mutation::Insert { parent: column, child: id, index: n as usize });
                }
                b.apply(Mutation::Insert { parent: STACK, child: scroll, index: i as usize });
            }
            b.apply(Mutation::Insert { parent: WINDOW, child: STACK, index: 0 });
            set(b, Prop::CurrentPage(1));
            set(b, Prop::SwipePages(SwipePages { back: Some(0), forward: Some(2) }));
            b.apply(Mutation::Present { window: WINDOW });
        })));
        steps.push((60, Box::new(|b, _| {
            let title: Vec<u16> = "NativeUI gestes\0".encode_utf16().collect();
            let mut r = [0i32; 4];
            // SAFETY : chaîne terminée par zéro, rectangle à nous.
            unsafe {
                let mut w = FindWindowW(std::ptr::null(), title.as_ptr());
                if w == 0 {
                    w = GetForegroundWindow();
                }
                // Au-dessus de tout (HWND_TOPMOST, sans changer de place).
                SetWindowPos(w, -1, 0, 0, 0, 0, 0x0001 | 0x0002);
                SetForegroundWindow(w);
                assert_ne!(GetWindowRect(w, &mut r), 0, "fenêtre introuvable");
                SetCursorPos((r[0] + r[2]) / 2, (r[1] + r[3]) / 2);
            }
            println!("fenêtre : {r:?}");
            // SAFETY : tampons à nous.
            unsafe {
                let mut at = [0i32; 2];
                GetCursorPos(&mut at);
                let under = WindowFromPoint((at[0] as u32 as i64) | ((at[1] as i64) << 32));
                for h in [under, GetAncestor(under, 2), GetForegroundWindow()] {
                    let mut c = [0u16; 64];
                    let n = GetClassNameW(h, c.as_mut_ptr(), 64);
                    println!("curseur {at:?}, fenêtre {h:#x} {}", String::from_utf16_lossy(&c[..n.max(0) as usize]));
                }
            }
            // Un vrai déplacement, relatif : le pointeur entre dans la page.
            let i = Input { kind: 0, _pad: 0, dx: 7, dy: 7, data: 0, flags: 1, time: 0, _pad2: 0, extra: 0 };
            // SAFETY : voir `send`.
            println!("déplacement : {}", unsafe { SendInput(1, &i, std::mem::size_of::<Input>() as i32) });
            assert_eq!(shown(b), [false, true, false]);
        })));
        for (f, d) in [(0x800u32, -120), (0x800, -45), (HWHEEL, -120), (HWHEEL, 120), (HWHEEL, -45)] {
            steps.push((10, Box::new(move |_, _| {
                println!("diag {f:#x} {d}");
                let i = Input { kind: 0, _pad: 0, dx: 3, dy: 3, data: 0, flags: 1, time: 0, _pad2: 0, extra: 0 };
                // SAFETY : voir `send`.
                unsafe { SendInput(1, &i, std::mem::size_of::<Input>() as i32) };
                send(f, d);
            })));
        }
        steps.push((20, Box::new(|_, _| {})));
        // Trop court : rien.
        steps.push((10, Box::new(|_, _| wheel(-45))));
        steps.push((1, Box::new(|_, _| wheel(-45))));
        steps.push((20, Box::new(|b, s| {
            assert!(s.is_empty(), "un petit geste ne change pas de page");
            assert_eq!(shown(b), [false, true, false]);
        })));
        // La molette inclinée d'une souris : rien.
        for _ in 0..4 {
            steps.push((1, Box::new(|_, _| wheel(-120))));
        }
        steps.push((20, Box::new(|_, s| assert!(s.is_empty(), "la molette n'est pas un geste"))));
        // Aller et retour : l'utilisateur se ravise.
        for d in [-45, -45, -45, -45, 45, 45, 45] {
            steps.push((1, Box::new(move |_, _| wheel(d))));
        }
        steps.push((20, Box::new(|_, s| assert!(s.is_empty(), "geste annulé"))));
        // Mené à son terme, avec l'élan qui suit.
        for d in [-45, -45, -45, -45, -45, -45, -45, -30, -20, -10, -7, -5, -3] {
            steps.push((1, Box::new(move |_, _| wheel(d))));
        }
        steps.push((40, Box::new(|b, s| {
            assert_eq!(s, [SwipeDirection::Back], "un seul retour");
            assert_eq!(shown(b), [true, false, false]);
            // La réponse de l'application.
            set(b, Prop::StackTransition(StackTransition::None));
            set(b, Prop::CurrentPage(0));
            set(b, Prop::SwipePages(SwipePages { back: None, forward: Some(1) }));
        })));
        // Rien avant la première page.
        for _ in 0..7 {
            steps.push((1, Box::new(|_, _| wheel(-45))));
        }
        steps.push((20, Box::new(|_, s| assert_eq!(s.len(), 1))));
        // Suivant.
        for _ in 0..7 {
            steps.push((1, Box::new(|_, _| wheel(45))));
        }
        steps.push((40, Box::new(|b, s| {
            assert_eq!(s, [SwipeDirection::Back, SwipeDirection::Forward]);
            assert_eq!(shown(b), [false, true, false]);
            set(b, Prop::SwipePages(SwipePages { back: Some(0), forward: None }));
            // Bouton « précédent » d'une souris.
            send(XDOWN, 1);
            send(XUP, 1);
        })));
        steps.push((40, Box::new(|b, s| {
            assert_eq!(s.len(), 3);
            assert_eq!(shown(b), [true, false, false]);
        })));

        let (at, wait) = (Cell::new(0usize), Cell::new(0u32));
        let b = backend.clone();
        backend.start_timer(
            30,
            Box::new(move || {
                let Some((delay, step)) = steps.get(at.get()) else {
                    println!("gestes WinUI : ok");
                    b.quit();
                    return false;
                };
                if wait.get() < *delay {
                    wait.set(wait.get() + 1);
                    return true;
                }
                wait.set(0);
                at.set(at.get() + 1);
                let seen = swiped.borrow().clone();
                // Une assertion ne doit pas traverser WinUI.
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| step(&*b, &seen))).is_err() {
                    eprintln!("gestes WinUI : échec à l'étape {}, gestes reçus {seen:?}", at.get() - 1);
                    std::process::exit(1);
                }
                true
            }),
        );
        backend.run();
    }
}

#[cfg(windows)]
fn main() {
    if std::env::var("NATIVEUI_CONFORMANCE").as_deref() != Ok("1") {
        eprintln!("gestes WinUI ignorés (NATIVEUI_CONFORMANCE=1 pour les lancer)");
        return;
    }
    if let (Some(dll), Ok(exe)) = (option_env!("NATIVEUI_WINUI_BOOTSTRAP_DLL"), std::env::current_exe()) {
        if let Some(dir) = exe.parent() {
            let _ = std::fs::copy(dll, dir.join("Microsoft.WindowsAppRuntime.Bootstrap.dll"));
        }
    }
    essai::run(nativeui_backend_winui::WinUiBackend::new().expect("WinUI ne démarre pas"));
}

#[cfg(not(windows))]
fn main() {}
