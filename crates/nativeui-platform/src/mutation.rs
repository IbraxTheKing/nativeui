//! Instructions envoyées par la couche métier vers un backend.
//!
//! Le métier possède l'arbre de widgets « logique » ; le backend n'est qu'un
//! miroir natif de cet arbre, piloté exclusivement par des [`Mutation`].

use std::sync::Arc;

use crate::{CanvasFont, ContentButton, CursorShape, DrawOp, Shortcut, StackTransition, SwipePages, TreeItem};

use crate::{
    Menu, TabItem, Align, ButtonStyle, Color, Margins, NativeMaterial, NavItem, Orientation, StandardIcon, TextStyle,
    Tone, ToolbarAction, WidgetId,
};

/// Type de widget natif à créer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(missing_docs)]
pub enum WidgetKind {
    /// Fenêtre de premier niveau (avec barre de titre native).
    Window,
    /// Conteneur linéaire (QHBoxLayout / QVBoxLayout).
    Box(Orientation),
    /// Grille (QGridLayout) : les enfants portent [`Prop::GridCell`].
    Grid,
    /// Surface arrondie pouvant porter un matériau (carte).
    Card,
    /// Zone défilante à enfant unique (QScrollArea).
    ScrollArea,
    /// Pile de pages, une seule visible (QStackedWidget).
    Stack,
    Label,
    /// Petit libellé coloré (état, compteur).
    Badge,
    Button,
    LineEdit,
    /// Champ de mot de passe (texte masqué).
    PasswordField,
    SearchField,
    Switch,
    ProgressBar,
    Icon,
    /// Texte multiligne (QPlainTextEdit).
    TextEdit,
    /// Image bitmap RGBA (QLabel + QPixmap).
    Image,
    /// Liste déroulante (QComboBox).
    ComboBox,
    /// Choix exclusif en segments (NSSegmentedControl, boutons liés GNOME).
    Segmented,
    /// Liste d'éléments sélectionnables (QListWidget).
    ItemList,
    Separator,
    /// Deux volets séparés par une poignée déplaçable (GtkPaned,
    /// NSSplitView, grille WinUI avec poignée) : premier enfant au début,
    /// second à la fin.
    Splitter(Orientation),
    /// Onglets de documents (AdwTabView + AdwTabBar, TabView WinUI, barre
    /// d'onglets AppKit) : un enfant par onglet, décrit par [`Prop::Tabs`].
    TabView,
    /// Surface dessinée par l'application (voir `canvas.rs`), focalisable.
    Canvas,
    /// Espace extensible (QSpacerItem / `addStretch`).
    Spacer,
    // ── Contrôles ajoutés (ThermoBox) ──
    Slider,
    NumberField,
    CheckBox,
    DatePicker,
    /// Section repliable (titre, sous-titre, un enfant).
    Expander,
    /// Arborescence (éléments décrits par [`Prop::TreeItems`]).
    Tree,
    /// Grille fluide : les enfants passent à la ligne selon la largeur.
    Flow,
    /// Superposition : les enfants sont empilés les uns sur les autres.
    Overlay,
    /// Bandeau de message (information, avertissement, erreur).
    InfoBar,
    /// Indicateur d'activité.
    Spinner,
    /// Dialogue modal à contenu libre (un enfant, des boutons).
    Dialog,
    /// Bulle ancrée à un widget (un enfant).
    Popover,
    /// Paragraphe de texte riche en lecture seule ([`Prop::Spans`]) :
    /// gras, italique, code, liens ; retour à la ligne, sélectionnable
    /// (`GtkLabel` à balisage Pango, `TextBlock` à `Inlines` WinUI,
    /// `NSTextField` à texte attribué).
    RichText,
    /// Emplacement d'une vue du toolkit fournie par l'application
    /// (`nativeui::native::…::embed`) : vide à la création, sans enfant
    /// NativeUI ; la vue remplit l'emplacement et lui donne sa taille
    /// naturelle.
    Native,
}

impl WidgetKind {
    /// Peut-il avoir des enfants ?
    pub fn is_container(self) -> bool {
        matches!(
            self,
            WidgetKind::Window
                | WidgetKind::Box(_)
                | WidgetKind::Grid
                | WidgetKind::Card
                | WidgetKind::ScrollArea
                | WidgetKind::Stack
                | WidgetKind::Splitter(_)
                | WidgetKind::TabView
                | WidgetKind::Expander
                | WidgetKind::Flow
                | WidgetKind::Overlay
                | WidgetKind::Dialog
                | WidgetKind::Popover
        )
    }

    /// Conteneurs à un seul enfant : en insérer un remplace le précédent.
    pub fn is_single_child(self) -> bool {
        matches!(
            self,
            WidgetKind::Window | WidgetKind::ScrollArea | WidgetKind::Expander | WidgetKind::Dialog | WidgetKind::Popover
        )
    }

