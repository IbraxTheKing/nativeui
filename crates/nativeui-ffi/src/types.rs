//! Types et constantes de l'interface.
//!
//! Aucune énumération Rust ne traverse la frontière : une constante est un
//! `int32_t`, et une valeur inconnue donne `NUI_ERROR_INVALID_ARGUMENT`.

use nativeui::{Align, ButtonRole, ButtonStyle, Capability, Color, ColorScheme, Material, Politeness, StandardIcon, TextStyle, Tone};
use nativeui_platform::{AccessibleRole, DialogKind, FileDialogMode, Platform};
use std::ffi::c_char;

use crate::status::{invalid, Res};
use crate::text::opt_text;

/// Version majeure de l'ABI. Change quand un programme déjà compilé
/// cesserait de fonctionner. **0 : provisoire**, une version mineure peut
/// encore tout changer.
pub const NUI_ABI_VERSION_MAJOR: u32 = 0;
/// Version mineure de l'ABI. Change à chaque ajout.
pub const NUI_ABI_VERSION_MINOR: u32 = 3;

/// Booléen : 0 est faux, toute autre valeur est vraie. NativeUI rend 0 ou 1.
pub type NuiBool = i32;

/// Aucun élément : pas de sélection.
pub const NUI_NO_INDEX: i64 = -1;

/// Tout objet de NativeUI. Un handle est un numéro, pas une adresse : le lire
/// à travers le pointeur est interdit, s'en servir après la destruction de
/// l'objet donne `NUI_ERROR_INVALID_HANDLE`.
pub struct NuiObject(());
/// Tout ce qui se place dans une interface. Obtenu d'un autre type par
/// `NUI_WIDGET(objet)`.
pub struct NuiWidget(());
/// L'application.
pub struct NuiApplication(());
/// Fenêtre.
pub struct NuiWindow(());
/// Texte.
pub struct NuiLabel(());
/// Bouton.
pub struct NuiButton(());
/// Champ de saisie d'une ligne.
pub struct NuiLineEdit(());
/// Zone de texte.
pub struct NuiTextEdit(());
/// Case à cocher.
pub struct NuiCheckBox(());
/// Interrupteur.
pub struct NuiSwitch(());
/// Curseur.
pub struct NuiSlider(());
/// Champ numérique.
pub struct NuiNumberField(());
/// Liste déroulante, ou choix en segments.
pub struct NuiChoice(());
/// Liste de lignes.
pub struct NuiList(());
/// Date.
pub struct NuiDatePicker(());
/// Barre de progression.
pub struct NuiProgressBar(());
/// Indicateur d'activité.
pub struct NuiSpinner(());
/// Icône.
pub struct NuiIcon(());
/// Pastille.
pub struct NuiBadge(());
/// Image.
pub struct NuiImage(());
/// Bandeau d'information.
pub struct NuiInfoBar(());
/// Trait de séparation.
pub struct NuiSeparator(());
/// Disposition de plusieurs widgets : verticale, horizontale, fluide ou
/// superposée.
pub struct NuiLayout(());
/// Grille.
pub struct NuiGrid(());
/// Carte.
pub struct NuiCard(());
/// Zone défilante.
pub struct NuiScrollArea(());
/// Section repliable.
pub struct NuiExpander(());
/// Pile de pages, une seule visible.
pub struct NuiStack(());
/// Onglets.
pub struct NuiTabs(());
/// Deux volets séparés par une poignée.
pub struct NuiSplitter(());
/// Surface dessinée par le programme.
pub struct NuiCanvas(());
/// Dessin, à donner à une surface.
pub struct NuiDrawing(());
/// Dialogue dont le contenu est un widget.
pub struct NuiDialog(());
/// Bulle attachée à un widget.
pub struct NuiPopover(());
/// Menu, à donner à une fenêtre ou à un widget.
pub struct NuiMenu(());
/// Minuteur.
pub struct NuiTimer(());
/// Abonnement à un événement.
pub struct NuiConnection(());

/// Couleur, 8 bits par composante.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NuiColor {
    /// Rouge.
    pub red: u8,
    /// Vert.
    pub green: u8,
    /// Bleu.
    pub blue: u8,
    /// Opacité : 0 transparent, 255 opaque.
    pub alpha: u8,
}

