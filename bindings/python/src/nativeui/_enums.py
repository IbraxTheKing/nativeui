"""Énumérations. Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier."""

from enum import IntEnum

__all__ = ["Align", "Orientation", "TextStyle", "Tone", "ButtonStyle", "ButtonRole", "DialogKind", "FileDialogMode", "ColorScheme", "Material", "AccessibleRole", "Politeness", "Platform", "Support", "Capability", "LineEditKind", "ChoiceKind", "PointerButton"]


class Align(IntEnum):
    """Placement d'un widget dans la place qu'on lui donne."""

    #: Occupe tout l'espace.
    FILL = 0
    #: À gauche, ou en haut.
    START = 1
    #: Au centre.
    CENTER = 2
    #: À droite, ou en bas.
    END = 3


class Orientation(IntEnum):
    """Direction d'une disposition ou de volets."""

    #: De gauche à droite.
    HORIZONTAL = 0
    #: De haut en bas.
    VERTICAL = 1


class TextStyle(IntEnum):
    """Rôle typographique d'un texte."""

    #: Texte courant.
    BODY = 0
    #: Grand titre de page.
    LARGE_TITLE = 1
    #: Titre.
    TITLE = 2
    #: Intertitre.
    HEADING = 3
    #: Légende.
    CAPTION = 4
    #: Chiffres à chasse fixe.
    NUMERIC = 5
    #: Chasse fixe.
    MONOSPACE = 6
    #: Très grands chiffres.
    DISPLAY = 7
    #: Texte secondaire en gras.
    STRONG = 8


class Tone(IntEnum):
    """Ton d'un texte, d'une icône ou d'un message."""

    #: Couleur ordinaire.
    NEUTRAL = 0
    #: Couleur d'accent.
    ACCENT = 1
    #: Réussite.
    SUCCESS = 2
    #: Avertissement.
    WARNING = 3
    #: Erreur.
    ERROR = 4
    #: Texte secondaire.
    DIM = 5


class ButtonStyle(IntEnum):
    """Apparence d'un bouton."""

    #: Bouton ordinaire.
    STANDARD = 0
    #: Action principale.
    ACCENT = 1
    #: Sans fond.
    FLAT = 2
    #: Action qui détruit des données.
    DESTRUCTIVE = 3
    #: En verre, là où le système en a.
    GLASS = 4
    #: Lien.
    LINK = 5
    #: Fond léger.
    TONAL = 6


class ButtonRole(IntEnum):
    """Rôle d'un bouton de dialogue."""

    #: Bouton ordinaire.
    NORMAL = 0
    #: Action recommandée (Entrée).
    DEFAULT = 1
    #: Action qui perd des données.
    DESTRUCTIVE = 2
    #: Renonce (Échap).
    CANCEL = 3


class DialogKind(IntEnum):
    """Gravité d'un message."""

    #: Information.
    INFO = 0
    #: Question.
    QUESTION = 1
    #: Avertissement.
    WARNING = 2
    #: Erreur.
    ERROR = 3


class FileDialogMode(IntEnum):
    """Ce que choisit un sélecteur de fichiers."""

    #: Un fichier.
    OPEN = 0
    #: Plusieurs fichiers.
    OPEN_MANY = 1
    #: Un dossier.
    FOLDER = 2
    #: Où enregistrer.
    SAVE = 3


class ColorScheme(IntEnum):
    """Apparence claire ou sombre."""

    #: Celui du système.
    SYSTEM = 0
    #: Toujours clair.
    LIGHT = 1
    #: Toujours sombre.
    DARK = 2


class Material(IntEnum):
    """Matériau voulu ; le système donne celui qu'il a."""

    #: Fond opaque.
    SOLID = 0
    #: Verre (Liquid Glass, Acrylic).
    GLASS = 1
    #: Verre très transparent.
    CLEAR_GLASS = 2
    #: Fond d'application (Mica).
    SURFACE = 3
    #: Barre latérale.
    SIDEBAR = 4


