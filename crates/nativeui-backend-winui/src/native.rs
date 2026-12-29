//! Extensions natives WinUI (fiche d'évolution, § 10) : accès explicite aux
//! objets WinUI 3 derrière les widgets NativeUI.
//!
//! Les éléments sont rendus en `IInspectable` (objets COM à compte de
//! références) : l'application les convertit (`cast`) vers ses propres
//! liaisons WinUI (`windows-rs`, `Microsoft.UI.Xaml.*`). Ils restent valides
//! en mémoire, mais NativeUI peut les retirer ou les détruire avec le widget ;
//! ils ne se manipulent que sur le thread UI de la fenêtre.

use windows_core::{IInspectable, Interface};

use nativeui_platform::WidgetId;

use crate::backend::WinUiBackend;

impl WinUiBackend {
    /// Élément XAML de `id` (`UIElement`), `None` si `id` n'existe pas ou plus.
    pub fn native_element(&self, id: WidgetId) -> Option<IInspectable> {
        self.entries
            .borrow()
            .get(&id)
            .and_then(|e| e.element.cast::<IInspectable>().ok())
    }

    /// `Microsoft.UI.Xaml.Window` d'un `WidgetKind::Window`.
    pub fn native_window(&self, id: WidgetId) -> Option<IInspectable> {
        self.entries.borrow().get(&id).and_then(|e| {
            e.window
                .as_ref()
                .and_then(|w| w.window.cast::<IInspectable>().ok())
        })
    }

    /// `HWND` Win32 de la fenêtre (interopérabilité Win32, DWM, capture…).
    pub fn native_hwnd(&self, id: WidgetId) -> Option<isize> {
        let w = self
            .entries
            .borrow()
            .get(&id)
            .and_then(|e| e.window.clone())?;
        w.hwnd().ok().map(|h| h as isize)
    }
}