/// Rectangle, en pixels logiques.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NuiRect {
    /// Bord gauche.
    pub x: f64,
    /// Bord haut.
    pub y: f64,
    /// Largeur.
    pub width: f64,
    /// Hauteur.
    pub height: f64,
}

/// Types de fichiers proposés par un sélecteur.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NuiFileFilter {
    /// Nom affiché : « Images ».
    pub name: *const c_char,
    /// Extensions sans point, séparées par `;` : « png;jpg ».
    pub extensions: *const c_char,
}

pub(crate) unsafe fn color(c: *const NuiColor) -> Option<Color> {
    c.as_ref().map(|c| Color::rgba(c.red, c.green, c.blue, c.alpha))
}

/// Icône par son nom ; NULL ou vide : aucune.
pub(crate) unsafe fn icon(name: *const c_char) -> Res<Option<StandardIcon>> {
    match opt_text(name, "icône")? {
        None => Ok(None),
        Some(n) if n.is_empty() => Ok(None),
        Some(n) => match StandardIcon::from_name(&n) {
            Some(i) => Ok(Some(i)),
            None => invalid(format!("icône inconnue : {n:?}")),
        },
    }
}

/// Index C (`NUI_NO_INDEX` : aucun) vers Rust.
pub(crate) fn index(i: i64, len: usize) -> Res<Option<usize>> {
    match usize::try_from(i) {
        _ if i == NUI_NO_INDEX => Ok(None),
        Ok(u) if u < len => Ok(Some(u)),
        _ => invalid(format!("index {i} hors des {len} élément(s)")),
    }
}

pub(crate) fn from_index(i: Option<usize>) -> i64 {
    i.map_or(NUI_NO_INDEX, |i| i as i64)
}

/// Relie des constantes C aux variantes d'une énumération Rust.
macro_rules! convert {
    ($fn:ident, $c:ident, $rust:ty, { $($konst:ident => $variant:expr),* $(,)? }) => {
        pub(crate) fn $fn(v: $c) -> Res<$rust> {
            Ok(match v {
                $($konst => $variant,)*
                _ => return invalid(format!(concat!(stringify!($c), " inconnu : {}"), v)),
            })
        }
    };
}

/// Place d'un widget dans l'espace qu'on lui donne.
pub type NuiAlign = i32;
/// Occupe tout l'espace.
pub const NUI_ALIGN_FILL: NuiAlign = 0;
/// À gauche, ou en haut.
pub const NUI_ALIGN_START: NuiAlign = 1;
/// Au centre.
pub const NUI_ALIGN_CENTER: NuiAlign = 2;
/// À droite, ou en bas.
pub const NUI_ALIGN_END: NuiAlign = 3;
convert!(align, NuiAlign, Align, { NUI_ALIGN_FILL => Align::Fill, NUI_ALIGN_START => Align::Start, NUI_ALIGN_CENTER => Align::Center, NUI_ALIGN_END => Align::End });

/// Bouton d'un événement de souris.
pub type NuiPointerButton = i32;
/// Aucun : simple survol.
pub const NUI_POINTER_BUTTON_NONE: NuiPointerButton = 0;
/// Principal, gauche pour un droitier ; aussi le doigt et le stylet.
pub const NUI_POINTER_BUTTON_PRIMARY: NuiPointerButton = 1;
/// Celui du milieu.
pub const NUI_POINTER_BUTTON_MIDDLE: NuiPointerButton = 2;
/// Secondaire, droit pour un droitier.
pub const NUI_POINTER_BUTTON_SECONDARY: NuiPointerButton = 3;

/// Sens d'une disposition.
pub type NuiOrientation = i32;
/// De gauche à droite.
pub const NUI_HORIZONTAL: NuiOrientation = 0;
/// De haut en bas.
pub const NUI_VERTICAL: NuiOrientation = 1;
convert!(orientation, NuiOrientation, nativeui::Orientation, { NUI_HORIZONTAL => nativeui::Orientation::Horizontal, NUI_VERTICAL => nativeui::Orientation::Vertical });

