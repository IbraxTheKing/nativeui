//! Instructions envoyées par la couche métier vers un backend.
//!
//! Le métier possède l'arbre de widgets « logique » ; le backend n'est qu'un
//! miroir natif de cet arbre, piloté exclusivement par des [`Mutation`].

use std::sync::Arc;

use crate::{
    Align, ButtonStyle, Color, Margins, NativeMaterial, NavItem, Orientation, StandardIcon, TextStyle,
    Tone, ToolbarAction, WidgetId,
};

/// Type de widget natif à créer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
    /// Espace extensible (QSpacerItem / `addStretch`).
    Spacer,
}

impl WidgetKind {
    pub fn is_container(self) -> bool {
        matches!(
            self,
            WidgetKind::Window
                | WidgetKind::Box(_)
                | WidgetKind::Grid
                | WidgetKind::Card
                | WidgetKind::ScrollArea
                | WidgetKind::Stack
        )
    }
}

/// Propriété native. Chaque backend ignore silencieusement celles qui n'ont
/// pas de sens pour un type de widget donné.
#[derive(Clone, PartialEq, Debug)]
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
    /// Page visible d'un [`WidgetKind::Stack`].
    CurrentPage(usize),

    // ── Listes & images ─────────────────────────────────────
    /// Entrées d'une `ComboBox` ou d'un `Segmented`.
    Items(Vec<String>),
    /// Lignes d'une `ItemList`.
    ListItems(Vec<ListItem>),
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
    /// Classes de style libres (échappatoire spécifique au backend).
    StyleClass(String),
}

#[derive(Clone, PartialEq, Debug)]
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

/// Ligne d'une [`WidgetKind::ItemList`].
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ListItem {
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<StandardIcon>,
    /// Niveau d'indentation (arborescences).
    pub indent: u32,
}

/// Image RGBA 8 bits, non prémultipliée, lignes contiguës.
#[derive(Clone, Debug)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

impl PartialEq for ImageData {
    fn eq(&self, o: &Self) -> bool {
        self.width == o.width && self.height == o.height && Arc::ptr_eq(&self.rgba, &o.rgba)
    }
}
