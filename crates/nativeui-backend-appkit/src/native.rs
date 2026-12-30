//! Extensions natives AppKit (fiche d'évolution, § 10) : accès explicite aux
//! objets Cocoa derrière les widgets NativeUI.
//!
//! Les objets rendus sont des `Retained` (références comptées Objective-C) :
//! ils restent valides en mémoire, mais NativeUI peut les retirer ou les
//! détruire avec le widget. Ils ne se manipulent que sur le thread principal
//! (`Retained<NSView>` n'est pas `Send`).

use super::*;

impl AppKitBackend {
    /// Vue AppKit de `id` (celle insérée chez le parent), `None` si `id`
    /// n'existe pas ou plus.
    pub fn native_view(&self, id: WidgetId) -> Option<Retained<NSView>> {
        self.entries.borrow().get(&id).map(|e| e.view.clone())
    }

    /// Vue interne qui reçoit la saisie (`NSTextView` d'un `TextEdit`,
    /// `NSTableView` d'une liste, surface d'un `Canvas`), sinon la vue.
    pub fn native_focus_view(&self, id: WidgetId) -> Option<Retained<NSView>> {
        let entries = self.entries.borrow();
        let e = entries.get(&id)?;
        Some(match (&e.canvas, &e.inner) {
            (Some(c), _) => Retained::into_super(c.clone()),
            (None, Some(i)) => i.clone(),
            _ => e.view.clone(),
        })
    }

    /// Place une vue de l'application dans un `WidgetKind::Native`.
    pub fn embed(&self, id: WidgetId, view: &NSView) -> PlatformResult<()> {
        let host = self.native_view(id).ok_or("emplacement inexistant")?;
        // SAFETY : simple lecture du parent.
        if unsafe { view.superview() }.is_some() {
            return Err("cette vue AppKit a déjà un parent".into());
        }
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        host.addSubview(view);
        pin_edges(view, &host);
        Ok(())
    }

    /// `NSWindow` d'un `WidgetKind::Window`.
    pub fn native_window(&self, id: WidgetId) -> Option<Retained<NSWindow>> {
        self.entries.borrow().get(&id).and_then(|e| e.window.as_ref().map(|w| w.window.clone()))
    }
}