/// Rôle typographique, rendu avec les styles du système.
pub type NuiTextStyle = i32;
/// Texte courant.
pub const NUI_TEXT_BODY: NuiTextStyle = 0;
/// Grand titre de page.
pub const NUI_TEXT_LARGE_TITLE: NuiTextStyle = 1;
/// Titre.
pub const NUI_TEXT_TITLE: NuiTextStyle = 2;
/// Intertitre.
pub const NUI_TEXT_HEADING: NuiTextStyle = 3;
/// Légende.
pub const NUI_TEXT_CAPTION: NuiTextStyle = 4;
/// Chiffres à chasse fixe.
pub const NUI_TEXT_NUMERIC: NuiTextStyle = 5;
/// Chasse fixe.
pub const NUI_TEXT_MONOSPACE: NuiTextStyle = 6;
/// Très grands chiffres.
pub const NUI_TEXT_DISPLAY: NuiTextStyle = 7;
/// Texte secondaire en gras.
pub const NUI_TEXT_STRONG: NuiTextStyle = 8;
convert!(text_style, NuiTextStyle, TextStyle, {
    NUI_TEXT_BODY => TextStyle::Body, NUI_TEXT_LARGE_TITLE => TextStyle::LargeTitle, NUI_TEXT_TITLE => TextStyle::Title,
    NUI_TEXT_HEADING => TextStyle::Heading, NUI_TEXT_CAPTION => TextStyle::Caption, NUI_TEXT_NUMERIC => TextStyle::Numeric,
    NUI_TEXT_MONOSPACE => TextStyle::Monospace, NUI_TEXT_DISPLAY => TextStyle::Display, NUI_TEXT_STRONG => TextStyle::Strong,
});

/// Sens d'un texte ou d'une pastille, rendu par une couleur du système.
pub type NuiTone = i32;
/// Couleur ordinaire.
pub const NUI_TONE_NEUTRAL: NuiTone = 0;
/// Couleur d'accent.
pub const NUI_TONE_ACCENT: NuiTone = 1;
/// Réussite.
pub const NUI_TONE_SUCCESS: NuiTone = 2;
/// Avertissement.
pub const NUI_TONE_WARNING: NuiTone = 3;
/// Erreur.
pub const NUI_TONE_ERROR: NuiTone = 4;
/// Texte secondaire.
pub const NUI_TONE_DIM: NuiTone = 5;
convert!(tone, NuiTone, Tone, {
    NUI_TONE_NEUTRAL => Tone::Neutral, NUI_TONE_ACCENT => Tone::Accent, NUI_TONE_SUCCESS => Tone::Success,
    NUI_TONE_WARNING => Tone::Warning, NUI_TONE_ERROR => Tone::Error, NUI_TONE_DIM => Tone::Dim,
});

/// Apparence d'un bouton.
pub type NuiButtonStyle = i32;
/// Bouton ordinaire.
pub const NUI_BUTTON_STANDARD: NuiButtonStyle = 0;
/// Action principale.
pub const NUI_BUTTON_ACCENT: NuiButtonStyle = 1;
/// Sans fond.
pub const NUI_BUTTON_FLAT: NuiButtonStyle = 2;
/// Action qui détruit des données.
pub const NUI_BUTTON_DESTRUCTIVE: NuiButtonStyle = 3;
/// En verre, là où le système en a.
pub const NUI_BUTTON_GLASS: NuiButtonStyle = 4;
/// Lien.
pub const NUI_BUTTON_LINK: NuiButtonStyle = 5;
/// Fond léger.
pub const NUI_BUTTON_TONAL: NuiButtonStyle = 6;
convert!(button_style, NuiButtonStyle, ButtonStyle, {
    NUI_BUTTON_STANDARD => ButtonStyle::Standard, NUI_BUTTON_ACCENT => ButtonStyle::Accent, NUI_BUTTON_FLAT => ButtonStyle::Flat,
    NUI_BUTTON_DESTRUCTIVE => ButtonStyle::Destructive, NUI_BUTTON_GLASS => ButtonStyle::Glass, NUI_BUTTON_LINK => ButtonStyle::Link,
    NUI_BUTTON_TONAL => ButtonStyle::Tonal,
});

