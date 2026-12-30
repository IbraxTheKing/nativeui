//! Le contrat que tout backend natif doit implémenter.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use crate::{
    Appearance, Capabilities, Capability, Color, ColorScheme, Dialog, DialogResponse, FileDialog, Mutation, PlatformError, PlatformResult, Rect, UiEvent,
    Unsupported, WidgetId,
};

/// Callback installé par la couche métier pour recevoir les événements.
pub type EventSink = Rc<dyn Fn(UiEvent)>;

/// Minuteur démarré par [`Backend::start_timer`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TimerToken(pub u64);

/// Poste des closures sur le thread UI depuis n'importe quel thread.
pub trait Dispatcher: Send + Sync {
    /// Exécute `f` sur le thread de l'interface.
    fn invoke(&self, f: Box<dyn FnOnce() + Send + 'static>);
}

/// Backend natif (couche d'accès au système).
///
/// # Contrat
///
/// - **Thread** : toutes les méthodes sont appelées **sur le thread UI**
///   (celui qui a créé le backend), jamais en parallèle. Le seul point
///   d'entrée depuis un autre thread est le [`Dispatcher`].
/// - **Callbacks** : un callback (`done`, `callback`) est appelé sur le
///   thread UI, au plus une fois, et jamais pendant l'appel qui l'a reçu
///   (sauf `request_clipboard_text`, qui peut répondre tout de suite).
///   Quand la méthode renvoie `Err`, le callback n'est **jamais** appelé.
/// - **Aucune dégradation silencieuse** : une fonction que le backend ne
///   fournit pas renvoie [`PlatformError::Unsupported`] et la capacité
///   correspondante n'est pas déclarée dans [`Backend::capabilities`]. Les
///   implémentations par défaut ci-dessous font exactement cela ; une
///   mutation inapplicable est signalée par
///   [`report_unsupported_prop`](crate::report_unsupported_prop).
/// - **Cycle de vie** : voir `docs/architecture/cycle-de-vie-et-threads.md`.
pub trait Backend {
    /// Ce que la plateforme sait faire (matériaux, version de l'OS,
    /// fonctionnalités, niveau de validation). Doit être cohérent avec les
    /// méthodes : une capacité déclarée disponible ne renvoie pas `Unsupported`.
    fn capabilities(&self) -> Capabilities;

    /// Installé une fois par la couche métier, avant toute mutation.
    fn set_event_sink(&self, sink: EventSink);

    /// Applique une mutation de l'arbre natif.
    fn apply(&self, mutation: Mutation);

    /// Impose un thème, ou suit celui du système.
    fn set_color_scheme(&self, scheme: ColorScheme);
    /// Impose une couleur d'accent ; `None` : celle du système.
    fn set_accent_color(&self, color: Option<Color>);

    /// Boucle d'événements bloquante, jusqu'à [`Backend::quit`]. Avec
    /// [`has_external_loop`](Self::has_external_loop), rend la main aussitôt.
    fn run(&self);

    /// Le système tient déjà la boucle d'événements du thread UI (`Looper`
    /// d'Android, `UIApplicationMain`) : l'application est appelée **depuis**
    /// cette boucle et doit lui rendre la main. Le backend émet alors
    /// lui-même `LifecycleEvent::ApplicationClosing`.
    fn has_external_loop(&self) -> bool {
        false
    }
    /// Ferme l'application : la boucle d'événements rend la main.
    fn quit(&self);

    /// `callback` renvoie `false` pour arrêter le minuteur.
    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken;
    /// Arrête un minuteur.
    fn stop_timer(&self, token: TimerToken);

    /// Moyen d'exécuter du code sur le thread de l'interface depuis un autre.
    fn dispatcher(&self) -> Arc<dyn Dispatcher>;

    /// Thème affiché, accent et préférences d'accessibilité du système. Les
    /// changements arrivent par `UiEvent::Appearance` (cible `APP`).
    /// Capacité Core : pas d'implémentation par défaut.
    fn appearance(&self) -> Appearance;

    /// Rend le contenu d'une fenêtre dans un PNG ([`Capability::WindowCapture`]).
    fn grab_to_png(&self, _window: WidgetId, _path: &Path) -> PlatformResult<()> {
        Err(self.unsupported(Capability::WindowCapture, "Backend::grab_to_png"))
    }