    /// Fenêtres secondaires : affichées par `Present`, masquées par `Close`.
    pub fn is_toplevel(self) -> bool {
        matches!(self, WidgetKind::Window | WidgetKind::Dialog | WidgetKind::Popover)
    }
}

/// Propriété native. Un backend qui ne sait pas appliquer une propriété à un
/// type de widget le signale (`report_unsupported_prop`) au lieu de l'ignorer.
#[derive(Clone, PartialEq, Debug)]
#[allow(missing_docs)]
pub enum Prop {
    // ── Contenu ─────────────────────────────────────────────
    Text(String),
    Title(String),
    Subtitle(String),
    Placeholder(String),
    Tooltip(String),
    Icon(StandardIcon),
    IconSize(i32),
    Value(f64),
    Checked(bool),

    // ── État ────────────────────────────────────────────────
    Visible(bool),
    Enabled(bool),

    // ── Mise en page ────────────────────────────────────────
    Spacing(i32),
    Homogeneous(bool),
    Margins(Margins),
    Padding(Margins),
    HExpand(bool),
    VExpand(bool),
    HAlign(Align),
    VAlign(Align),
    MinSize { width: i32, height: i32 },
    DefaultSize { width: i32, height: i32 },
    /// Position dans un [`WidgetKind::Grid`] parent.
    GridCell { row: i32, column: i32, row_span: i32, column_span: i32 },
    RowSpacing(i32),
    ColumnSpacing(i32),
    /// Ajouts et retraits d'enfants animés selon la convention de l'OS
    /// (listes vivantes) : glissement Fluent sous Windows, fondu sous macOS
    /// et GNOME. Ignoré quand l'utilisateur a réduit les animations.
    AnimatedChildren(bool),

    // ── Structure de fenêtre (voir `navigation.rs`) ──────────
    /// Entrées de la barre latérale (haut) et de pied (bas).
    Navigation { items: Vec<NavItem>, footer: Vec<NavItem> },
    SelectedNavigation(String),
    /// Titre de page affiché selon la convention de la plateforme.
    PageTitle(String),
    SidebarTitle(String),
    SidebarVisible(bool),
    ToolbarActions(Vec<ToolbarAction>),
    /// `Some(placeholder)` active la recherche native de la fenêtre.
    Search(Option<String>),
    /// Page visible d'un [`WidgetKind::Stack`] ou onglet actif d'un
    /// [`WidgetKind::TabView`].
    CurrentPage(usize),
    /// Barre de menus de la fenêtre (menu principal GNOME, `MenuBar` WinUI,
    /// barre de menus macOS). Les entrées remontent en
    /// [`crate::UiEvent::ActionTriggered`].
    MenuBar(Vec<Menu>),

    // ── Volets & onglets ────────────────────────────────────
    /// Taille du volet gardé (voir [`Prop::SplitKeep`]) d'un
    /// [`WidgetKind::Splitter`], en pixels logiques.
    SplitPosition(i32),
    /// Volet qui garde sa taille quand le `Splitter` change de taille
    /// (barre latérale : `Start` ; panneau du bas : `End`). `Start` par défaut.
    SplitKeep(SplitPane),
    /// Onglets d'un [`WidgetKind::TabView`], dans l'ordre des enfants.
    Tabs(Vec<TabItem>),

    // ── Listes & images ─────────────────────────────────────
    /// Entrées d'une `ComboBox` ou d'un `Segmented`.
    Items(Vec<String>),
    /// Lignes d'une `ItemList`.
    ListItems(Vec<ListItem>),
    /// Mise à jour incrémentale d'une `ItemList` : retire `remove` lignes à
    /// partir de `index` puis insère `insert` à cet endroit. Les autres
    /// lignes natives sont gardées telles quelles ; l'index sélectionné est
    /// conservé comme avec `ListItems`. Capacité `IncrementalLists`.
    ListItemsSplice { index: usize, remove: usize, insert: Vec<ListItem> },
    SelectedIndex(Option<usize>),
    ImageData(Option<ImageData>),

    // ── Apparence ───────────────────────────────────────────
    TextStyle(TextStyle),
    Tone(Tone),
    ButtonStyle(ButtonStyle),
    Material(NativeMaterial),
    /// Teinte appliquée au matériau (verre teinté, carte colorée).
    Tint(Option<Color>),
    CornerRadius(i32),
    Wrap(bool),
    /// Cadre autour d'un `TextEdit` (carte) ; `false` pour un éditeur qui
    /// occupe tout son volet.
    Framed(bool),