/// Rôle d'un bouton de dialogue : place, touche et couleur en découlent.
pub type NuiButtonRole = i32;
/// Bouton ordinaire.
pub const NUI_ROLE_NORMAL: NuiButtonRole = 0;
/// Action recommandée (Entrée).
pub const NUI_ROLE_DEFAULT: NuiButtonRole = 1;
/// Action qui perd des données.
pub const NUI_ROLE_DESTRUCTIVE: NuiButtonRole = 2;
/// Renonce (Échap).
pub const NUI_ROLE_CANCEL: NuiButtonRole = 3;
convert!(button_role, NuiButtonRole, ButtonRole, {
    NUI_ROLE_NORMAL => ButtonRole::Normal, NUI_ROLE_DEFAULT => ButtonRole::Default,
    NUI_ROLE_DESTRUCTIVE => ButtonRole::Destructive, NUI_ROLE_CANCEL => ButtonRole::Cancel,
});

/// Gravité d'un message.
pub type NuiDialogKind = i32;
/// Information.
pub const NUI_DIALOG_INFO: NuiDialogKind = 0;
/// Question.
pub const NUI_DIALOG_QUESTION: NuiDialogKind = 1;
/// Avertissement.
pub const NUI_DIALOG_WARNING: NuiDialogKind = 2;
/// Erreur.
pub const NUI_DIALOG_ERROR: NuiDialogKind = 3;
convert!(dialog_kind, NuiDialogKind, DialogKind, {
    NUI_DIALOG_INFO => DialogKind::Info, NUI_DIALOG_QUESTION => DialogKind::Question,
    NUI_DIALOG_WARNING => DialogKind::Warning, NUI_DIALOG_ERROR => DialogKind::Error,
});

/// Ce que choisit un sélecteur de fichiers.
pub type NuiFileDialogMode = i32;
/// Un fichier.
pub const NUI_FILE_OPEN: NuiFileDialogMode = 0;
/// Plusieurs fichiers.
pub const NUI_FILE_OPEN_MANY: NuiFileDialogMode = 1;
/// Un dossier.
pub const NUI_FILE_FOLDER: NuiFileDialogMode = 2;
/// Où enregistrer.
pub const NUI_FILE_SAVE: NuiFileDialogMode = 3;
convert!(file_mode, NuiFileDialogMode, FileDialogMode, {
    NUI_FILE_OPEN => FileDialogMode::OpenFile, NUI_FILE_OPEN_MANY => FileDialogMode::OpenFiles,
    NUI_FILE_FOLDER => FileDialogMode::OpenFolder, NUI_FILE_SAVE => FileDialogMode::Save,
});

/// Thème de l'application.
pub type NuiColorScheme = i32;
/// Celui du système.
pub const NUI_SCHEME_SYSTEM: NuiColorScheme = 0;
/// Toujours clair.
pub const NUI_SCHEME_LIGHT: NuiColorScheme = 1;
/// Toujours sombre.
pub const NUI_SCHEME_DARK: NuiColorScheme = 2;
convert!(color_scheme, NuiColorScheme, ColorScheme, { NUI_SCHEME_SYSTEM => ColorScheme::System, NUI_SCHEME_LIGHT => ColorScheme::Light, NUI_SCHEME_DARK => ColorScheme::Dark });

/// Matériau voulu ; le système décide du matériau réel.
pub type NuiMaterial = i32;
/// Fond opaque.
pub const NUI_MATERIAL_SOLID: NuiMaterial = 0;
/// Verre (Liquid Glass, Acrylic).
pub const NUI_MATERIAL_GLASS: NuiMaterial = 1;
/// Verre très transparent.
pub const NUI_MATERIAL_CLEAR_GLASS: NuiMaterial = 2;
/// Fond d'application (Mica).
pub const NUI_MATERIAL_SURFACE: NuiMaterial = 3;
/// Barre latérale.
pub const NUI_MATERIAL_SIDEBAR: NuiMaterial = 4;
convert!(material, NuiMaterial, Material, {
    NUI_MATERIAL_SOLID => Material::Solid, NUI_MATERIAL_GLASS => Material::Glass, NUI_MATERIAL_CLEAR_GLASS => Material::ClearGlass,
    NUI_MATERIAL_SURFACE => Material::Surface, NUI_MATERIAL_SIDEBAR => Material::Sidebar,
});