    /// Place du texte dans le presse-papiers du système ([`Capability::ClipboardWrite`]).
    fn set_clipboard_text(&self, _text: &str) -> PlatformResult<()> {
        Err(self.unsupported(Capability::ClipboardWrite, "Backend::set_clipboard_text"))
    }

    /// Lit le texte du presse-papiers ([`Capability::ClipboardRead`]) ;
    /// `callback` est appelé sur le thread UI, éventuellement plus tard
    /// (lecture asynchrone sous GNOME et Windows). `Some("")` et `None`
    /// (presse-papiers vide ou sans texte) sont des réponses normales.
    fn request_clipboard_text(&self, _callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        Err(self.unsupported(Capability::ClipboardRead, "Backend::request_clipboard_text"))
    }

    /// Affiche un dialogue modal attaché à `parent` (fenêtre) ; `done` est
    /// appelé sur le thread UI une fois le dialogue fermé, jamais pendant
    /// l'appel (les backends natifs sont asynchrones). [`Capability::MessageDialogs`]
    fn show_dialog(&self, _parent: Option<WidgetId>, _dialog: Dialog, _done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        Err(self.unsupported(Capability::MessageDialogs, "Backend::show_dialog"))
    }

    /// Sélecteur de fichiers ou de dossiers ; `done` reçoit les chemins
    /// choisis (vide si l'utilisateur renonce). [`Capability::FileDialogs`]
    fn show_file_dialog(&self, _parent: Option<WidgetId>, _dialog: FileDialog, _done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        Err(self.unsupported(Capability::FileDialogs, "Backend::show_file_dialog"))
    }

    /// Met un fichier ou un dossier à la corbeille du système (récupérable).
    /// [`Capability::Trash`]
    fn move_to_trash(&self, _path: &Path) -> PlatformResult<()> {
        Err(self.unsupported(Capability::Trash, "Backend::move_to_trash"))
    }

    /// Montre le fichier dans le gestionnaire de fichiers (Explorateur,
    /// Finder, Fichiers). [`Capability::RevealInFileManager`]
    fn reveal_in_file_manager(&self, _path: &Path) -> PlatformResult<()> {
        Err(self.unsupported(Capability::RevealInFileManager, "Backend::reveal_in_file_manager"))
    }

    /// Rectangle d'un widget dans sa fenêtre (pixels logiques) :
    /// `Ok(None)` si le widget n'est pas affiché. [`Capability::WidgetBounds`]
    fn bounds(&self, _id: WidgetId) -> PlatformResult<Option<Rect>> {
        Err(self.unsupported(Capability::WidgetBounds, "Backend::bounds"))
    }

    /// Ouvre une adresse dans l'application par défaut (navigateur…).
    /// [`Capability::OpenUri`]
    fn open_uri(&self, _uri: &str) -> PlatformResult<()> {
        Err(self.unsupported(Capability::OpenUri, "Backend::open_uri"))
    }

    /// Notification du système (centre de notifications).
    /// [`Capability::SystemNotifications`]
    fn notify(&self, _title: &str, _body: &str) -> PlatformResult<()> {
        Err(self.unsupported(Capability::SystemNotifications, "Backend::notify"))
    }

    /// Annonce `text` aux lecteurs d'écran (changement dynamique : « fichier
    /// enregistré », « 3 résultats »). `source` : widget à l'origine de
    /// l'annonce, ou `None` pour la fenêtre active.
    /// [`Capability::AccessibilityAnnouncements`]
    fn announce(&self, _source: Option<WidgetId>, _text: &str, _politeness: crate::Politeness) -> PlatformResult<()> {
        Err(self.unsupported(Capability::AccessibilityAnnouncements, "Backend::announce"))
    }

    /// Ce que le système expose de `id` aux lecteurs d'écran, relu dans son API
    /// d'accessibilité et non dans les propriétés reçues : sert aux tests.
    /// `Ok(None)` : le widget n'existe pas pour elle. [`Capability::AccessibilityInspection`]
    fn accessible_info(&self, _id: WidgetId) -> PlatformResult<Option<crate::AccessibleInfo>> {
        Err(self.unsupported(Capability::AccessibilityInspection, "Backend::accessible_info"))
    }

