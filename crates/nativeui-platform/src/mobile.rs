//! Contrat des plateformes mobiles (fiche d'évolution, § 9) : écran, zones
//! sûres, clavier virtuel, toucher, autorisations.
//!
//! Ces types sont neutres ; `nativeui-mobile` construit dessus la navigation
//! et les gestes. Ce que doit faire chaque backend, Android et UIKit :
//! `docs/architecture/mobile.md`. Un backend desktop ne déclare aucune des
//! capacités correspondantes et n'a rien à écrire.

/// Bords d'une fenêtre, en pixels logiques.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[allow(missing_docs)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Insets {
    /// Construit des marges.
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}

/// Orientation physique de l'écran.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum ScreenOrientation {
    /// Debout.
    #[default]
    Portrait,
    /// Debout, tête en bas.
    PortraitUpsideDown,
    /// Haut de l'appareil à gauche.
    LandscapeLeft,
    /// Haut de l'appareil à droite.
    LandscapeRight,
}

impl ScreenOrientation {
    /// L'écran est-il couché ?
    pub fn is_landscape(self) -> bool {
        matches!(self, Self::LandscapeLeft | Self::LandscapeRight)
    }
}

/// Orientations permises par [`Backend::set_orientation_lock`](crate::Backend::set_orientation_lock).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum OrientationLock {
    /// Suivre l'appareil et les réglages de l'utilisateur.
    #[default]
    Free,
    /// Debout seulement.
    Portrait,
    /// Couché seulement, d'un côté ou de l'autre.
    Landscape,
}

/// Tout ce qui décide de la place disponible, **en un seul événement** : une
/// rotation change la taille, les zones sûres et le clavier ensemble, et une
/// mise en page intermédiaire se verrait.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ScreenMetrics {
    /// Place offerte au **contenu** de la fenêtre, en pixels logiques : sans
    /// la barre de titre native, zones sûres comprises.
    pub width: f32,
    /// Hauteur de la fenêtre.
    pub height: f32,
    /// Orientation.
    pub orientation: ScreenOrientation,
    /// Encoche, coins arrondis, barres du système : rien d'important ni
    /// d'interactif ne doit s'y trouver. Seulement ce qui recouvre le contenu :
    /// une barre de titre native absorbe la zone du haut. Sans le clavier.
    pub safe_area: Insets,
    /// Hauteur du contenu couverte par le clavier virtuel, depuis le bas
    /// (0 : caché). Peut recouvrir `safe_area.bottom` : ne pas additionner.
    pub keyboard: f32,
}

impl ScreenMetrics {
    /// Bords à laisser libres, clavier compris.
    pub fn insets(&self) -> Insets {
        Insets {
            bottom: self.safe_area.bottom.max(self.keyboard),
            ..self.safe_area
        }
    }
}

/// Phase d'un contact.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TouchPhase {
    /// Le doigt se pose.
    Began,
    /// Le doigt bouge.
    Moved,
    /// Le doigt se lève.
    Ended,
    /// Repris par le système ou par un défilement natif : le geste en cours
    /// doit être abandonné, pas terminé.
    Cancelled,
}

/// Contact d'un doigt ou d'un stylet sur un widget qui a demandé
/// [`Prop::ReportTouch`](crate::Prop::ReportTouch).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TouchEvent {
    /// Identifie le doigt de `Began` à `Ended` ou `Cancelled`.
    pub finger: u64,
    /// Étape du contact.
    pub phase: TouchPhase,
    /// Position dans le widget, en pixels logiques.
    pub x: f32,
    /// Ordonnée dans le widget.
    pub y: f32,
    /// Horloge monotone du système, en millisecondes. Seuls les écarts ont
    /// un sens.
    pub time_ms: u64,
}

/// Clavier virtuel adapté à ce qu'un champ attend. Une indication : elle ne
/// restreint pas la saisie (coller du texte, clavier physique).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[non_exhaustive]
pub enum KeyboardInput {
    /// Texte ordinaire.
    #[default]
    Text,
    /// Entier positif.
    Number,
    /// Nombre signé à virgule.
    Decimal,
    /// Numéro de téléphone.
    Phone,
    /// Adresse électronique.
    Email,
    /// Adresse web.
    Url,
}

/// Touche d'action du clavier virtuel. Toutes émettent `UiEvent::Activated`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[non_exhaustive]
pub enum ReturnKey {
    /// Touche habituelle du système.
    #[default]
    Default,
    /// « OK » : termine la saisie.
    Done,
    /// Le clavier reste ouvert : l'application donne le focus au champ suivant.
    Next,
    /// « Aller » : ouvre l'adresse.
    Go,
    /// « Rechercher ».
    Search,
    /// « Envoyer ».
    Send,
}

/// Clavier virtuel d'un champ de saisie
/// ([`Prop::Keyboard`](crate::Prop::Keyboard)).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct KeyboardHint {
    /// Type de saisie.
    pub input: KeyboardInput,
    /// Touche de validation.
    pub return_key: ReturnKey,
}

/// Autorisation demandée à l'utilisateur à l'exécution.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Permission {
    /// Appareil photo.
    Camera,
    /// Micro.
    Microphone,
    /// Position.
    Location,
    /// Notifications.
    Notifications,
    /// Photos de l'utilisateur.
    Photos,
}

/// Réponse à une demande d'autorisation.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PermissionStatus {
    /// Accordée.
    Granted,
    /// Accordée en partie (position approximative, quelques photos).
    Limited,
    /// Refusée.
    Denied,
    /// Refusée pour de bon : le système ne posera plus la question, seuls
    /// les réglages peuvent la rétablir.
    Blocked,
}