    // ── Canvas (voir `canvas.rs`) ───────────────────────────
    /// Opérations de dessin : remplacent les précédentes.
    DrawOps(Arc<Vec<DrawOp>>),
    /// Police du texte ; le backend répond par `UiEvent::CanvasMetrics`.
    CanvasFont(CanvasFont),
    /// Forme du pointeur au-dessus du widget.
    Cursor(CursorShape),
    /// Raccourcis avec Ctrl/⌘ ou Alt que le canvas garde pour lui (sinon ils
    /// vont aux menus) ; les touches sans modificateur lui reviennent toujours.
    CapturedShortcuts(Vec<Shortcut>),
    /// Rectangle du curseur de texte, pour placer la fenêtre de la méthode de
    /// saisie (accents, CJK) : `x, y, largeur, hauteur`.
    CaretRect(f32, f32, f32, f32),
    // ── Accessibilité (capacité `Accessibility`, voir `accessibility.rs`) ──
    /// Nom lu par les lecteurs d'écran (remplace le nom déduit du texte).
    AccessibleName(String),
    /// Description complémentaire (aide, info-bulle accessible).
    AccessibleDescription(String),
    AccessibleRole(crate::AccessibleRole),
    /// Widget dont le texte nomme celui-ci (étiquette d'un champ) ; `None`
    /// retire la relation.
    AccessibleLabelledBy(Option<WidgetId>),
    /// Retire le widget et son contenu de l'arbre d'accessibilité.
    AccessibleHidden(bool),
    /// Émettre `UiEvent::Touch` pour ce widget ([`Capability::Touch`](crate::Capability::Touch)).
    ReportTouch(bool),
    /// Clavier virtuel d'un `LineEdit`, `PasswordField` ou `SearchField`
    /// ([`Capability::SoftKeyboard`](crate::Capability::SoftKeyboard)).
    Keyboard(crate::KeyboardHint),
    AccessibleState(crate::AccessibleState),
    /// Donne le focus clavier au widget (action ponctuelle).
    Focus,
    /// Le widget peut recevoir le focus clavier (Tab, clic). `true` pour les
    /// contrôles interactifs par défaut ; `false` retire celui-ci du parcours.
    Focusable(bool),

    // ── Menus contextuels ───────────────────────────────────
    /// Ouvre un menu contextuel natif au point `(x, y)` du widget, en pixels
    /// logiques (action ponctuelle, en général en réponse à
    /// `UiEvent::ContextMenuRequested`). Les entrées remontent en
    /// `UiEvent::ActionTriggered(widget, id)`.
    /// `x < 0` : sous le widget, aligné à gauche (bouton à menu, entrée de navigation).
    PopupMenu { menu: Menu, x: f32, y: f32 },
    /// Lignes d'une `ItemList` serrées (arborescences d'IDE) plutôt qu'aérées.
    Compact(bool),

    // ── Glisser-déposer & défilement ────────────────────────
    /// Accepte les fichiers du système déposés dessus (`MainWindow`,
    /// `Canvas`, `ItemList` → `UiEvent::FilesDropped`) ; sur une `ItemList`,
    /// ses lignes peuvent aussi être glissées sur une autre
    /// (`UiEvent::RowDropped`).
    AcceptDrops(bool),
    /// Fichiers que l'utilisateur emporte en glissant ce widget vers une autre
    /// application (copie) ; vide : rien à glisser. Capacité `FileDrag`.
    DragFiles(Vec<std::path::PathBuf>),
    /// `ScrollArea` qui suit la fin de son contenu quand il grandit (journal,
    /// sortie de programme), tant que l'utilisateur n'est pas remonté.
    FollowEnd(bool),
    /// `ScrollArea` qui signale sa position et sa hauteur visibles par
    /// `UiEvent::ViewportChanged` (listes virtualisées). Capacité
    /// `ViewportEvents`.
    ReportViewport(bool),
    /// Fait défiler une `ScrollArea` verticalement jusqu'à `offset` pixels
    /// logiques depuis le haut du contenu (action ponctuelle).
    ScrollOffset(f64),

    /// Classes de style libres (échappatoire spécifique au backend).
    StyleClass(String),

