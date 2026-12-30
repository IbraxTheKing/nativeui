//! Événements remontés par un backend vers la couche métier.

use crate::{Appearance, CanvasAppearance, CanvasMetrics, KeyEvent, PointerEvent, SwipeDirection, WidgetId};

/// Événement remonté par un backend.
#[derive(Clone, PartialEq, Debug)]
#[allow(missing_docs)]
pub enum UiEvent {
    Clicked(WidgetId),
    TextChanged(WidgetId, String),
    /// Touche Entrée dans un champ de saisie.
    Activated(WidgetId),
    Toggled(WidgetId, bool),
    /// L'utilisateur demande la fermeture d'une fenêtre.
    CloseRequested(WidgetId),
    Resized { window: WidgetId, width: i32, height: i32 },
    /// Sélection d'une entrée de la barre latérale (id de l'entrée).
    NavigationSelected(WidgetId, String),
    /// Barre latérale affichée (`true`) ou repliée (`false`) par l'utilisateur.
    SidebarToggled(WidgetId, bool),
    /// Action de barre d'outils déclenchée (id de l'action).
    ActionTriggered(WidgetId, String),
    /// Texte du champ de recherche de la fenêtre.
    SearchChanged(WidgetId, String),
    /// Sélection d'une liste, d'une liste déroulante ou de segments.
    SelectionChanged(WidgetId, Option<usize>),
    /// L'utilisateur a déplacé la poignée d'un `Splitter` (nouvelle taille
    /// du volet gardé, comme `Prop::SplitPosition`).
    SplitMoved(WidgetId, i32),
    /// Bouton de fermeture d'un onglet : la couche métier décide (document
    /// modifié…) et retire l'onglet elle-même.
    TabCloseRequested(WidgetId, usize),
    /// Clic droit (ou touche Menu, Maj+F10) sur une `ItemList` ou un
    /// `Canvas` : ligne visée (listes) et point en pixels logiques du widget.
    /// La couche métier répond par `Prop::PopupMenu`.
    ContextMenuRequested { id: WidgetId, row: Option<usize>, x: f32, y: f32 },
    /// Fichiers ou dossiers du système déposés (glisser-déposer depuis
    /// l'Explorateur, le Finder, Fichiers) sur un widget qui accepte les
    /// dépôts (`Prop::AcceptDrops`) : ligne visée pour une `ItemList`.
    FilesDropped { id: WidgetId, row: Option<usize>, paths: Vec<std::path::PathBuf> },
    /// Ligne `from` d'une `ItemList` glissée sur la ligne `to` (`None` : le
    /// vide sous les lignes). La couche métier décide (déplacer un fichier…).
    RowDropped { id: WidgetId, from: usize, to: Option<usize> },

    // ── Canvas ──────────────────────────────────────────────
    /// Nouvelle taille du canvas, en pixels logiques.
    CanvasResized(WidgetId, f32, f32),
    /// Dimensions de la police (après `Prop::CanvasFont` ou changement d'échelle).
    CanvasMetrics(WidgetId, CanvasMetrics),
    /// Thème et accent du système (à la création, puis à chaque changement).
    CanvasAppearance(WidgetId, CanvasAppearance),
    Pointer(WidgetId, PointerEvent),
    /// Défilement en pixels logiques (`dx`, `dy` positifs : droite, bas).
    Scroll(WidgetId, f32, f32),
    KeyPressed(WidgetId, KeyEvent),
    /// Texte saisi (clavier ou méthode de saisie), déjà composé.
    TextInput(WidgetId, String),
    /// Composition IME en cours (vide : terminée). Voir [`crate::Preedit`].
    TextPreedit(WidgetId, crate::Preedit),
    /// Un `Canvas` gagne ou perd le focus.
    FocusChanged(WidgetId, bool),
    /// Le focus clavier d'une fenêtre passe à `widget` : le widget le plus
    /// précis qui contient la vue native focalisée, `None` si aucun. Émis aux
    /// changements seulement ; l'activation de la fenêtre n'y change rien
    /// ([`Capability::FocusEvents`](crate::Capability::FocusEvents)).
    KeyboardFocus { window: WidgetId, widget: Option<WidgetId> },

    // ── Ajouts (ThermoBox) ──
    /// Valeur d'un curseur ou d'un champ numérique.
    ValueChanged(WidgetId, f64),
    DateChanged(WidgetId, Option<(i32, u32, u32)>),
    /// Taille d'un widget quelconque (fenêtre : `Resized`).
    SizeChanged { id: WidgetId, width: f64, height: f64 },
    BackRequested(WidgetId),
    /// Geste de navigation mené à son terme sur une pile (`Prop::SwipePages`) :
    /// la page visée est déjà affichée, transition comprise. La couche métier
    /// met sa navigation à jour.
    PageSwiped(WidgetId, SwipeDirection),
    /// Bouton d'un dialogue à contenu (`ContentButton::id`).
    DialogResponse(WidgetId, String),
    TreeSelected(WidgetId, Option<u64>),
    TreeActivated(WidgetId, u64),
    /// Élément glissé sous un autre (`None` : au premier niveau).
    TreeMoved { id: WidgetId, item: u64, parent: Option<u64> },
    TreeExpanded { id: WidgetId, item: u64, expanded: bool },
    /// Apparence du système (cible : [`crate::APP`]).
    Appearance(Appearance),
    /// Partie visible d'une `ScrollArea` (`Prop::ReportViewport`) : décalage
    /// depuis le haut du contenu et hauteur visible, en pixels logiques.
    /// Émis au défilement et au redimensionnement, seulement si l'une des
    /// deux valeurs change.
    ViewportChanged { id: WidgetId, offset: f64, height: f64 },
    /// Étape du cycle de vie de l'application ou d'une fenêtre (voir
    /// [`LifecycleEvent`] pour la cible et les garanties).
    Lifecycle(LifecycleEvent),

