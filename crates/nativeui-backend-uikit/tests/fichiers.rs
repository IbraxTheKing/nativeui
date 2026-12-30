//! Fichiers glissés et déposés : le test joue le rôle d'iOS et appelle les
//! délégués avec une fausse session, dans le simulateur :
//!
//! ```sh
//! cargo test -p nativeui-backend-uikit --target aarch64-apple-ios-sim --test fichiers
//! ```

#[cfg(target_os = "ios")]
mod essai {
    use std::cell::RefCell;
    use std::rc::Rc;

    use nativeui_backend_uikit::objc2::rc::Retained;
    use nativeui_backend_uikit::objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
    use nativeui_backend_uikit::objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message};
    use nativeui_backend_uikit::objc2_foundation::{NSArray, NSItemProvider, NSPoint, NSString};
    use nativeui_backend_uikit::objc2_ui_kit::{UIDragInteraction, UIDragItem, UIDropInteraction, UIView};
    use nativeui_backend_uikit::UiKitBackend;
    use nativeui_platform::{Backend, ListItem, Mutation, Orientation, Prop, UiEvent, WidgetId, WidgetKind};

    define_class!(
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[name = "EssaiSession"]
        #[ivars = (Retained<NSArray<UIDragItem>>, NSPoint)]
        struct Session;

        unsafe impl NSObjectProtocol for Session {}

        impl Session {
            #[unsafe(method_id(items))]
            fn items(&self) -> Retained<NSArray<UIDragItem>> {
                self.ivars().0.clone()
            }

            #[unsafe(method(locationInView:))]
            fn location(&self, _v: &UIView) -> NSPoint {
                self.ivars().1
            }
        }
    );

    fn session(mtm: MainThreadMarker, items: Retained<NSArray<UIDragItem>>, y: f64) -> Retained<Session> {
        let this = Session::alloc(mtm).set_ivars((items, NSPoint::new(10.0, y)));
        unsafe { msg_send![super(this), init] }
    }

    /// Délégué de l'interaction d'une vue, comme iOS l'appelle.
    fn delegate(view: &UIView, drag: bool) -> Option<(Retained<AnyObject>, Retained<AnyObject>)> {
        view.interactions().iter().find_map(|i| {
            let i: &AnyObject = (*i).as_ref();
            let ours = if drag { i.downcast_ref::<UIDragInteraction>().is_some() } else { i.downcast_ref::<UIDropInteraction>().is_some() };
            let d: Option<Retained<AnyObject>> = if ours { unsafe { msg_send![i, delegate] } } else { None };
            Some((i.retain(), d?))
        })
    }

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("thread principal");
        let backend = UiKitBackend::new().expect("UIKit ne démarre pas");
        let events: Rc<RefCell<Vec<UiEvent>>> = Rc::default();
        let sink = events.clone();
        backend.set_event_sink(Rc::new(move |e| {
            if matches!(e, UiEvent::FilesDropped { .. }) {
                sink.borrow_mut().push(e);
            }
        }));
        let (window, column, canvas, list) = (WidgetId(1), WidgetId(2), WidgetId(3), WidgetId(4));
        let b = backend.clone();
        let set = move |id, prop| b.apply(Mutation::Set { id, prop });
        for (id, kind, parent) in [
            (window, WidgetKind::Window, None),
            (column, WidgetKind::Box(Orientation::Vertical), Some(window)),
            (canvas, WidgetKind::Canvas, Some(column)),
            (list, WidgetKind::ItemList, Some(column)),
        ] {
            backend.apply(Mutation::Create { id, kind });
            if let Some(parent) = parent {
                backend.apply(Mutation::Insert { parent, child: id, index: usize::from(id == list) });
            }
        }
        set(canvas, Prop::MinSize { width: 100, height: 100 });
        set(list, Prop::MinSize { width: 200, height: 200 });
        set(list, Prop::ListItems(["un", "deux"].map(|t| ListItem { title: t.into(), ..Default::default() }).to_vec()));
        backend.apply(Mutation::Present { window });

        // La suite en deux temps, par la boucle du système : la mise en page
        // d'abord, puis la copie des fichiers, qui finit sur un autre thread.
        let b = backend.clone();
        let (mut ticks, mut check): (u32, Option<Box<dyn Fn(&[UiEvent])>>) = (0, None);
        backend.start_timer(50, Box::new(move || {
            ticks += 1;
            assert!(ticks < 400, "aucun fichier reçu");
            match &check {
                None if ticks > 20 => check = Some(drag_and_drop(mtm, &b, canvas, list)),
                Some(check) if !events.borrow().is_empty() => {
                    check(&events.borrow());
                    println!("fichiers UIKit : ok\nNATIVEUI_SORTIE=0");
                    std::process::exit(0)
                }
                _ => {}
            }
            true
        }));
    }

    /// Emporte deux fichiers et les dépose ; rend la vérification à faire
    /// quand ils sont reçus.
    fn drag_and_drop(mtm: MainThreadMarker, backend: &Rc<UiKitBackend>, canvas: WidgetId, list: WidgetId) -> Box<dyn Fn(&[UiEvent])> {
        let b = backend.clone();
        let set = move |id, prop| b.apply(Mutation::Set { id, prop });
        let dir = std::env::temp_dir().join("essai-fichiers");
        std::fs::create_dir_all(&dir).unwrap();
        let files = ["note à lire.txt", "image.png"].map(|n| dir.join(n));
        for f in &files {
            std::fs::write(f, f.file_name().unwrap().as_encoded_bytes()).unwrap();
        }

        // Emporter : un élément par fichier lisible, avec son type.
        let source = backend.view(canvas).expect("vue du canvas");
        assert!(delegate(&source, true).is_none());
        set(canvas, Prop::DragFiles([&files[..], &[dir.join("absent.txt")]].concat()));
        let (i, d) = delegate(&source, true).expect("interaction de glissement");
        let nothing = session(mtm, NSArray::new(), 0.0);
        let items: Retained<NSArray<UIDragItem>> = unsafe { msg_send![&*d, dragInteraction: &*i, itemsForBeginningSession: &*nothing] };
        let types: Vec<String> = items.iter().filter_map(|i| i.itemProvider().registeredTypeIdentifiers().firstObject()).map(|t| t.to_string()).collect();
        println!("éléments emportés : {types:?}");
        assert_eq!(types, ["public.plain-text", "public.png"]);

        // Déposer les mêmes sur la deuxième ligne de la liste.
        set(list, Prop::AcceptDrops(true));
        let target = backend.view(list).expect("vue de la liste");
        let (i, d) = delegate(&target, false).expect("interaction de dépôt");
                let accepts = |s: &Session| -> bool { unsafe { msg_send![&*d, dropInteraction: &*i, canHandleSession: s] } };
        let s = session(mtm, items, 70.0);
        assert!(accepts(&s));
        let _: () = unsafe { msg_send![&*d, dropInteraction: &*i, performDrop: &*s] };

        // Un texte glissé n'est pas un fichier.
        let text = NSItemProvider::initWithObject(NSItemProvider::alloc(), ProtocolObject::from_ref(&*NSString::from_str("bonjour")));
        let item = UIDragItem::initWithItemProvider(UIDragItem::alloc(mtm), &text);
        assert!(!accepts(&session(mtm, NSArray::from_retained_slice(&[item]), 70.0)));
        set(list, Prop::AcceptDrops(false));
        assert!(!accepts(&s));

        Box::new(move |got| {
            let [UiEvent::FilesDropped { id, row, paths }] = got else { panic!("dépôt : {got:?}") };
            assert_eq!((*id, *row), (list, Some(1)), "{got:?}");
            let names: Vec<_> = paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
            assert_eq!(names.len(), 2, "{names:?}");
            for (name, (path, file)) in names.iter().zip(paths.iter().zip(&files)) {
                println!("déposé : {name}");
                // Un système de fichiers d'Apple peut décomposer les accents.
                assert!(name.ends_with(if file.extension().unwrap() == "png" { "image.png" } else { "lire.txt" }), "{names:?}");
                assert_eq!(std::fs::read(path).unwrap(), std::fs::read(file).unwrap());
            }
        })
    }
}

#[cfg(target_os = "ios")]
fn main() {
    // Une panique ne rend pas la main à `simctl` : elle donne le résultat.
    std::panic::set_hook(Box::new(|info| {
        println!("{info}\nNATIVEUI_SORTIE=1");
        std::process::exit(1)
    }));
    nativeui_backend_uikit::launch(essai::run)
}

#[cfg(not(target_os = "ios"))]
fn main() {}
