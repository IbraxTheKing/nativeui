//! Capacités déclarées et résultats « non pris en charge » explicites.
//!
//! Règle de NativeUI : **aucune dégradation silencieuse**. Chaque fonction
//! dont la disponibilité dépend du système est décrite par une
//! [`Capability`], que le backend actif déclare avec un niveau de
//! [`Support`]. Une méthode du trait [`Backend`](crate::Backend) qu'un
//! backend n'implémente pas renvoie [`PlatformError::Unsupported`] : elle ne
//! fait jamais semblant de réussir.
//!
//! ```ignore
//! if app.capabilities().supports(Capability::NativeBlur) {
//!     // flou natif
//! }
//! match nativeui::system::move_to_trash(&path) {
//!     Err(PlatformError::Unsupported(u)) => { /* proposer une suppression définitive */ }
//!     Err(PlatformError::Failed(msg)) => { /* le système a refusé */ }
//!     Ok(()) => {}
//! }
//! ```

use std::borrow::Cow;
use std::fmt;

use crate::Platform;

/// Catégorie d'une fonctionnalité (fiche d'évolution, § 3.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CapabilityTier {
    /// Garantie par l'API commune sur toutes les plateformes officielles :
    /// un backend officiel qui ne la fournit pas est non conforme.
    Core,
    /// Dépend du système, de sa version ou du backend : à interroger avant
    /// usage.
    Platform,
    /// Accessible seulement par une extension propre à une plateforme
    /// (AppWindow, NSWindow, Activity…), hors de l'API commune.
    Native,
}

/// Fonctionnalité interrogeable par [`Capabilities::support`](crate::Capabilities::support).
///
/// La liste grandit avec NativeUI (`#[non_exhaustive]`) : une capacité
/// qu'un backend ne déclare pas vaut [`Support::Unsupported`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[non_exhaustive]
pub enum Capability {
    // ── Core : garanties ───────────────────────────────────────
    /// Widgets de base, conteneurs et layouts fondamentaux.
    Widgets,
    /// Fenêtres de premier niveau (desktop) ou écrans (mobile).
    Windows,
    /// Dialogues modaux du système (alerte, question, saisie).
    MessageDialogs,
    /// Sélecteurs de fichiers et de dossiers du système.
    FileDialogs,
    /// Écriture de texte dans le presse-papiers.
    ClipboardWrite,
    /// Lecture du texte du presse-papiers.
    ClipboardRead,
    /// Ouverture d'une adresse dans l'application par défaut.
    OpenUri,
    /// Thème, accent et préférences d'accessibilité du système.
    SystemAppearance,
    /// Minuteurs sur le thread UI.
    Timers,
    /// Surface de dessin personnalisée (`Canvas`).
    Canvas,

    // ── Platform : dépend du système ───────────────────────────
    /// Flou natif derrière une fenêtre ou une surface (Mica/Acrylic,
    /// vibrancy, Liquid Glass).
    NativeBlur,
    /// Notifications du centre de notifications du système.
    SystemNotifications,
    /// Corbeille récupérable du système.
    Trash,
    /// Afficher un fichier dans le gestionnaire de fichiers.
    RevealInFileManager,
    /// Rectangle d'un widget affiché dans sa fenêtre.
    WidgetBounds,
    /// Capture d'une fenêtre en PNG.
    WindowCapture,
    /// Composition d'une méthode de saisie (IME) dans un `Canvas`.
    CanvasIme,
    /// Transitions et animations natives entre pages et éléments.
    NativeAnimations,
    /// Barre latérale qui se replie d'elle-même selon la largeur.
    AdaptiveSidebar,
    /// Menus contextuels natifs.
    ContextMenus,
    /// Glisser-déposer de fichiers depuis le système.
    FileDrop,
    /// Texte riche natif (`RichText`).
    RichText,
    /// `LifecycleEvent::WindowActivated` émis par le backend.
    WindowFocusEvents,
    /// `UiEvent::ViewportChanged` et `Prop::ScrollOffset` sur une
    /// `ScrollArea` (listes virtualisées).
    ViewportEvents,
    /// `Prop::ListItemsSplice` (listes natives mises à jour ligne par ligne)
    /// et arborescences natives qui ne reconstruisent que les lignes
    /// changées.
    IncrementalLists,
    /// Propriétés `Accessible*` traduites vers la technologie d'assistance
    /// du système (AT-SPI, UI Automation, NSAccessibility).
    Accessibility,
    /// `Backend::announce` : annonces aux lecteurs d'écran.
    AccessibilityAnnouncements,
    /// `LifecycleEvent::ApplicationSuspended` / `ApplicationResumed`.
    AppSuspendResume,
    /// `UiEvent::ScreenChanged` : zones sûres, orientation, clavier virtuel.
    ScreenMetrics,
    /// `Prop::ReportTouch` et `UiEvent::Touch`.
    Touch,
    /// `Backend::set_soft_keyboard`.
    SoftKeyboard,
    /// `Backend::set_orientation_lock`.
    OrientationLock,
    /// `Backend::request_permission`.
    Permissions,

