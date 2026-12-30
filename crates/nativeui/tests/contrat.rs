//! Contrat Core ↔ Platform (fiche d'évolution, phase 1) : capacités
//! explicites, méthodes non implémentées qui renvoient `Unsupported`, cycle
//! de vie émis par le Core.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Backend, Dispatcher, EventSink, Mutation, OsVersion, TimerToken, UiEvent};

/// Backend minimal : uniquement les méthodes obligatoires du trait.
struct Minimal;

struct NoDispatch;
impl Dispatcher for NoDispatch {
    fn invoke(&self, _f: Box<dyn FnOnce() + Send + 'static>) {}
}

impl Backend for Minimal {
    fn capabilities(&self) -> Capabilities {
        Capabilities::new(Platform::Headless, OsVersion::default(), "minimal").with_supported(&[Capability::Widgets, Capability::Timers])
    }
    fn set_event_sink(&self, _: EventSink) {}
    fn apply(&self, _: Mutation) {}
    fn set_color_scheme(&self, _: ColorScheme) {}
    fn set_accent_color(&self, _: Option<Color>) {}
    fn run(&self) {}
    fn quit(&self) {}
    fn start_timer(&self, _: u64, _: Box<dyn FnMut() -> bool>) -> TimerToken {
        TimerToken(1)
    }
    fn stop_timer(&self, _: TimerToken) {}
    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        Arc::new(NoDispatch)
    }
    fn appearance(&self) -> Appearance {
        Appearance::default()
    }
}

fn unsupported_capability<T: std::fmt::Debug>(r: PlatformResult<T>) -> Capability {
    match r {
        Err(PlatformError::Unsupported(u)) => u.capability.expect("capacité nommée"),
        other => panic!("Unsupported attendu, reçu {other:?}"),
    }
}

#[test]
fn default_methods_report_unsupported_instead_of_succeeding() {
    let b = Minimal;
    let p = Path::new("/tmp/x");
    assert_eq!(unsupported_capability(b.set_clipboard_text("x")), Capability::ClipboardWrite);
    assert_eq!(unsupported_capability(b.request_clipboard_text(Box::new(|_| panic!("jamais appelé")))), Capability::ClipboardRead);
    assert_eq!(unsupported_capability(b.show_dialog(None, Default::default(), Box::new(|_| panic!("jamais appelé")))), Capability::MessageDialogs);
    assert_eq!(unsupported_capability(b.show_file_dialog(None, Default::default(), Box::new(|_| panic!("jamais appelé")))), Capability::FileDialogs);
    assert_eq!(unsupported_capability(b.move_to_trash(p)), Capability::Trash);
    assert_eq!(unsupported_capability(b.reveal_in_file_manager(p)), Capability::RevealInFileManager);
    assert_eq!(unsupported_capability(b.bounds(WidgetId(1))), Capability::WidgetBounds);
    assert_eq!(unsupported_capability(b.open_uri("https://example.org")), Capability::OpenUri);
    assert_eq!(unsupported_capability(b.notify("t", "b")), Capability::SystemNotifications);
    assert_eq!(unsupported_capability(b.grab_to_png(WidgetId(1), p)), Capability::WindowCapture);
}

#[test]
fn undeclared_capabilities_are_explicitly_unsupported() {
    let caps = Minimal.capabilities();
    assert!(caps.supports(Capability::Widgets));
    assert!(!caps.supports(Capability::NativeBlur));
    assert!(matches!(caps.support(Capability::Trash), Support::Unsupported { .. }));
    let err = caps.require(Capability::Trash, "test").unwrap_err();
    assert_eq!(err.capability, Some(Capability::Trash));
    assert!(caps.missing_core().contains(&Capability::MessageDialogs));
    assert!(!caps.missing_core().contains(&Capability::Widgets));
}

#[test]
fn capability_tiers() {
    assert_eq!(Capability::Widgets.tier(), CapabilityTier::Core);
    assert_eq!(Capability::NativeBlur.tier(), CapabilityTier::Platform);
    assert_eq!(Capability::NativeHandles.tier(), CapabilityTier::Native);
    // Chaque capacité est listée une seule fois.
    let mut all = Capability::ALL.to_vec();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), Capability::ALL.len());
}

#[test]
fn native_blur_follows_materials_when_not_declared() {
    assert!(presets::windows11().supports(Capability::NativeBlur));
    assert!(presets::macos15().supports(Capability::NativeBlur));
    assert!(!presets::linux_gtk().supports(Capability::NativeBlur));
}

#[test]
fn public_api_propagates_unsupported() {
    let _app = Application::with_backend("test.contrat", Rc::new(Minimal));
    assert!(nativeui::system::move_to_trash(Path::new("/nonexistent")).unwrap_err().is_unsupported());
    assert!(nativeui::clipboard::set_text("x").unwrap_err().is_unsupported());
    let label = Label::new("x");
    assert!(label.bounds().unwrap_err().is_unsupported());
}

#[test]
fn lifecycle_closing_follows_run() {
    let b = RecordingBackend::new(presets::linux_gtk());
    let app = Application::with_backend("test.cycle", b.clone());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    app.lifecycle().connect(move |e| s.borrow_mut().push(*e));
    app.exec();
    assert_eq!(*seen.borrow(), vec![LifecycleEvent::ApplicationClosing]);
    // `ApplicationStarted` passe par un minuteur du backend (premier tour de boucle).
    b.fire(UiEvent::Lifecycle(LifecycleEvent::ApplicationStarted));
    assert_eq!(seen.borrow().last(), Some(&LifecycleEvent::ApplicationStarted));
}

#[test]
fn backend_validation_levels_are_ordered() {
    assert!(Validation::Compiles < Validation::Starts);
    assert!(Validation::Conformance < Validation::RealHardware);
}

/// Ce que `docs/architecture/cycle-de-vie-et-threads.md` promet de pouvoir
/// préparer dans un thread de travail.
#[test]
fn data_and_senders_cross_threads() {
    fn send<T: Send>() {}
    send::<nativeui::Sender<u32>>();
    send::<Arc<dyn Dispatcher>>();
    send::<(Color, nativeui::Rect, nativeui::ListItem, nativeui::ImageData, nativeui::DrawOp, nativeui::Drawing)>();
}

#[test]
fn instance_is_the_running_application() {
    let app = nativeui::Application::with_backend("org.exemple.app", nativeui_core::testing::RecordingBackend::new(nativeui_core::testing::presets::linux_gtk()));
    let window = nativeui::MainWindow::new();
    let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
    let s = seen.clone();
    window.active_changed().connect(move |on| s.borrow_mut().push(*on));
    let same = nativeui::Application::instance().expect("application en service");
    assert_eq!(same.app_id(), "org.exemple.app");
    let hits = Rc::new(std::cell::Cell::new(0));
    let h = hits.clone();
    same.lifecycle().connect(move |_| h.set(h.get() + 1));
    let ctx = nativeui_core::Context::current();
    ctx.dispatch(UiEvent::Lifecycle(LifecycleEvent::ApplicationSuspended));
    ctx.dispatch(UiEvent::Lifecycle(LifecycleEvent::WindowActivated(nativeui::Widget::widget_id(&window), true)));
    assert_eq!((hits.get(), seen.borrow().clone()), (1, vec![true]));
    drop(app);
}
