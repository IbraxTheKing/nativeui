//! Extensions natives WinUI (fiche d'évolution, § 10) : accès explicite aux
//! objets WinUI 3 derrière les widgets NativeUI.
//!
//! Les éléments sont rendus en `IInspectable` (objets COM à compte de
//! références) : l'application les convertit (`cast`) vers ses propres
//! liaisons WinUI (`windows-rs`, `Microsoft.UI.Xaml.*`). Ils restent valides
//! en mémoire, mais NativeUI peut les retirer ou les détruire avec le widget ;
//! ils ne se manipulent que sur le thread UI de la fenêtre.

use windows_core::{IInspectable, Interface};

use nativeui_platform::{PlatformResult, WidgetId};

use crate::backend::WinUiBackend;
use crate::bindings::{IBorder, UIElement};

impl WinUiBackend {
    /// Élément XAML de `id` (`UIElement`), `None` si `id` n'existe pas ou plus.
    pub fn native_element(&self, id: WidgetId) -> Option<IInspectable> {
        self.entries.borrow().get(&id).and_then(|e| e.element.cast::<IInspectable>().ok())
    }

    /// Place un élément de l'application dans un `WidgetKind::Native`.
    pub fn embed(&self, id: WidgetId, element: &IInspectable) -> PlatformResult<()> {
        let place = || -> windows_core::Result<()> {
            let border = self.native_element(id).ok_or_else(windows_core::Error::empty)?.cast::<IBorder>()?;
            border.SetChild(&element.cast::<UIElement>()?)
        };
        place().map_err(|e| format!("élément XAML refusé (a-t-il déjà un parent ?) : {e}").into())
    }

    /// `Microsoft.UI.Xaml.Window` d'un `WidgetKind::Window`.
    pub fn native_window(&self, id: WidgetId) -> Option<IInspectable> {
        self.entries.borrow().get(&id).and_then(|e| e.window.as_ref().and_then(|w| w.window.cast::<IInspectable>().ok()))
    }

    /// `HWND` Win32 de la fenêtre (interopérabilité Win32, DWM, capture…).
    pub fn native_hwnd(&self, id: WidgetId) -> Option<isize> {
        let w = self.entries.borrow().get(&id).and_then(|e| e.window.clone())?;
        w.hwnd().ok().map(|h| h as isize)
    }
}