class AccessibleRole(IntEnum):
    """Rôle lu par les lecteurs d'écran."""

    #: Conteneur sans sémantique propre.
    GENERIC = 0
    #: Décoratif.
    PRESENTATION = 1
    #: Groupe.
    GROUP = 2
    #: Bouton.
    BUTTON = 3
    #: Lien.
    LINK = 4
    #: Image.
    IMAGE = 5
    #: Titre de premier niveau.
    HEADING = 6
    #: Liste.
    LIST = 7
    #: Ligne d'une liste.
    LIST_ITEM = 8
    #: Alerte.
    ALERT = 9
    #: Zone d'état.
    STATUS = 10


class Politeness(IntEnum):
    """Une annonce attend, ou interrompt."""

    #: Quand il a fini sa phrase.
    POLITE = 0
    #: Tout de suite.
    ASSERTIVE = 1


class Platform(IntEnum):
    """Système."""

    #: Système que cette version de l'interface C ne connaît pas.
    UNKNOWN = 0
    #: Linux, GTK 4 et libadwaita.
    LINUX = 1
    #: Windows, WinUI 3.
    WINDOWS = 2
    #: macOS, AppKit.
    MACOS = 3
    #: Android.
    ANDROID = 4
    #: iOS et iPadOS.
    IOS = 5
    #: Sans affichage : `nui_test_application_create`.
    HEADLESS = 6


class Support(IntEnum):
    """Niveau de prise en charge."""

    #: Absente.
    UNSUPPORTED = 0
    #: Présente, avec une limite.
    PARTIAL = 1
    #: Présente.
    FULL = 2


class Capability(IntEnum):
    """Ce qu'un système sait faire ou non."""

    #: Dialogues du système.
    MESSAGE_DIALOGS = 0
    #: Sélecteurs de fichiers.
    FILE_DIALOGS = 1
    #: Écrire dans le presse-papiers.
    CLIPBOARD_WRITE = 2
    #: Lire le presse-papiers.
    CLIPBOARD_READ = 3
    #: Ouvrir une adresse.
    OPEN_URI = 4
    #: Flou natif derrière une fenêtre ou une surface.
    NATIVE_BLUR = 5
    #: Notifications.
    NOTIFICATIONS = 6
    #: Corbeille.
    TRASH = 7
    #: Montrer un fichier dans le gestionnaire de fichiers.
    REVEAL_FILE = 8
    #: `nui_widget_bounds`.
    WIDGET_BOUNDS = 9
    #: `nui_window_save_png`.
    WINDOW_CAPTURE = 10
    #: Menus contextuels.
    CONTEXT_MENUS = 11
    #: Déposer des fichiers sur une fenêtre.
    FILE_DROP = 12
    #: `NUI_EVENT_ACTIVE_CHANGED`.
    WINDOW_FOCUS = 13
    #: `NUI_EVENT_FOCUS_CHANGED`.
    WIDGET_FOCUS = 14
    #: Noms et rôles donnés aux lecteurs d'écran.
    ACCESSIBILITY = 15
    #: `nui_application_announce`.
    ANNOUNCEMENTS = 16
    #: `NUI_EVENT_SUSPENDED` et `NUI_EVENT_RESUMED`.
    SUSPEND_RESUME = 17


class LineEditKind(IntEnum):
    """Sorte de champ de saisie."""

    #: Texte ordinaire.
    TEXT = 0
    #: Mot de passe, masqué.
    PASSWORD = 1
    #: Recherche.
    SEARCH = 2


class ChoiceKind(IntEnum):
    """Forme d'un choix."""

    #: Liste déroulante.
    COMBO = 0
    #: Segments, tous visibles.
    SEGMENTED = 1


class PointerButton(IntEnum):
    """Bouton de la souris."""

    #: Aucun : simple survol.
    NONE = 0
    #: Principal, gauche pour un droitier ; aussi le doigt et le stylet.
    PRIMARY = 1
    #: Celui du milieu.
    MIDDLE = 2
    #: Secondaire, droit pour un droitier.
    SECONDARY = 3
