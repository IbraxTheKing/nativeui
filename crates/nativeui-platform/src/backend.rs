//! Le contrat que tout backend natif doit implémenter.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use crate::{Capabilities, Color, ColorScheme, Mutation, UiEvent, WidgetId};

/// Callback installé par la couche métier pour recevoir les événements.
pub type EventSink = Rc<dyn Fn(UiEvent)>;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TimerToken(pub u64);

/// Poste des closures sur le thread UI depuis n'importe quel thread.
pub trait Dispatcher: Send + Sync {
    fn invoke(&self, f: Box<dyn FnOnce() + Send + 'static>);
}

/// Backend natif (couche d'accès au système).
///
/// Toutes les méthodes sont appelées **sur le thread UI**.
pub trait Backend {
    /// Ce que la plateforme sait faire (matériaux, version de l'OS…).
    fn capabilities(&self) -> Capabilities;

    /// Installé une fois par la couche métier, avant toute mutation.
    fn set_event_sink(&self, sink: EventSink);

    /// Applique une mutation de l'arbre natif.
    fn apply(&self, mutation: Mutation);

    fn set_color_scheme(&self, scheme: ColorScheme);
    fn set_accent_color(&self, color: Option<Color>);

    /// Boucle d'événements bloquante, jusqu'à [`Backend::quit`].
    fn run(&self);
    fn quit(&self);

    /// `callback` renvoie `false` pour arrêter le minuteur.
    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken;
    fn stop_timer(&self, token: TimerToken);

    fn dispatcher(&self) -> Arc<dyn Dispatcher>;

    /// Rend le contenu d'une fenêtre dans un PNG (QWidget::grab).
    fn grab_to_png(&self, window: WidgetId, path: &Path) -> Result<(), String>;

    /// Place du texte dans le presse-papiers du système.
    fn set_clipboard_text(&self, _text: &str) {}

    /// Lit le texte du presse-papiers ; `callback` est appelé sur le thread UI,
    /// éventuellement plus tard (lecture asynchrone sous GNOME et Windows).
    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) {
        callback(None)
    }
}