    // ── Mobile ──
    /// Taille, orientation, zones sûres ou clavier virtuel d'une fenêtre :
    /// à la première présentation, puis à chaque changement
    /// ([`Capability::ScreenMetrics`](crate::Capability::ScreenMetrics)).
    ScreenChanged { window: WidgetId, metrics: crate::ScreenMetrics },
    /// Contact sur un widget qui a demandé `Prop::ReportTouch`.
    Touch(WidgetId, crate::TouchEvent),
}

/// Cycle de vie (fiche d'évolution, § 11). La sémantique est commune ; qui
/// l'émet et quand est décrit dans `docs/architecture/cycle-de-vie-et-threads.md`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum LifecycleEvent {
    /// La boucle d'événements tourne : premier événement reçu par
    /// l'application, une seule fois (émis par `nativeui-core`).
    ApplicationStarted,
    /// L'application passe en arrière-plan et peut être tuée sans autre
    /// préavis (mobile ; [`Capability::AppSuspendResume`](crate::Capability::AppSuspendResume)).
    ApplicationSuspended,
    /// Retour au premier plan après `ApplicationSuspended`.
    ApplicationResumed,
    /// La boucle d'événements s'est arrêtée ; les widgets existent encore
    /// pour la dernière fois (enregistrer l'état, libérer les ressources).
    ApplicationClosing,
    /// Une fenêtre devient (`true`) ou cesse d'être (`false`) la fenêtre
    /// active ([`Capability::WindowFocusEvents`](crate::Capability::WindowFocusEvents)).
    WindowActivated(WidgetId, bool),
    /// Une vue (page, écran) devient visible (`true`) ou est masquée.
    ViewVisible(WidgetId, bool),
}

impl LifecycleEvent {
    /// Fenêtre concernée, ou l'application entière ([`APP`](crate::APP)).
    pub fn target(&self) -> WidgetId {
        match self {
            LifecycleEvent::WindowActivated(id, _) | LifecycleEvent::ViewVisible(id, _) => *id,
            _ => APP,
        }
    }
}

/// Cible des événements de l'application (apparence du système).
pub const APP: WidgetId = WidgetId(0);

impl UiEvent {
    /// Widget concerné, ou [`APP`](crate::APP).
    pub fn target(&self) -> WidgetId {
        match self {
            UiEvent::Clicked(id)
            | UiEvent::TextChanged(id, _)
            | UiEvent::Activated(id)
            | UiEvent::Toggled(id, _)
            | UiEvent::CloseRequested(id)
            | UiEvent::NavigationSelected(id, _)
            | UiEvent::SidebarToggled(id, _)
            | UiEvent::ActionTriggered(id, _)
            | UiEvent::SearchChanged(id, _)
            | UiEvent::SelectionChanged(id, _)
            | UiEvent::SplitMoved(id, _)
            | UiEvent::TabCloseRequested(id, _)
            | UiEvent::CanvasResized(id, _, _)
            | UiEvent::CanvasMetrics(id, _)
            | UiEvent::CanvasAppearance(id, _)
            | UiEvent::Pointer(id, _)
            | UiEvent::Scroll(id, _, _)
            | UiEvent::KeyPressed(id, _)
            | UiEvent::TextInput(id, _)
            | UiEvent::TextPreedit(id, _)
            | UiEvent::FocusChanged(id, _)
            | UiEvent::Touch(id, _)
            | UiEvent::ValueChanged(id, _)
            | UiEvent::DateChanged(id, _)
            | UiEvent::BackRequested(id)
            | UiEvent::PageSwiped(id, _)
            | UiEvent::DialogResponse(id, _)
            | UiEvent::TreeSelected(id, _)
            | UiEvent::TreeActivated(id, _) => *id,
            UiEvent::SizeChanged { id, .. } | UiEvent::ViewportChanged { id, .. } | UiEvent::TreeMoved { id, .. } | UiEvent::TreeExpanded { id, .. } => *id,
            UiEvent::Appearance(_) => APP,
            UiEvent::Lifecycle(l) => l.target(),
            UiEvent::Resized { window, .. } | UiEvent::ScreenChanged { window, .. } | UiEvent::KeyboardFocus { window, .. } => *window,
            UiEvent::ContextMenuRequested { id, .. } | UiEvent::FilesDropped { id, .. } | UiEvent::RowDropped { id, .. } => *id,
        }
    }
}