    // ── Native : extensions propres à une plateforme ───────────
    /// Accès aux objets natifs (AppWindow, NSWindow, GtkWindow…) par une
    /// extension de plateforme.
    NativeHandles,

    // ── Platform, ajoutées depuis (l'ordre des précédentes est figé) ──
    /// `Prop::SwipePages` : balayage à deux doigts sur le pavé tactile pour
    /// revenir ou avancer d'une page. Sur mobile, le geste Retour est celui
    /// du système (`UiEvent::BackRequested`).
    SwipeNavigation,
    /// `UiEvent::KeyboardFocus` : quel widget a le focus clavier.
    FocusEvents,
    /// Impression d'un document PDF (`Backend::print_pdf`).
    Printing,
    /// Feuille de partage du système (`Backend::share`).
    Share,
    /// Raccourcis clavier actifs en arrière-plan.
    GlobalShortcuts,
    /// Fichiers glissés vers une autre application (`Prop::DragFiles`).
    FileDrag,
    /// Relecture de ce que le système expose aux lecteurs d'écran
    /// (`Backend::accessible_info`) : pour les tests.
    AccessibilityInspection,
}

impl Capability {
    /// Toutes les capacités connues, dans l'ordre de déclaration.
    pub const ALL: &'static [Capability] = &[
        Capability::Widgets,
        Capability::Windows,
        Capability::MessageDialogs,
        Capability::FileDialogs,
        Capability::ClipboardWrite,
        Capability::ClipboardRead,
        Capability::OpenUri,
        Capability::SystemAppearance,
        Capability::Timers,
        Capability::Canvas,
        Capability::NativeBlur,
        Capability::SystemNotifications,
        Capability::Trash,
        Capability::RevealInFileManager,
        Capability::WidgetBounds,
        Capability::WindowCapture,
        Capability::CanvasIme,
        Capability::NativeAnimations,
        Capability::AdaptiveSidebar,
        Capability::ContextMenus,
        Capability::FileDrop,
        Capability::RichText,
        Capability::WindowFocusEvents,
        Capability::ViewportEvents,
        Capability::IncrementalLists,
        Capability::Accessibility,
        Capability::AccessibilityAnnouncements,
        Capability::AppSuspendResume,
        Capability::ScreenMetrics,
        Capability::Touch,
        Capability::SoftKeyboard,
        Capability::OrientationLock,
        Capability::Permissions,
        Capability::NativeHandles,
        Capability::SwipeNavigation,
        Capability::FocusEvents,
        Capability::Printing,
        Capability::Share,
        Capability::GlobalShortcuts,
        Capability::FileDrag,
        Capability::AccessibilityInspection,
    ];

    /// Catégorie de la capacité.
    pub const fn tier(self) -> CapabilityTier {
        use Capability::*;
        match self {
            Widgets | Windows | MessageDialogs | FileDialogs | ClipboardWrite | ClipboardRead | OpenUri | SystemAppearance | Timers | Canvas => CapabilityTier::Core,
            NativeHandles => CapabilityTier::Native,
            _ => CapabilityTier::Platform,
        }
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// Niveau de prise en charge d'une [`Capability`] par le backend actif.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Support {
    /// Disponible, comportement natif complet.
    Supported,
    /// Disponible avec des limites décrites (`note`).
    /// Fourni avec une limite, décrite par `note`.
    #[allow(missing_docs)]
    Partial { note: Cow<'static, str> },
    /// Indisponible sur ce système ou ce backend.
    /// Pas fourni, pour la raison donnée.
    #[allow(missing_docs)]
    Unsupported { reason: Cow<'static, str> },
    /// Possible seulement par une extension native ou un code propre à la
    /// plateforme, pas par l'API commune.
    /// Accessible seulement par les extensions natives.
    #[allow(missing_docs)]
    NativeOnly { note: Cow<'static, str> },
}

impl Support {
    /// Construit [`Support::Partial`].
    pub fn partial(note: impl Into<Cow<'static, str>>) -> Self {
        Support::Partial { note: note.into() }
    }
    /// Construit [`Support::Unsupported`].
    pub fn unsupported(reason: impl Into<Cow<'static, str>>) -> Self {
        Support::Unsupported { reason: reason.into() }
    }
    /// Construit [`Support::NativeOnly`].
    pub fn native_only(note: impl Into<Cow<'static, str>>) -> Self {
        Support::NativeOnly { note: note.into() }
    }
    /// Utilisable par l'API commune (complètement ou en partie).
    pub fn is_available(&self) -> bool {
        matches!(self, Support::Supported | Support::Partial { .. })
    }
}

/// Une fonctionnalité demandée n'existe pas sur le backend actif.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Unsupported {
    /// Capacité concernée, quand elle est répertoriée.
    pub capability: Option<Capability>,
    /// Ce qui a été demandé (« Backend::move_to_trash », « Prop::Badge sur Label »…).
    pub what: Cow<'static, str>,
    /// Système.
    pub platform: Platform,
    /// Raison, à montrer au développeur.
    pub reason: Cow<'static, str>,
}

impl Unsupported {
    /// Demande `what`, qui dépend de la capacité `capability`.
    pub fn new(platform: Platform, capability: Capability, what: impl Into<Cow<'static, str>>) -> Self {
        Self { capability: Some(capability), what: what.into(), platform, reason: Cow::Borrowed("non implémenté par ce backend") }
    }
    /// Précise la raison.
    pub fn with_reason(mut self, reason: impl Into<Cow<'static, str>>) -> Self {
        self.reason = reason.into();
        self
    }
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} non pris en charge ({:?}", self.what, self.platform)?;
        if let Some(c) = self.capability {
            write!(f, ", capacité {c}")?;
        }
        write!(f, ") : {}", self.reason)
    }
}

impl std::error::Error for Unsupported {}

/// Erreur d'un service du système.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum PlatformError {
    /// La fonctionnalité n'existe pas sur ce backend : rien n'a été fait.
    Unsupported(Unsupported),
    /// La fonctionnalité existe mais le système a échoué ou refusé.
    Failed(String),
}

