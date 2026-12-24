//! Extensions natives (fiche d'évolution, § 10).
//!
//! Accès **explicite** aux objets du toolkit derrière les widgets NativeUI,
//! pour ce que l'API commune ne couvre pas. Chaque plateforme a son module,
//! compilé seulement sur son système : un appel à une extension se voit dans
//! le code (`nativeui::native::gtk::…`) et ne pollue pas l'API commune.
//!
//! | Module | Système | Objets rendus |
//! |---|---|---|
//! | [`gtk`] | Linux | `gtk::Widget`, `adw::Window` (crates `gtk`/`adw` réexportées) |
//! | [`winui`] | Windows | `IInspectable` de l'élément ou de la fenêtre XAML, `HWND` |
//! | [`appkit`] | macOS | `Retained<NSView>`, `Retained<NSWindow>` (crates `objc2*` réexportées) |
//!
//! Garanties :
//!
//! - **thread** : uniquement sur le thread UI, comme tout NativeUI (les
//!   objets GTK et AppKit ne sont pas `Send`) ;
//! - **durée de vie** : les objets rendus sont des références comptées
//!   (GObject, COM, Objective-C), jamais des pointeurs nus ; ils restent
//!   valides en mémoire, mais NativeUI peut les retirer ou les détruire avec
//!   le widget. Les redemander plutôt que les garder longtemps ;
//! - **erreurs** : backend sans extension native (tests, autre système) →
//!   `PlatformError::Unsupported` (capacité `NativeHandles`) ; widget détruit
//!   → `PlatformError::Failed`.
//!
//! ```ignore
//! #[cfg(target_os = "linux")]
//! {
//!     use nativeui::native::gtk::{self, gtk::prelude::*};
//!     gtk::widget(&label)?.add_css_class("monospace");
//! }
//! ```

#[allow(unused_imports)]
use nativeui_platform::{Capability, PlatformError, PlatformResult, Unsupported};

#[allow(unused_imports)]
use crate::widget::{ctx, Widget};

/// Backend concret `B` du contexte, ou `Unsupported` ; `None` rendu par
/// `f` (widget inconnu) devient `Failed`.
#[allow(dead_code)]
fn with_backend<B: 'static, R>(what: &'static str, f: impl FnOnce(&B) -> Option<R>) -> PlatformResult<R> {
    let c = ctx();
    let backend = c.backend().clone();
    let Some(b) = backend.native().and_then(|a| a.downcast_ref::<B>()) else {
        return Err(PlatformError::Unsupported(Unsupported::new(c.capabilities().platform, Capability::NativeHandles, what)));
    };
    f(b).ok_or_else(|| PlatformError::Failed(format!("{what} : widget inexistant ou détruit")))
}

/// Linux : objets GTK 4 / libadwaita.
#[cfg(target_os = "linux")]
pub mod gtk {
    pub use nativeui_backend_gtk::{adw, gtk};
    use nativeui_backend_gtk::GtkBackend;
    use nativeui_platform::PlatformResult;

    use crate::widget::Widget;

    /// Widget GTK inséré chez le parent.
    pub fn widget(w: &dyn Widget) -> PlatformResult<gtk::Widget> {
        let id = w.widget_id();
        super::with_backend("native::gtk::widget", |b: &GtkBackend| b.native_widget(id))
    }

    /// Widget qui reçoit la saisie (`GtkTextView` d'un `TextEdit`, zone de
    /// dessin d'un `Canvas`…).
    pub fn focus_widget(w: &dyn Widget) -> PlatformResult<gtk::Widget> {
        let id = w.widget_id();
        super::with_backend("native::gtk::focus_widget", |b: &GtkBackend| b.native_focus_widget(id))
    }

    /// Fenêtre libadwaita d'une `MainWindow`.
    pub fn window(w: &crate::MainWindow) -> PlatformResult<adw::Window> {
        let id = w.widget_id();
        super::with_backend("native::gtk::window", |b: &GtkBackend| b.native_window(id))
    }
}

/// Windows : objets WinUI 3 et Win32.
#[cfg(windows)]
pub mod winui {
    pub use nativeui_backend_winui::windows_core::{IInspectable, Interface};
    use nativeui_backend_winui::WinUiBackend;
    use nativeui_platform::PlatformResult;

    use crate::widget::Widget;

    /// Élément XAML (`Microsoft.UI.Xaml.UIElement`) : à convertir avec
    /// `cast` vers les liaisons WinUI de l'application.
    pub fn element(w: &dyn Widget) -> PlatformResult<IInspectable> {
        let id = w.widget_id();
        super::with_backend("native::winui::element", |b: &WinUiBackend| b.native_element(id))
    }

    /// `Microsoft.UI.Xaml.Window` d'une `MainWindow`.
    pub fn window(w: &crate::MainWindow) -> PlatformResult<IInspectable> {
        let id = w.widget_id();
        super::with_backend("native::winui::window", |b: &WinUiBackend| b.native_window(id))
    }

    /// `HWND` Win32 d'une `MainWindow`.
    pub fn hwnd(w: &crate::MainWindow) -> PlatformResult<isize> {
        let id = w.widget_id();
        super::with_backend("native::winui::hwnd", |b: &WinUiBackend| b.native_hwnd(id))
    }
}

/// macOS : objets AppKit.
#[cfg(target_os = "macos")]
pub mod appkit {
    pub use nativeui_backend_appkit::{objc2, objc2_app_kit, objc2_foundation};
    use nativeui_backend_appkit::AppKitBackend;
    use nativeui_platform::PlatformResult;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSView, NSWindow};

    use crate::widget::Widget;

    /// Vue AppKit insérée chez le parent.
    pub fn view(w: &dyn Widget) -> PlatformResult<Retained<NSView>> {
        let id = w.widget_id();
        super::with_backend("native::appkit::view", |b: &AppKitBackend| b.native_view(id))
    }

    /// Vue qui reçoit la saisie (`NSTextView`, `NSTableView`, surface d'un
    /// `Canvas`).
    pub fn focus_view(w: &dyn Widget) -> PlatformResult<Retained<NSView>> {
        let id = w.widget_id();
        super::with_backend("native::appkit::focus_view", |b: &AppKitBackend| b.native_focus_view(id))
    }

    /// `NSWindow` d'une `MainWindow`.
    pub fn window(w: &crate::MainWindow) -> PlatformResult<Retained<NSWindow>> {
        let id = w.widget_id();
        super::with_backend("native::appkit::window", |b: &AppKitBackend| b.native_window(id))
    }
}

/// Le backend actif offre-t-il des extensions natives ?
pub fn available() -> bool {
    ctx().backend().native().is_some()
}
