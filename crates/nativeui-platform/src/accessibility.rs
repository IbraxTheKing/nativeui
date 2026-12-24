//! Contrat d'accessibilité (fiche d'évolution, § 6).
//!
//! Les widgets natifs gardent les informations que leur toolkit expose
//! déjà (un bouton GTK, WinUI ou AppKit a son rôle, son nom et son état).
//! Ces propriétés **complètent** ou **remplacent** ces informations, et
//! donnent une interface sémantique aux composants dessinés (`Canvas`) ou
//! composés (une carte cliquable, une ligne de liste personnalisée) :
//!
//! | Propriété                     | GTK 4 (AT-SPI)                   | WinUI 3 (UI Automation)                   | AppKit (NSAccessibility)            |
//! |-------------------------------|----------------------------------|-------------------------------------------|-------------------------------------|
//! | `AccessibleName`              | `GTK_ACCESSIBLE_PROPERTY_LABEL`   | `AutomationProperties.Name`               | `accessibilityLabel`                |
//! | `AccessibleDescription`       | `…_PROPERTY_DESCRIPTION`          | `AutomationProperties.HelpText`           | `accessibilityHelp`                 |
//! | `AccessibleRole`              | `accessible-role` (avant affichage) | `LocalizedControlType`, `HeadingLevel` | `accessibilityRole`                 |
//! | `AccessibleLabelledBy`        | relation `LABELLED_BY`           | `AutomationProperties.LabeledBy`          | `accessibilityTitleUIElement`       |
//! | `AccessibleHidden`            | état `HIDDEN`                    | `AccessibilityView = Raw`                 | `accessibilityElement = NO`         |
//! | `AccessibleState`             | états `CHECKED`, `EXPANDED`…     | (états des contrôles natifs)              | `accessibilityValue`, `Expanded`…   |
//! | annonce (`Backend::announce`) | `gtk_accessible_announce`        | `RaiseNotificationEvent`                  | `AnnouncementRequested`             |
//!
//! Ce qu'un backend ne sait pas exprimer est signalé
//! (`report_unsupported_prop`), jamais ignoré en silence ; le niveau de
//! prise en charge est déclaré par les capacités `Accessibility` et
//! `AccessibilityAnnouncements`.

/// Rôle sémantique d'un widget pour les technologies d'assistance.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[allow(missing_docs)]
#[non_exhaustive]
pub enum AccessibleRole {
    /// Conteneur sans sémantique propre.
    Generic,
    /// Purement décoratif : ignoré par les lecteurs d'écran.
    Presentation,
    Group,
    Button,
    Link,
    CheckBox,
    Switch,
    RadioButton,
    /// Titre de section, niveau 1 à 6.
    Heading(u8),
    Label,
    Image,
    List,
    ListItem,
    Tree,
    TreeItem,
    TabList,
    Tab,
    TabPanel,
    TextInput,
    SearchInput,
    Slider,
    ProgressBar,
    Dialog,
    Alert,
    /// Zone d'état (barre d'état, message discret).
    Status,
    Toolbar,
    Menu,
    MenuItem,
    /// Document ou zone d'édition riche (éditeur de code dessiné…).
    Document,
}

/// États dynamiques d'un widget. `None` : laisser l'état du widget natif.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct AccessibleState {
    /// Coché ou non ; `None` : sans objet.
    pub checked: Option<bool>,
    /// Déplié ou non ; `None` : sans objet.
    pub expanded: Option<bool>,
    /// Sélectionné ou non ; `None` : sans objet.
    pub selected: Option<bool>,
    /// Contenu en cours de chargement.
    pub busy: bool,
    /// Valeur saisie invalide.
    pub invalid: bool,
    /// Champ obligatoire.
    pub required: bool,
}

/// Urgence d'une annonce aux lecteurs d'écran.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Politeness {
    /// Lue quand le lecteur d'écran a fini (« aria-live=polite »).
    #[default]
    Polite,
    /// Interrompt la lecture en cours (« aria-live=assertive »).
    Assertive,
}

impl AccessibleRole {
    /// Nom lisible en anglais (rôle localisé de UI Automation, tests).
    pub fn name(self) -> &'static str {
        use AccessibleRole::*;
        match self {
            Generic => "group",
            Presentation => "",
            Group => "group",
            Button => "button",
            Link => "link",
            CheckBox => "check box",
            Switch => "toggle switch",
            RadioButton => "radio button",
            Heading(_) => "heading",
            Label => "text",
            Image => "image",
            List => "list",
            ListItem => "list item",
            Tree => "tree",
            TreeItem => "tree item",
            TabList => "tab list",
            Tab => "tab",
            TabPanel => "tab panel",
            TextInput => "edit",
            SearchInput => "search box",
            Slider => "slider",
            ProgressBar => "progress bar",
            Dialog => "dialog",
            Alert => "alert",
            Status => "status",
            Toolbar => "tool bar",
            Menu => "menu",
            MenuItem => "menu item",
            Document => "document",
        }
    }
}