impl PlatformError {
    /// La demande est-elle impossible sur ce système (plutôt qu'échouée) ?
    pub fn is_unsupported(&self) -> bool {
        matches!(self, PlatformError::Unsupported(_))
    }
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformError::Unsupported(u) => u.fmt(f),
            PlatformError::Failed(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for PlatformError {}

impl From<Unsupported> for PlatformError {
    fn from(u: Unsupported) -> Self {
        PlatformError::Unsupported(u)
    }
}

impl From<String> for PlatformError {
    fn from(m: String) -> Self {
        PlatformError::Failed(m)
    }
}

impl From<&str> for PlatformError {
    fn from(m: &str) -> Self {
        PlatformError::Failed(m.into())
    }
}

impl From<std::io::Error> for PlatformError {
    fn from(e: std::io::Error) -> Self {
        PlatformError::Failed(e.to_string())
    }
}

/// Résultat d'un service du système.
pub type PlatformResult<T> = Result<T, PlatformError>;

/// Niveau de validation d'un backend (fiche d'évolution, § 12.1). Un
/// backend n'est annoncé stable qu'à [`Validation::RealHardware`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Validation {
    /// Compile pour sa cible (vérifié en CI ou par compilation croisée).
    #[default]
    Compiles,
    /// Une application démarre et affiche sa fenêtre.
    Starts,
    /// Les fonctionnalités principales ont été vérifiées à la main.
    CoreFeatures,
    /// La suite de conformité commune passe.
    Conformance,
    /// Validé sur du matériel réel, sur les versions du système annoncées.
    RealHardware,
}
