//! Outils de test : backend « headless » qui enregistre les mutations, et
//! jeux de capacités représentatifs de chaque OS.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use nativeui_platform::*;

/// Backend sans affichage : enregistre tout ce qu'il reçoit.
pub struct RecordingBackend {
    pub caps: Capabilities,
    pub log: RefCell<Vec<Mutation>>,
    sink: RefCell<Option<EventSink>>,
    next_timer: Cell<u64>,
    /// Presse-papiers simulé.
    pub clipboard: RefCell<Option<String>>,
}

impl RecordingBackend {
    pub fn new(caps: Capabilities) -> Rc<Self> {
        Rc::new(Self { caps, log: RefCell::new(Vec::new()), sink: RefCell::new(None), next_timer: Cell::new(1), clipboard: RefCell::new(None) })
    }

    /// Simule une action utilisateur.
    pub fn fire(&self, event: UiEvent) {
        let sink = self.sink.borrow().clone();
        if let Some(s) = sink {
            s(event);
        }
    }

    pub fn take_log(&self) -> Vec<Mutation> {
        std::mem::take(&mut *self.log.borrow_mut())
    }
}

struct NoopDispatcher;
impl Dispatcher for NoopDispatcher {
    fn invoke(&self, _f: Box<dyn FnOnce() + Send + 'static>) {}
}

impl Backend for RecordingBackend {
    fn capabilities(&self) -> Capabilities {
        self.caps.clone()
    }
    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
    }
    fn apply(&self, mutation: Mutation) {
        self.log.borrow_mut().push(mutation);
    }
    fn set_color_scheme(&self, _: ColorScheme) {}
    fn set_accent_color(&self, _: Option<Color>) {}
    fn run(&self) {}
    fn quit(&self) {}
    fn start_timer(&self, _: u64, _: Box<dyn FnMut() -> bool>) -> TimerToken {
        let id = self.next_timer.get();
        self.next_timer.set(id + 1);
        TimerToken(id)
    }
    fn stop_timer(&self, _: TimerToken) {}
    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        Arc::new(NoopDispatcher)
    }
    fn grab_to_png(&self, _: WidgetId, _: &Path) -> Result<(), String> {
        Err("headless".into())
    }
    fn set_clipboard_text(&self, text: &str) {
        *self.clipboard.borrow_mut() = Some(text.into());
    }
    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) {
        let text = self.clipboard.borrow().clone();
        callback(text)
    }
}

/// Capacités de référence par plateforme (utilisées par les tests de la
/// règle de résolution des matériaux).
pub mod presets {
    use nativeui_platform::{
        Capabilities, GlassStyle, NativeMaterial as N, OsVersion, Platform, SidebarCollapse, VibrancyKind as V,
    };

    pub fn macos26() -> Capabilities {
        let all = vec![
            N::LiquidGlass(GlassStyle::Regular),
            N::LiquidGlass(GlassStyle::Clear),
            N::Vibrancy(V::Sidebar),
            N::Vibrancy(V::WindowBackground),
            N::Vibrancy(V::HudWindow),
            N::Vibrancy(V::Popover),
            N::Vibrancy(V::Menu),
        ];
        Capabilities {
            platform: Platform::MacOS,
            os_version: OsVersion::new(26, 0, 0),
            toolkit: "AppKit".into(),
            window_materials: all.clone(),
            surface_materials: all,
            sidebar_collapse: SidebarCollapse::Hide,
        }
    }

    pub fn macos15() -> Capabilities {
        let all = vec![
            N::Vibrancy(V::Sidebar),
            N::Vibrancy(V::WindowBackground),
            N::Vibrancy(V::HudWindow),
            N::Vibrancy(V::Popover),
            N::Vibrancy(V::Menu),
        ];
        Capabilities {
            platform: Platform::MacOS,
            os_version: OsVersion::new(15, 0, 0),
            toolkit: "AppKit".into(),
            window_materials: all.clone(),
            surface_materials: all,
            sidebar_collapse: SidebarCollapse::Hide,
        }
    }

    pub fn windows11() -> Capabilities {
        Capabilities {
            platform: Platform::Windows,
            os_version: OsVersion::new(10, 0, 22621),
            toolkit: "WinUI 3".into(),
            window_materials: vec![N::Mica, N::MicaAlt, N::Acrylic],
            surface_materials: vec![N::Acrylic, N::MicaAlt],
            sidebar_collapse: SidebarCollapse::Compact,
        }
    }

    pub fn windows10() -> Capabilities {
        Capabilities {
            platform: Platform::Windows,
            os_version: OsVersion::new(10, 0, 19045),
            toolkit: "WinUI 3".into(),
            window_materials: vec![N::Acrylic],
            surface_materials: vec![N::Acrylic],
            sidebar_collapse: SidebarCollapse::Compact,
        }
    }

    pub fn linux_gtk() -> Capabilities {
        Capabilities {
            platform: Platform::Linux,
            os_version: OsVersion::default(),
            toolkit: "GTK 4 / libadwaita".into(),
            window_materials: vec![],
            surface_materials: vec![],
            sidebar_collapse: SidebarCollapse::Hide,
        }
    }
}
