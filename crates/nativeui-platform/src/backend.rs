//! Le contrat que tout backend natif doit implémenter.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use crate::{Appearance, Capabilities, Color, ColorScheme, Dialog, DialogResponse, FileDialog, Mutation, Rect, UiEvent, WidgetId};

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

    /// Affiche un dialogue modal attaché à `parent` (fenêtre) ; `done` est
    /// appelé sur le thread UI une fois le dialogue fermé, jamais pendant
    /// l'appel (les backends natifs sont asynchrones).
    fn show_dialog(&self, _parent: Option<WidgetId>, _dialog: Dialog, done: Box<dyn FnOnce(DialogResponse)>) {
        done(DialogResponse::default())
    }

    /// Sélecteur de fichiers ou de dossiers ; `done` reçoit les chemins
    /// choisis (vide si l'utilisateur renonce).
    fn show_file_dialog(&self, _parent: Option<WidgetId>, _dialog: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) {
        done(Vec::new())
    }

    /// Met un fichier ou un dossier à la corbeille du système (récupérable).
    fn move_to_trash(&self, _path: &Path) -> Result<(), String> {
        Err("corbeille indisponible sur cette plateforme".into())
    }

    /// Montre le fichier dans le gestionnaire de fichiers (Explorateur,
    /// Finder, Fichiers).
    fn reveal_in_file_manager(&self, _path: &Path) -> Result<(), String> {
        Err("gestionnaire de fichiers indisponible".into())
    }

    // ── Services ajoutés (ThermoBox) ──

    /// Thème affiché, accent et préférences d'accessibilité du système. Les
    /// changements arrivent par `UiEvent::Appearance` (cible `APP`).
    fn appearance(&self) -> Appearance {
        Appearance::default()
    }

    /// Rectangle d'un widget dans sa fenêtre (pixels logiques), s'il est affiché.
    fn bounds(&self, _id: WidgetId) -> Option<Rect> {
        None
    }

    /// Fenêtre affichée à l'écran (ni réduite, ni cachée) : une application
    /// peut suspendre ses mises à jour périodiques sinon.
    fn window_visible(&self, _window: WidgetId) -> bool {
        true
    }

    /// Ouvre une adresse dans l'application par défaut (navigateur…).
    fn open_uri(&self, _uri: &str) -> Result<(), String> {
        Err("non disponible".into())
    }

    /// Notification du système (centre de notifications).
    fn notify(&self, _title: &str, _body: &str) {}

    /// Langue préférée du système (« fr-FR », « en-US »).
    fn locale(&self) -> String {
        std::env::var("LANG").unwrap_or_else(|_| "en".into())
    }
}