    // ── Ajouts (ThermoBox) ──
    /// Largeur maximale du contenu (colonne de lecture centrée).
    MaxWidth(i32),
    /// Bouton Retour de la fenêtre (`UiEvent::BackRequested`).
    BackEnabled(bool),
    /// Raccourcis de la fenêtre hors menus : `UiEvent::ActionTriggered(fenêtre, id)`.
    WindowShortcuts(Vec<(String, Shortcut)>),
    /// Transition du prochain changement de page.
    StackTransition(StackTransition),
    /// Pages atteintes par le geste de navigation du pavé tactile sur un
    /// [`WidgetKind::Stack`] (`UiEvent::PageSwiped`,
    /// [`Capability::SwipeNavigation`](crate::Capability::SwipeNavigation)).
    SwipePages(SwipePages),
    /// Message éphémère de la fenêtre (toast, bandeau).
    Toast { text: String, tone: Tone },
    TreeItems(Vec<TreeItem>),
    SelectedItem(Option<u64>),
    /// Bornes et pas d'un curseur ou d'un champ numérique.
    Range { min: f64, max: f64, step: f64 },
    Digits(u32),
    /// Date (année, mois, jour) d'un sélecteur de date.
    Date(Option<(i32, u32, u32)>),
    Expanded(bool),
    Opacity(f64),
    Translation { x: f64, y: f64 },
    Scale { x: f64, y: f64 },
    TransformOrigin { x: f64, y: f64 },
    /// Menu contextuel (clic droit, appui long) : `UiEvent::ActionTriggered(id, entrée)`.
    ContextMenu(Option<Menu>),
    /// Menu déroulant d'un bouton.
    ButtonMenu(Option<Menu>),
    /// Fenêtre propriétaire d'un dialogue ; widget d'ancrage d'un popover.
    Owner(WidgetId),
    ContentButtons(Vec<ContentButton>),
    Closable(bool),
    /// Bouton d'action d'un bandeau : (identifiant, libellé).
    InfoAction(Option<(String, String)>),
    Foreground(Option<Color>),
    /// Bordure (couleur, épaisseur).
    Border(Option<(Color, i32)>),
    /// Rend le widget cliquable (`UiEvent::Clicked`).
    Clickable(bool),
    /// Fond de couleur d'un widget quelconque.
    Background(Option<Color>),
    /// Contenu d'un [`WidgetKind::RichText`] : remplace le précédent.
    Spans(Vec<TextSpan>),
    /// Texte sélectionnable à la souris et au clavier (copier).
    Selectable(bool),
    /// `Label` d'une ligne coupé par « … », qui ne demande aucune largeur : il
    /// prend celle de `MinSize`, ou la place restante avec `HExpand`. Des
    /// colonnes alignées quel que soit leur contenu.
    Elided(bool),
}

/// Morceau de texte d'un [`WidgetKind::RichText`] avec sa mise en forme.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TextSpan {
    /// Texte.
    pub text: String,
    /// Gras.
    pub bold: bool,
    /// Italique.
    pub italic: bool,
    /// Code en ligne : police à chasse fixe sur fond discret.
    pub code: bool,
    /// Barré.
    pub strike: bool,
    /// Lien : ouvert par le navigateur du système.
    pub link: Option<String>,
}

impl TextSpan {
    /// Morceau sans mise en forme.
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Self::default() }
    }

    /// Texte brut de plusieurs morceaux.
    pub fn concat(spans: &[TextSpan]) -> String {
        spans.iter().map(|s| s.text.as_str()).collect()
    }
}

/// Ordre envoyé par la couche métier à un backend.
#[derive(Clone, PartialEq, Debug)]
#[allow(missing_docs)]
pub enum Mutation {
    Create { id: WidgetId, kind: WidgetKind },
    Set { id: WidgetId, prop: Prop },
    /// Insère `child` dans `parent` à la position `index`.
    Insert { parent: WidgetId, child: WidgetId, index: usize },
    Remove { parent: WidgetId, child: WidgetId },
    /// Libère le widget natif (après `Remove`).
    Destroy { id: WidgetId },
    Present { window: WidgetId },
    Close { window: WidgetId },
}

/// Volet d'un [`WidgetKind::Splitter`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SplitPane {
    /// Volet de gauche ou du haut.
    #[default]
    Start,
    /// Volet de droite ou du bas.
    End,
}

/// Ligne d'une [`WidgetKind::ItemList`].
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ListItem {
    /// Texte principal.
    pub title: String,
    /// Texte secondaire.
    pub subtitle: Option<String>,
    /// Icône.
    pub icon: Option<StandardIcon>,
    /// Niveau d'indentation (arborescences).
    pub indent: u32,
    /// Couleur de l'icône (dossiers de sources, de tests… d'un IDE) ;
    /// `None` : couleur du thème.
    pub tint: Option<Color>,
}

/// Image RGBA 8 bits, non prémultipliée, lignes contiguës.
#[derive(Clone, Debug)]
pub struct ImageData {
    /// Largeur en pixels.
    pub width: u32,
    /// Hauteur en pixels.
    pub height: u32,
    /// Pixels, ligne par ligne, quatre octets chacun.
    pub rgba: Arc<Vec<u8>>,
}

impl PartialEq for ImageData {
    fn eq(&self, o: &Self) -> bool {
        self.width == o.width && self.height == o.height && Arc::ptr_eq(&self.rgba, &o.rgba)
    }
}