    /// Demande au système de montrer ou de cacher le clavier virtuel de
    /// `window`. Donner le focus à un champ de texte natif le montre déjà ;
    /// ceci sert aux surfaces dessinées et pour le cacher. Le résultat
    /// arrive par `UiEvent::ScreenChanged`. [`Capability::SoftKeyboard`]
    fn set_soft_keyboard(&self, _window: WidgetId, _visible: bool) -> PlatformResult<()> {
        Err(self.unsupported(Capability::SoftKeyboard, "Backend::set_soft_keyboard"))
    }

    /// Restreint les orientations de `window`. [`Capability::OrientationLock`]
    fn set_orientation_lock(&self, _window: WidgetId, _lock: crate::OrientationLock) -> PlatformResult<()> {
        Err(self.unsupported(Capability::OrientationLock, "Backend::set_orientation_lock"))
    }

    /// Demande une autorisation. Déjà accordée ou refusée pour de bon,
    /// `done` répond sans rien afficher. [`Capability::Permissions`]
    fn request_permission(&self, _permission: crate::Permission, _done: Box<dyn FnOnce(crate::PermissionStatus)>) -> PlatformResult<()> {
        Err(self.unsupported(Capability::Permissions, "Backend::request_permission"))
    }

    /// Imprime le fichier PDF `pdf` avec le dialogue du système. `done` reçoit
    /// `Ok(true)` une fois le document remis au système, `Ok(false)` si
    /// l'utilisateur renonce. Le fichier doit exister jusque-là.
    /// [`Capability::Printing`]
    fn print_pdf(&self, _parent: Option<WidgetId>, _title: &str, _pdf: &Path, _done: Box<dyn FnOnce(PlatformResult<bool>)>) -> PlatformResult<()> {
        Err(self.unsupported(Capability::Printing, "Backend::print_pdf"))
    }

    /// Ouvre la feuille de partage du système. `Ok` : elle est ouverte ; les
    /// systèmes ne disent pas tous ce que l'utilisateur en a fait.
    /// [`Capability::Share`]
    fn share(&self, _parent: Option<WidgetId>, _content: &crate::ShareContent) -> PlatformResult<()> {
        Err(self.unsupported(Capability::Share, "Backend::share"))
    }

    /// Réserve un raccourci actif même en arrière-plan. `pressed` est appelé à
    /// chaque appui. `ready` dit, plus tard, si le système a accepté : un
    /// raccourci déjà pris ou refusé par l'utilisateur donne `Err`.
    /// `description` peut lui être montrée. [`Capability::GlobalShortcuts`]
    fn register_global_shortcut(
        &self,
        _shortcut: &crate::Shortcut,
        _description: &str,
        _pressed: Rc<dyn Fn()>,
        _ready: Box<dyn FnOnce(PlatformResult<()>)>,
    ) -> PlatformResult<crate::GlobalShortcutToken> {
        Err(self.unsupported(Capability::GlobalShortcuts, "Backend::register_global_shortcut"))
    }

    /// Rend un raccourci réservé ; sans effet s'il l'est déjà.
    fn unregister_global_shortcut(&self, _token: crate::GlobalShortcutToken) {}

    /// La machine et le système. Par défaut : ce que la bibliothèque standard
    /// connaît.
    fn system_info(&self) -> crate::SystemInfo {
        crate::SystemInfo::basic(format!("{:?}", self.capabilities().platform))
    }

    /// Langue préférée du système (« fr-FR », « en-US »).
    ///
    /// Implémentation par défaut neutre et documentée : variable `LANG`,
    /// sinon « en ».
    fn locale(&self) -> String {
        std::env::var("LANG").ok().and_then(|l| l.split('.').next().map(|s| s.replace('_', "-"))).filter(|l| !l.is_empty() && l != "C" && l != "POSIX").unwrap_or_else(|| "en".into())
    }

    /// Le backend concret, pour les **extensions natives** propres à une
    /// plateforme (`nativeui::native::gtk`, `…::winui`, `…::appkit`) :
    /// elles le retrouvent par `downcast_ref`. `None` par défaut (backend
    /// sans extension native). [`Capability::NativeHandles`]
    fn native(&self) -> Option<&dyn std::any::Any> {
        None
    }

    /// Erreur « non pris en charge » de ce backend pour `capability`.
    fn unsupported(&self, capability: Capability, what: &'static str) -> PlatformError {
        PlatformError::Unsupported(Unsupported::new(self.capabilities().platform, capability, what))
    }
}
