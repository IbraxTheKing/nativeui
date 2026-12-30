//! Extensions natives GTK (fiche d'évolution, § 10) : accès explicite aux
//! objets GTK derrière les widgets NativeUI.
//!
//! Les objets rendus sont des références comptées GObject : ils restent
//! valides en mémoire, mais NativeUI peut les retirer ou les détruire quand
//! le widget l'est. Ils ne se manipulent que sur le thread UI (les types
//! GTK ne sont pas `Send`).

use super::*;

impl GtkBackend {
    /// Widget GTK de `id` (celui inséré chez le parent), `None` si `id`
    /// n'existe pas ou plus.
    pub fn native_widget(&self, id: WidgetId) -> Option<gtk::Widget> {
        self.entries.borrow().get(&id).map(|e| e.widget.clone())
    }

    /// Widget interne qui reçoit la saisie (la `GtkTextView` d'un
    /// `TextEdit`, la zone de dessin d'un `Canvas`…), sinon le widget.
    pub fn native_focus_widget(&self, id: WidgetId) -> Option<gtk::Widget> {
        self.entries.borrow().get(&id).map(|e| e.inner.clone().unwrap_or_else(|| e.widget.clone()))
    }

    /// Place un widget de l'application dans un `WidgetKind::Native`.
    pub fn embed(&self, id: WidgetId, widget: &gtk::Widget) -> PlatformResult<()> {
        if widget.parent().is_some() {
            return Err("ce widget GTK a déjà un parent".into());
        }
        let bin = self.native_widget(id).and_then(|w| w.downcast::<adw::Bin>().ok()).ok_or("emplacement inexistant")?;
        bin.set_child(Some(widget));
        Ok(())
    }

    /// Fenêtre libadwaita d'un `WidgetKind::Window`.
    pub fn native_window(&self, id: WidgetId) -> Option<adw::Window> {
        self.entries.borrow().get(&id).and_then(|e| e.window.as_ref().map(|w| w.window.clone()))
    }
}