/// Rôle d'un widget pour les lecteurs d'écran.
pub type NuiAccessibleRole = i32;
/// Conteneur sans sémantique propre.
pub const NUI_ACCESSIBLE_GENERIC: NuiAccessibleRole = 0;
/// Décoratif.
pub const NUI_ACCESSIBLE_PRESENTATION: NuiAccessibleRole = 1;
/// Groupe.
pub const NUI_ACCESSIBLE_GROUP: NuiAccessibleRole = 2;
/// Bouton.
pub const NUI_ACCESSIBLE_BUTTON: NuiAccessibleRole = 3;
/// Lien.
pub const NUI_ACCESSIBLE_LINK: NuiAccessibleRole = 4;
/// Image.
pub const NUI_ACCESSIBLE_IMAGE: NuiAccessibleRole = 5;
/// Titre de premier niveau.
pub const NUI_ACCESSIBLE_HEADING: NuiAccessibleRole = 6;
/// Liste.
pub const NUI_ACCESSIBLE_LIST: NuiAccessibleRole = 7;
/// Ligne d'une liste.
pub const NUI_ACCESSIBLE_LIST_ITEM: NuiAccessibleRole = 8;
/// Alerte.
pub const NUI_ACCESSIBLE_ALERT: NuiAccessibleRole = 9;
/// Zone d'état.
pub const NUI_ACCESSIBLE_STATUS: NuiAccessibleRole = 10;
convert!(accessible_role, NuiAccessibleRole, AccessibleRole, {
    NUI_ACCESSIBLE_GENERIC => AccessibleRole::Generic, NUI_ACCESSIBLE_PRESENTATION => AccessibleRole::Presentation,
    NUI_ACCESSIBLE_GROUP => AccessibleRole::Group, NUI_ACCESSIBLE_BUTTON => AccessibleRole::Button, NUI_ACCESSIBLE_LINK => AccessibleRole::Link,
    NUI_ACCESSIBLE_IMAGE => AccessibleRole::Image, NUI_ACCESSIBLE_HEADING => AccessibleRole::Heading(1), NUI_ACCESSIBLE_LIST => AccessibleRole::List,
    NUI_ACCESSIBLE_LIST_ITEM => AccessibleRole::ListItem, NUI_ACCESSIBLE_ALERT => AccessibleRole::Alert, NUI_ACCESSIBLE_STATUS => AccessibleRole::Status,
});

/// Quand un lecteur d'écran lit une annonce.
pub type NuiPoliteness = i32;
/// Quand il a fini sa phrase.
pub const NUI_POLITE: NuiPoliteness = 0;
/// Tout de suite.
pub const NUI_ASSERTIVE: NuiPoliteness = 1;
convert!(politeness, NuiPoliteness, Politeness, { NUI_POLITE => Politeness::Polite, NUI_ASSERTIVE => Politeness::Assertive });

/// Système sur lequel tourne l'application.
pub type NuiPlatform = i32;
/// Système que cette version de l'interface C ne connaît pas.
pub const NUI_PLATFORM_UNKNOWN: NuiPlatform = 0;
/// Linux, GTK 4 et libadwaita.
pub const NUI_PLATFORM_LINUX: NuiPlatform = 1;
/// Windows, WinUI 3.
pub const NUI_PLATFORM_WINDOWS: NuiPlatform = 2;
/// macOS, AppKit.
pub const NUI_PLATFORM_MACOS: NuiPlatform = 3;
/// Android.
pub const NUI_PLATFORM_ANDROID: NuiPlatform = 4;
/// iOS et iPadOS.
pub const NUI_PLATFORM_IOS: NuiPlatform = 5;
/// Sans affichage : `nui_test_application_create`.
pub const NUI_PLATFORM_HEADLESS: NuiPlatform = 6;

pub(crate) fn platform(p: Platform) -> NuiPlatform {
    match p {
        Platform::Linux => NUI_PLATFORM_LINUX,
        Platform::Windows => NUI_PLATFORM_WINDOWS,
        Platform::MacOS => NUI_PLATFORM_MACOS,
        Platform::Android => NUI_PLATFORM_ANDROID,
        Platform::IOS => NUI_PLATFORM_IOS,
        Platform::Headless => NUI_PLATFORM_HEADLESS,
        _ => NUI_PLATFORM_UNKNOWN,
    }
}

/// Niveau de prise en charge d'une capacité.
pub type NuiSupport = i32;
/// Absente.
pub const NUI_SUPPORT_NONE: NuiSupport = 0;
/// Présente, avec une limite.
pub const NUI_SUPPORT_PARTIAL: NuiSupport = 1;
/// Présente.
pub const NUI_SUPPORT_FULL: NuiSupport = 2;

