//! Extensions natives (fiche d'évolution, § 10).
//!
//! Accès **explicite** aux objets du toolkit derrière les widgets NativeUI,
//! pour ce que l'API commune ne couvre pas. Chaque plateforme a son module,
//! compilé seulement sur son système : un appel à une extension se voit dans
//! le code (`nativeui::native::gtk::…`) et ne pollue pas l'API commune.
//!
//! | Module | Système | Objets rendus |
//! |---|---|---|
//! | `gtk` | Linux | `gtk::Widget`, `adw::Window` (crates `gtk`/`adw` réexportées) |
//! | `winui` | Windows | `IInspectable` de l'élément ou de la fenêtre XAML, `HWND` |
//! | `appkit` | macOS | `Retained<NSView>`, `Retained<NSWindow>` (crates `objc2*` réexportées) |
//! | `android` | Android | `JObject` de l'activité ou de la vue, le temps d'un appel (crate `jni` réexportée) |
//! | `uikit` | iOS | `Retained<UIView>`, `Retained<UIWindow>`, `Retained<UIViewController>` (crates `objc2*` réexportées) |
//!
//! Garanties :
//!
//! - **thread** : uniquement sur le thread UI, comme tout NativeUI (les
//!   objets GTK, AppKit et UIKit ne sont pas `Send`) ;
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

/// Vue du toolkit fournie par l'application, placée comme un widget NativeUI :
/// rendue par les fonctions `embed` de chaque module. Elle prend sa taille
/// naturelle et remplit la place que la disposition lui donne. L'application
/// reste propriétaire de la vue et de ses événements ; détruire le widget la
/// retire de son parent.
#[derive(Clone)]
pub struct NativeView {
    id: nativeui_platform::WidgetId,
}

crate::widget::impl_widget!(NativeView);

/// Crée l'emplacement, puis y place la vue avec `f` ; rien ne reste si `f` échoue.
#[allow(dead_code)]
fn embedded<B: 'static>(what: &'static str, f: impl FnOnce(&B, nativeui_platform::WidgetId) -> PlatformResult<()>) -> PlatformResult<NativeView> {
    // Avant de créer quoi que ce soit : le backend en est-il capable ?
    with_backend::<B, _>(what, |_| Some(()))?;
    let id = ctx().create(nativeui_platform::WidgetKind::Native);
    match with_backend(what, |b: &B| Some(f(b, id))).and_then(|r| r) {
        Ok(()) => Ok(NativeView { id }),
        Err(e) => {
            ctx().destroy(id);
            Err(e)
        }
    }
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

    /// Place un widget GTK créé par l'application (sans parent) dans
    /// l'interface.
    pub fn embed(widget: &impl gtk::glib::object::IsA<gtk::Widget>) -> PlatformResult<super::NativeView> {
        let w = widget.as_ref().clone();
        super::embedded("native::gtk::embed", |b: &GtkBackend, id| b.embed(id, &w))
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

    /// Place un `UIElement` XAML créé par l'application (sans parent) dans
    /// l'interface.
    pub fn embed(element: &IInspectable) -> PlatformResult<super::NativeView> {
        super::embedded("native::winui::embed", |b: &WinUiBackend, id| b.embed(id, element))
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

    /// Place une vue AppKit créée par l'application dans l'interface. Sa
    /// taille vient d'Auto Layout ou de `intrinsicContentSize`.
    pub fn embed(view: &NSView) -> PlatformResult<super::NativeView> {
        super::embedded("native::appkit::embed", |b: &AppKitBackend, id| b.embed(id, view))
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

/// Android : activité et vues, par JNI.
#[cfg(any(target_os = "android", feature = "android-hote"))]
pub mod android {
    pub use nativeui_backend_android::jni;
    use jni::{errors::Result as JniResult, objects::JObject, JNIEnv};
    use nativeui_backend_android::AndroidBackend;
    use nativeui_platform::{PlatformError, PlatformResult};

    use crate::widget::Widget;

    fn flat<R>(r: JniResult<R>) -> PlatformResult<R> {
        r.map_err(|e| PlatformError::Failed(format!("JNI : {e}")))
    }

    /// Appelle `f` avec l'`android.app.Activity` de l'application. Les
    /// références JNI sont locales : en garder une demande un `GlobalRef`.
    pub fn with_activity<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> JniResult<R>) -> PlatformResult<R> {
        super::with_backend("native::android::with_activity", |b: &AndroidBackend| Some(flat(b.with_activity(f))))?
    }

    /// Place dans l'interface la vue que `f` crée ; `f` reçoit l'activité.
    /// La même vue est reprise quand NativeUI recrée les siennes (thème,
    /// taille des polices).
    pub fn embed(f: impl for<'e> FnOnce(&mut JNIEnv<'e>, &JObject) -> JniResult<JObject<'e>>) -> PlatformResult<super::NativeView> {
        super::embedded("native::android::embed", |b: &AndroidBackend, id| flat(b.embed(id, f)))
    }

    /// Appelle `f` avec l'`android.view.View` d'un widget. La vue est
    /// **remplacée** quand le thème ou la taille des polices change.
    pub fn with_view<R>(w: &dyn Widget, f: impl FnOnce(&mut JNIEnv, &JObject) -> JniResult<R>) -> PlatformResult<R> {
        let id = w.widget_id();
        super::with_backend("native::android::with_view", |b: &AndroidBackend| flat(b.with_view(id, f)).transpose())?
    }
}

/// iOS : objets UIKit.
#[cfg(target_os = "ios")]
pub mod uikit {
    pub use nativeui_backend_uikit::{objc2, objc2_foundation, objc2_ui_kit};
    use nativeui_backend_uikit::UiKitBackend;
    use nativeui_platform::PlatformResult;
    use objc2::rc::Retained;
    use objc2_ui_kit::{UIView, UIViewController, UIWindow};

    use crate::widget::Widget;

    /// Vue insérée chez le parent.
    pub fn view(w: &dyn Widget) -> PlatformResult<Retained<UIView>> {
        let id = w.widget_id();
        super::with_backend("native::uikit::view", |b: &UiKitBackend| b.view(id))
    }

    /// Place une vue UIKit créée par l'application dans l'interface ; sa
    /// taille vient de `sizeThatFits:`. Après un changement de contenu,
    /// rappeler `set_minimum_size` ou changer un widget voisin relance la
    /// mise en page.
    pub fn embed(view: &UIView) -> PlatformResult<super::NativeView> {
        super::embedded("native::uikit::embed", |b: &UiKitBackend, id| b.embed(id, view))
    }

    /// `UIWindow` d'une `MainWindow`.
    pub fn window(w: &crate::MainWindow) -> PlatformResult<Retained<UIWindow>> {
        let id = w.widget_id();
        super::with_backend("native::uikit::window", |b: &UiKitBackend| b.window(Some(id)))
    }

    /// Contrôleur au premier plan, d'où présenter un écran du système
    /// (partage, appareil photo…).
    pub fn top_controller() -> PlatformResult<Retained<UIViewController>> {
        super::with_backend("native::uikit::top_controller", |b: &UiKitBackend| b.top_controller())
    }
}

/// Le backend actif offre-t-il des extensions natives ?
pub fn available() -> bool {
    ctx().backend().native().is_some()
}
