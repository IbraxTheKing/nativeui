//! Une vue détruite quitte la mémoire, même suivie par une notification.
//!
//! Sans le harnais de test (`harness = false`) : AppKit exige le thread
//! principal.

#[cfg(target_os = "macos")]
fn main() {
    use std::rc::Rc;

    use nativeui_backend_appkit::objc2::rc::{autoreleasepool, Weak};
    use nativeui_backend_appkit::objc2_app_kit::NSView;
    use nativeui_backend_appkit::AppKitBackend;
    use nativeui_platform::{Backend, Mutation, Orientation, Prop, WidgetId, WidgetKind};

    let backend = AppKitBackend::new().expect("AppKit ne démarre pas");
    backend.set_event_sink(Rc::new(|_| {}));
    let (scroll, content) = (WidgetId(1), WidgetId(2));
    let view: Weak<NSView> = autoreleasepool(|_| {
        backend.apply(Mutation::Create { id: scroll, kind: WidgetKind::ScrollArea });
        backend.apply(Mutation::Create { id: content, kind: WidgetKind::Box(Orientation::Vertical) });
        backend.apply(Mutation::Insert { parent: scroll, child: content, index: 0 });
        backend.apply(Mutation::Set { id: scroll, prop: Prop::ReportViewport(true) });
        backend.apply(Mutation::Set { id: scroll, prop: Prop::FollowEnd(true) });
        Weak::from_retained(&backend.native_view(scroll).expect("vue"))
    });
    assert!(view.load().is_some());
    autoreleasepool(|_| {
        backend.apply(Mutation::Remove { parent: scroll, child: content });
        backend.apply(Mutation::Destroy { id: content });
        backend.apply(Mutation::Destroy { id: scroll });
    });
    assert!(view.load().is_none(), "la zone défilante est restée en mémoire");
    println!("mémoire AppKit : ok");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