/// Fonctionnalité qui dépend du système.
pub type NuiCapability = i32;
/// Dialogues du système.
pub const NUI_CAPABILITY_MESSAGE_DIALOGS: NuiCapability = 0;
/// Sélecteurs de fichiers.
pub const NUI_CAPABILITY_FILE_DIALOGS: NuiCapability = 1;
/// Écrire dans le presse-papiers.
pub const NUI_CAPABILITY_CLIPBOARD_WRITE: NuiCapability = 2;
/// Lire le presse-papiers.
pub const NUI_CAPABILITY_CLIPBOARD_READ: NuiCapability = 3;
/// Ouvrir une adresse.
pub const NUI_CAPABILITY_OPEN_URI: NuiCapability = 4;
/// Flou natif derrière une fenêtre ou une surface.
pub const NUI_CAPABILITY_NATIVE_BLUR: NuiCapability = 5;
/// Notifications.
pub const NUI_CAPABILITY_NOTIFICATIONS: NuiCapability = 6;
/// Corbeille.
pub const NUI_CAPABILITY_TRASH: NuiCapability = 7;
/// Montrer un fichier dans le gestionnaire de fichiers.
pub const NUI_CAPABILITY_REVEAL_FILE: NuiCapability = 8;
/// `nui_widget_bounds`.
pub const NUI_CAPABILITY_WIDGET_BOUNDS: NuiCapability = 9;
/// `nui_window_save_png`.
pub const NUI_CAPABILITY_WINDOW_CAPTURE: NuiCapability = 10;
/// Menus contextuels.
pub const NUI_CAPABILITY_CONTEXT_MENUS: NuiCapability = 11;
/// Déposer des fichiers sur une fenêtre.
pub const NUI_CAPABILITY_FILE_DROP: NuiCapability = 12;
/// `NUI_EVENT_ACTIVE_CHANGED`.
pub const NUI_CAPABILITY_WINDOW_FOCUS: NuiCapability = 13;
/// `NUI_EVENT_FOCUS_CHANGED`.
pub const NUI_CAPABILITY_WIDGET_FOCUS: NuiCapability = 14;
/// Noms et rôles donnés aux lecteurs d'écran.
pub const NUI_CAPABILITY_ACCESSIBILITY: NuiCapability = 15;
/// `nui_application_announce`.
pub const NUI_CAPABILITY_ANNOUNCEMENTS: NuiCapability = 16;
/// `NUI_EVENT_SUSPENDED` et `NUI_EVENT_RESUMED`.
pub const NUI_CAPABILITY_SUSPEND_RESUME: NuiCapability = 17;
convert!(capability, NuiCapability, Capability, {
    NUI_CAPABILITY_MESSAGE_DIALOGS => Capability::MessageDialogs, NUI_CAPABILITY_FILE_DIALOGS => Capability::FileDialogs,
    NUI_CAPABILITY_CLIPBOARD_WRITE => Capability::ClipboardWrite, NUI_CAPABILITY_CLIPBOARD_READ => Capability::ClipboardRead,
    NUI_CAPABILITY_OPEN_URI => Capability::OpenUri, NUI_CAPABILITY_NATIVE_BLUR => Capability::NativeBlur,
    NUI_CAPABILITY_NOTIFICATIONS => Capability::SystemNotifications, NUI_CAPABILITY_TRASH => Capability::Trash,
    NUI_CAPABILITY_REVEAL_FILE => Capability::RevealInFileManager, NUI_CAPABILITY_WIDGET_BOUNDS => Capability::WidgetBounds,
    NUI_CAPABILITY_WINDOW_CAPTURE => Capability::WindowCapture, NUI_CAPABILITY_CONTEXT_MENUS => Capability::ContextMenus,
    NUI_CAPABILITY_FILE_DROP => Capability::FileDrop, NUI_CAPABILITY_WINDOW_FOCUS => Capability::WindowFocusEvents,
    NUI_CAPABILITY_WIDGET_FOCUS => Capability::FocusEvents, NUI_CAPABILITY_ACCESSIBILITY => Capability::Accessibility,
    NUI_CAPABILITY_ANNOUNCEMENTS => Capability::AccessibilityAnnouncements, NUI_CAPABILITY_SUSPEND_RESUME => Capability::AppSuspendResume,
});
