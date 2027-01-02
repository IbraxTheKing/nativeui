/*
 * NativeUI, interface C.
 *
 * Règles communes (docs/ffi/contrat.md) :
 *
 * - Les chaînes sont en UTF-8 et finissent par un octet nul. NativeUI copie
 *   celles qu'elle reçoit. Un `char *` rendu se libère par nui_string_free ;
 *   un `const char *` ne se libère pas.
 * - Un handle est un numéro, pas une adresse. Se servir d'un objet détruit
 *   donne NUI_ERROR_INVALID_HANDLE, jamais un plantage.
 * - Un widget appartient à son parent, une fenêtre à l'application.
 * - Une fonction rend un NuiStatus, ou un pointeur qui vaut NULL en cas
 *   d'erreur : nui_last_error et nui_last_error_message disent alors laquelle.
 * - Tout s'appelle depuis le thread de l'interface, sauf nui_application_post,
 *   nui_object_release, nui_string_free, nui_is_ui_thread, nui_last_error,
 *   nui_last_error_message, nui_version et nui_abi_version.
 *
 * Fichier généré par tools/entete_c.py : ne pas le modifier.
 */


#ifndef NATIVEUI_H
#define NATIVEUI_H

#include <stddef.h>
#include <stdint.h>
/* Voir un objet comme un widget, ou comme un objet quelconque. Le type réel est
 * vérifié à chaque appel : une erreur donne NUI_ERROR_WRONG_TYPE. */
#define NUI_WIDGET(object) ((NuiWidget *)(object))
#define NUI_OBJECT(object) ((NuiObject *)(object))

/* Point d'entrée d'une application : « NUI_MAIN(app) » une fois, hors de toute
 * fonction, où « void app(void *user_data) » crée l'application, montre une
 * fenêtre et appelle nui_application_run. Écrit le « main » du programme, ou
 * sous Android ce qu'appelle ax.ibr.nativeui.NativeUiActivity. Voir nui_launch. */
#ifdef __cplusplus
#define NUI_ENTRY extern "C"
#else
#define NUI_ENTRY extern
#endif
#if defined(__ANDROID__) || defined(NUI_ANDROID)
#define NUI_MAIN(function)                                                              \
    NUI_ENTRY __attribute__((visibility("default"))) void                               \
    Java_ax_ibr_nativeui_Native_start(void *env, void *type, void *host);               \
    void Java_ax_ibr_nativeui_Native_start(void *env, void *type, void *host) {         \
        (void)type;                                                                     \
        nui_android_start(env, host, function, NULL);                                   \
    }                                                                                   \
    NUI_ENTRY int nui_main_needs_a_semicolon
#else
#define NUI_MAIN(function)                                                              \
    int main(void) { return nui_launch(function, NULL) == NUI_OK ? 0 : 1; }             \
    NUI_ENTRY int nui_main_needs_a_semicolon
#endif


// Version majeure de l'ABI. Change quand un programme déjà compilé
// cesserait de fonctionner. **0 : provisoire**, une version mineure peut
// encore tout changer.
#define NUI_ABI_VERSION_MAJOR 0

// Version mineure de l'ABI. Change à chaque ajout.
#define NUI_ABI_VERSION_MINOR 3

// Aucun élément : pas de sélection.
#define NUI_NO_INDEX (-1)

// L'application.
typedef struct NuiApplication NuiApplication;

// Pastille.
typedef struct NuiBadge NuiBadge;

// Bouton.
typedef struct NuiButton NuiButton;

// Surface dessinée par le programme.
typedef struct NuiCanvas NuiCanvas;

// Carte.
typedef struct NuiCard NuiCard;

// Case à cocher.
typedef struct NuiCheckBox NuiCheckBox;

// Liste déroulante, ou choix en segments.
typedef struct NuiChoice NuiChoice;

// Abonnement à un événement.
typedef struct NuiConnection NuiConnection;

// Date.
typedef struct NuiDatePicker NuiDatePicker;

// Dialogue dont le contenu est un widget.
typedef struct NuiDialog NuiDialog;

// Dessin, à donner à une surface.
typedef struct NuiDrawing NuiDrawing;

// Section repliable.
typedef struct NuiExpander NuiExpander;

// Grille.
typedef struct NuiGrid NuiGrid;

// Icône.
typedef struct NuiIcon NuiIcon;

// Image.
typedef struct NuiImage NuiImage;

// Bandeau d'information.
typedef struct NuiInfoBar NuiInfoBar;

// Texte.
typedef struct NuiLabel NuiLabel;

// Disposition de plusieurs widgets : verticale, horizontale, fluide ou
// superposée.
typedef struct NuiLayout NuiLayout;

// Champ de saisie d'une ligne.
typedef struct NuiLineEdit NuiLineEdit;

// Liste de lignes.
typedef struct NuiList NuiList;

// Menu, à donner à une fenêtre ou à un widget.
typedef struct NuiMenu NuiMenu;

// Champ numérique.
typedef struct NuiNumberField NuiNumberField;

// Tout objet de NativeUI. Un handle est un numéro, pas une adresse : le lire
// à travers le pointeur est interdit, s'en servir après la destruction de
// l'objet donne `NUI_ERROR_INVALID_HANDLE`.
typedef struct NuiObject NuiObject;

// Bulle attachée à un widget.
typedef struct NuiPopover NuiPopover;

// Barre de progression.
typedef struct NuiProgressBar NuiProgressBar;

// Zone défilante.
typedef struct NuiScrollArea NuiScrollArea;

// Trait de séparation.
typedef struct NuiSeparator NuiSeparator;

// Curseur.
typedef struct NuiSlider NuiSlider;

// Indicateur d'activité.
typedef struct NuiSpinner NuiSpinner;

// Deux volets séparés par une poignée.
typedef struct NuiSplitter NuiSplitter;

// Pile de pages, une seule visible.
typedef struct NuiStack NuiStack;

// Interrupteur.
typedef struct NuiSwitch NuiSwitch;

// Onglets.
typedef struct NuiTabs NuiTabs;

// Zone de texte.
typedef struct NuiTextEdit NuiTextEdit;

// Minuteur.
typedef struct NuiTimer NuiTimer;

// Tout ce qui se place dans une interface. Obtenu d'un autre type par
// `NUI_WIDGET(objet)`.
typedef struct NuiWidget NuiWidget;

// Fenêtre.
typedef struct NuiWindow NuiWindow;

// Résultat d'une fonction : `NUI_OK`, ou un code `NUI_ERROR_…`.
typedef int32_t NuiStatus;

// Booléen : 0 est faux, toute autre valeur est vraie. NativeUI rend 0 ou 1.
typedef int32_t NuiBool;

// Thème de l'application.
typedef int32_t NuiColorScheme;

// Couleur, 8 bits par composante.
typedef struct {
    // Rouge.
    uint8_t red;
    // Vert.
    uint8_t green;
    // Bleu.
    uint8_t blue;
    // Opacité : 0 transparent, 255 opaque.
    uint8_t alpha;
} NuiColor;

// Quand un lecteur d'écran lit une annonce.
typedef int32_t NuiPoliteness;

// Système sur lequel tourne l'application.
typedef int32_t NuiPlatform;

// Fonctionnalité qui dépend du système.
typedef int32_t NuiCapability;

// Niveau de prise en charge d'une capacité.
typedef int32_t NuiSupport;

// Place d'un widget dans l'espace qu'on lui donne.
typedef int32_t NuiAlign;

// Sorte d'un événement. Entre parenthèses : qui l'émet, puis le champ de
// `NuiEvent` rempli.
typedef int32_t NuiEventType;

// Bouton d'un événement de souris.
typedef int32_t NuiPointerButton;

// Ce que reçoit un rappel. L'événement et tout ce qu'il désigne ne sont
// valables que pendant l'appel : copier ce qui doit durer.
//
// Des champs peuvent être ajoutés à la fin ; `struct_size` dit lesquels
// existent. Un champ que l'événement ne remplit pas vaut 0, NULL ou, pour
// `index`, `NUI_NO_INDEX`.
typedef struct {
    // Taille de cette structure dans la bibliothèque, en octets.
    uint32_t struct_size;
    // Sorte de l'événement.
    NuiEventType kind;
    // Objet qui l'émet ; l'application pour une réponse ou un appel différé.
    NuiObject *source;
    // Texte, en UTF-8.
    const char *text;
    // Position, ou nombre entier.
    int64_t index;
    // Nombre.
    double value;
    // Oui ou non.
    NuiBool checked;
    // Largeur, en pixels logiques.
    int32_t width;
    // Hauteur, en pixels logiques.
    int32_t height;
    // Année.
    int32_t year;
    // Mois, de 1 à 12.
    int32_t month;
    // Jour, de 1 à 31.
    int32_t day;
    // Chemins de fichiers.
    const char *const *paths;
    // Nombre de chemins.
    size_t path_count;
    // Abscisse dans la surface, ou défilement, en pixels logiques.
    double x;
    // Ordonnée dans la surface, ou défilement, en pixels logiques.
    double y;
    // Bouton de la souris.
    NuiPointerButton button;
    // Nombre de clics : 2 pour un double-clic.
    int32_t clicks;
} NuiEvent;

// Fonction appelée pour un événement, toujours sur le thread de l'interface,
// jamais pendant l'appel qui l'a confiée. Aucune exception, aucun `longjmp` ne
// doit en sortir.
typedef void (*NuiCallback)(const NuiEvent *event, void *user_data);

// Libère `user_data`. Appelée une fois et une seule, quand NativeUI ne s'en
// servira plus : abonnement défait, réponse reçue, objet détruit. Si la
// fonction qui reçoit `user_data` échoue, l'appel a lieu tout de suite, sur le
// thread appelant.
typedef void (*NuiDestroy)(void *user_data);

// Sens d'une disposition.
typedef int32_t NuiOrientation;

// Fonction de l'application : la créer, montrer une fenêtre, appeler
// `nui_application_run`. Aucune exception, aucun `longjmp` ne doit en sortir.
typedef void (*NuiMain)(void *user_data);

// Gravité d'un message.
typedef int32_t NuiDialogKind;

// Rôle d'un bouton de dialogue : place, touche et couleur en découlent.
typedef int32_t NuiButtonRole;

// Ce que choisit un sélecteur de fichiers.
typedef int32_t NuiFileDialogMode;

// Types de fichiers proposés par un sélecteur.
typedef struct {
    // Nom affiché : « Images ».
    const char *name;
    // Extensions sans point, séparées par `;` : « png;jpg ».
    const char *extensions;
} NuiFileFilter;

// Matériau voulu ; le système décide du matériau réel.
typedef int32_t NuiMaterial;

// Rectangle, en pixels logiques.
typedef struct {
    // Bord gauche.
    double x;
    // Bord haut.
    double y;
    // Largeur.
    double width;
    // Hauteur.
    double height;
} NuiRect;

// Rôle d'un widget pour les lecteurs d'écran.
typedef int32_t NuiAccessibleRole;

// Rôle typographique, rendu avec les styles du système.
typedef int32_t NuiTextStyle;

// Sens d'un texte ou d'une pastille, rendu par une couleur du système.
typedef int32_t NuiTone;

// Apparence d'un bouton.
typedef int32_t NuiButtonStyle;

// Sorte de champ de saisie.
typedef int32_t NuiLineEditKind;

// Présentation d'un choix.
typedef int32_t NuiChoiceKind;

// Clic, ou activation au clavier (bouton ; texte, icône, image, pastille,
// carte et dispositions deviennent alors cliquables).
#define NUI_EVENT_CLICKED 1

// L'utilisateur a modifié le texte (champ et zone de texte ; `text`).
#define NUI_EVENT_TEXT_CHANGED 2

// Touche Entrée (champ de saisie).
#define NUI_EVENT_ACTIVATED 3

// Coché ou non, déplié ou non (case, interrupteur, section ; `checked`).
#define NUI_EVENT_TOGGLED 4

// Nouvelle valeur (curseur, champ numérique ; `value`).
#define NUI_EVENT_VALUE_CHANGED 5

// Autre élément choisi (choix, liste, onglets ; `index`).
#define NUI_EVENT_SELECTION_CHANGED 6

// Autre date (date ; `year`, `month`, `day`, à 0 si elle est effacée).
#define NUI_EVENT_DATE_CHANGED 7

// Commande choisie (fenêtre : barre d'outils et menus ; bandeau ; dialogue ;
// widget qui porte un menu ; `text` : identifiant de la commande).
#define NUI_EVENT_ACTION 8

// L'utilisateur veut fermer la fenêtre ; voir `nui_window_set_confirm_close`.
#define NUI_EVENT_CLOSE_REQUESTED 9

// Refermé par l'utilisateur (dialogue, bulle, bandeau).
#define NUI_EVENT_CLOSED 10

// Nouvelle taille (fenêtre, surface ; `width`, `height`).
#define NUI_EVENT_RESIZED 11

// La fenêtre devient ou cesse d'être active (`checked`).
#define NUI_EVENT_ACTIVE_CHANGED 12

// Autre page affichée (fenêtre ; `text` : identifiant de la page).
#define NUI_EVENT_PAGE_CHANGED 13

// Texte du champ de recherche (fenêtre ; `text`).
#define NUI_EVENT_SEARCH_CHANGED 14

// Fichiers déposés (fenêtre ; `paths`, `path_count`).
#define NUI_EVENT_FILES_DROPPED 15

// L'utilisateur veut fermer un onglet (`index`) ; à l'application de le
// retirer.
#define NUI_EVENT_TAB_CLOSE_REQUESTED 16

// Poignée déplacée (volets ; `index` : taille du volet gardé, en pixels).
#define NUI_EVENT_SPLIT_MOVED 17

// Le focus clavier entre dans le widget ou en sort (`checked`).
#define NUI_EVENT_FOCUS_CHANGED 18

// L'objet n'existe plus (tout objet sauf une connexion). `source` ne sert
// plus qu'à le reconnaître : toute fonction répond déjà
// `NUI_ERROR_INVALID_HANDLE`.
#define NUI_EVENT_DESTROYED 19

// Battement (minuteur).
#define NUI_EVENT_TIMEOUT 20

// Bouton enfoncé, ou doigt posé (surface ; `x`, `y`, `button`, `clicks`).
#define NUI_EVENT_POINTER_DOWN 21

// Déplacement, bouton enfoncé ou non (surface ; `x`, `y`, `button`).
#define NUI_EVENT_POINTER_MOVED 22

// Bouton relâché (surface ; `x`, `y`, `button`).
#define NUI_EVENT_POINTER_UP 23

// Le pointeur entre dans la surface (`x`, `y`).
#define NUI_EVENT_POINTER_ENTERED 24

// Le pointeur en sort (`x`, `y`).
#define NUI_EVENT_POINTER_LEFT 25

// Geste interrompu : ne pas attendre `NUI_EVENT_POINTER_UP` (surface).
#define NUI_EVENT_POINTER_CANCELLED 26

// Molette ou défilement (surface ; `x`, `y` : déplacement, en pixels).
#define NUI_EVENT_SCROLLED 27

// Touche qui n'écrit rien, ou raccourci (surface ; `text` : « Left »,
// « Primary+C », comme dans un menu).
#define NUI_EVENT_KEY_PRESSED 28

// Texte tapé, déjà composé (surface ; `text`).
#define NUI_EVENT_TEXT_INPUT 29

// La boucle d'événements tourne (application).
#define NUI_EVENT_STARTED 40

// Passage en arrière-plan, sur mobile (application).
#define NUI_EVENT_SUSPENDED 41

// Retour au premier plan (application).
#define NUI_EVENT_RESUMED 42

// La boucle est arrêtée, les widgets existent encore (application).
#define NUI_EVENT_CLOSING 43

// Thème, accent ou réglage du système (application, surface ; `checked` : sombre).
#define NUI_EVENT_APPEARANCE_CHANGED 44

// Fonction confiée à `nui_application_post`. Reçu par ce rappel seulement.
#define NUI_EVENT_POSTED 60

// Réponse à un dialogue (`index` : bouton, `NUI_NO_INDEX` s'il est refermé
// sans choix ; `text` : texte saisi). Reçu par ce rappel seulement.
#define NUI_EVENT_RESPONSE 61

// Réponse à un sélecteur de fichiers (`paths`, `path_count` : 0 si
// l'utilisateur renonce). Reçu par ce rappel seulement.
#define NUI_EVENT_FILES_CHOSEN 62

// Contenu du presse-papiers (`text`, NULL s'il n'y a pas de texte). Reçu par
// ce rappel seulement.
#define NUI_EVENT_CLIPBOARD_TEXT 63

// La demande est faite.
#define NUI_OK 0

// Un pointeur obligatoire vaut NULL.
#define NUI_ERROR_NULL_ARGUMENT 1

// Valeur hors des bornes, constante inconnue, insertion impossible.
#define NUI_ERROR_INVALID_ARGUMENT 2

// Une chaîne reçue n'est pas de l'UTF-8.
#define NUI_ERROR_INVALID_UTF8 3

// L'objet est détruit, ou n'a jamais existé.
#define NUI_ERROR_INVALID_HANDLE 4

// L'objet existe mais n'est pas du type attendu.
#define NUI_ERROR_WRONG_TYPE 5

// Appel depuis un autre thread que celui de l'interface.
#define NUI_ERROR_WRONG_THREAD 6

// Aucune application n'est créée.
#define NUI_ERROR_NOT_INITIALIZED 7

// Une application existe déjà.
#define NUI_ERROR_ALREADY_INITIALIZED 8

// Demande impossible à ce moment (détruire l'application pendant sa boucle…).
#define NUI_ERROR_INVALID_STATE 9

// Ce système ne fournit pas la fonction ; voir `nui_application_support`.
#define NUI_ERROR_UNSUPPORTED 10

// Le système a refusé ou échoué.
#define NUI_ERROR_PLATFORM 11

// Défaut de NativeUI, arrêté à la frontière. À signaler.
#define NUI_ERROR_INTERNAL 12

// Occupe tout l'espace.
#define NUI_ALIGN_FILL 0

// À gauche, ou en haut.
#define NUI_ALIGN_START 1

// Au centre.
#define NUI_ALIGN_CENTER 2

// À droite, ou en bas.
#define NUI_ALIGN_END 3

// Aucun : simple survol.
#define NUI_POINTER_BUTTON_NONE 0

// Principal, gauche pour un droitier ; aussi le doigt et le stylet.
#define NUI_POINTER_BUTTON_PRIMARY 1

// Celui du milieu.
#define NUI_POINTER_BUTTON_MIDDLE 2

// Secondaire, droit pour un droitier.
#define NUI_POINTER_BUTTON_SECONDARY 3

// De gauche à droite.
#define NUI_HORIZONTAL 0

// De haut en bas.
#define NUI_VERTICAL 1

// Texte courant.
#define NUI_TEXT_BODY 0

// Grand titre de page.
#define NUI_TEXT_LARGE_TITLE 1

// Titre.
#define NUI_TEXT_TITLE 2

// Intertitre.
#define NUI_TEXT_HEADING 3

// Légende.
#define NUI_TEXT_CAPTION 4

// Chiffres à chasse fixe.
#define NUI_TEXT_NUMERIC 5

// Chasse fixe.
#define NUI_TEXT_MONOSPACE 6

// Très grands chiffres.
#define NUI_TEXT_DISPLAY 7

// Texte secondaire en gras.
#define NUI_TEXT_STRONG 8

// Couleur ordinaire.
#define NUI_TONE_NEUTRAL 0

// Couleur d'accent.
#define NUI_TONE_ACCENT 1

// Réussite.
#define NUI_TONE_SUCCESS 2

// Avertissement.
#define NUI_TONE_WARNING 3

// Erreur.
#define NUI_TONE_ERROR 4

// Texte secondaire.
#define NUI_TONE_DIM 5

// Bouton ordinaire.
#define NUI_BUTTON_STANDARD 0

// Action principale.
#define NUI_BUTTON_ACCENT 1

// Sans fond.
#define NUI_BUTTON_FLAT 2

// Action qui détruit des données.
#define NUI_BUTTON_DESTRUCTIVE 3

// En verre, là où le système en a.
#define NUI_BUTTON_GLASS 4

// Lien.
#define NUI_BUTTON_LINK 5

// Fond léger.
#define NUI_BUTTON_TONAL 6

// Bouton ordinaire.
#define NUI_ROLE_NORMAL 0

// Action recommandée (Entrée).
#define NUI_ROLE_DEFAULT 1

// Action qui perd des données.
#define NUI_ROLE_DESTRUCTIVE 2

// Renonce (Échap).
#define NUI_ROLE_CANCEL 3

// Information.
#define NUI_DIALOG_INFO 0

// Question.
#define NUI_DIALOG_QUESTION 1

// Avertissement.
#define NUI_DIALOG_WARNING 2

// Erreur.
#define NUI_DIALOG_ERROR 3

// Un fichier.
#define NUI_FILE_OPEN 0

// Plusieurs fichiers.
#define NUI_FILE_OPEN_MANY 1

// Un dossier.
#define NUI_FILE_FOLDER 2

// Où enregistrer.
#define NUI_FILE_SAVE 3

// Celui du système.
#define NUI_SCHEME_SYSTEM 0

// Toujours clair.
#define NUI_SCHEME_LIGHT 1

// Toujours sombre.
#define NUI_SCHEME_DARK 2

// Fond opaque.
#define NUI_MATERIAL_SOLID 0

// Verre (Liquid Glass, Acrylic).
#define NUI_MATERIAL_GLASS 1

// Verre très transparent.
#define NUI_MATERIAL_CLEAR_GLASS 2

// Fond d'application (Mica).
#define NUI_MATERIAL_SURFACE 3

// Barre latérale.
#define NUI_MATERIAL_SIDEBAR 4

// Conteneur sans sémantique propre.
#define NUI_ACCESSIBLE_GENERIC 0

// Décoratif.
#define NUI_ACCESSIBLE_PRESENTATION 1

// Groupe.
#define NUI_ACCESSIBLE_GROUP 2

// Bouton.
#define NUI_ACCESSIBLE_BUTTON 3

// Lien.
#define NUI_ACCESSIBLE_LINK 4

// Image.
#define NUI_ACCESSIBLE_IMAGE 5

// Titre de premier niveau.
#define NUI_ACCESSIBLE_HEADING 6

// Liste.
#define NUI_ACCESSIBLE_LIST 7

// Ligne d'une liste.
#define NUI_ACCESSIBLE_LIST_ITEM 8

// Alerte.
#define NUI_ACCESSIBLE_ALERT 9

// Zone d'état.
#define NUI_ACCESSIBLE_STATUS 10

// Quand il a fini sa phrase.
#define NUI_POLITE 0

// Tout de suite.
#define NUI_ASSERTIVE 1

// Système que cette version de l'interface C ne connaît pas.
#define NUI_PLATFORM_UNKNOWN 0

// Linux, GTK 4 et libadwaita.
#define NUI_PLATFORM_LINUX 1

// Windows, WinUI 3.
#define NUI_PLATFORM_WINDOWS 2

// macOS, AppKit.
#define NUI_PLATFORM_MACOS 3

// Android.
#define NUI_PLATFORM_ANDROID 4

// iOS et iPadOS.
#define NUI_PLATFORM_IOS 5

// Sans affichage : `nui_test_application_create`.
#define NUI_PLATFORM_HEADLESS 6

// Absente.
#define NUI_SUPPORT_NONE 0

// Présente, avec une limite.
#define NUI_SUPPORT_PARTIAL 1

// Présente.
#define NUI_SUPPORT_FULL 2

// Dialogues du système.
#define NUI_CAPABILITY_MESSAGE_DIALOGS 0

// Sélecteurs de fichiers.
#define NUI_CAPABILITY_FILE_DIALOGS 1

// Écrire dans le presse-papiers.
#define NUI_CAPABILITY_CLIPBOARD_WRITE 2

// Lire le presse-papiers.
#define NUI_CAPABILITY_CLIPBOARD_READ 3

// Ouvrir une adresse.
#define NUI_CAPABILITY_OPEN_URI 4

// Flou natif derrière une fenêtre ou une surface.
#define NUI_CAPABILITY_NATIVE_BLUR 5

// Notifications.
#define NUI_CAPABILITY_NOTIFICATIONS 6

// Corbeille.
#define NUI_CAPABILITY_TRASH 7

// Montrer un fichier dans le gestionnaire de fichiers.
#define NUI_CAPABILITY_REVEAL_FILE 8

// `nui_widget_bounds`.
#define NUI_CAPABILITY_WIDGET_BOUNDS 9

// `nui_window_save_png`.
#define NUI_CAPABILITY_WINDOW_CAPTURE 10

// Menus contextuels.
#define NUI_CAPABILITY_CONTEXT_MENUS 11

// Déposer des fichiers sur une fenêtre.
#define NUI_CAPABILITY_FILE_DROP 12

// `NUI_EVENT_ACTIVE_CHANGED`.
#define NUI_CAPABILITY_WINDOW_FOCUS 13

// `NUI_EVENT_FOCUS_CHANGED`.
#define NUI_CAPABILITY_WIDGET_FOCUS 14

// Noms et rôles donnés aux lecteurs d'écran.
#define NUI_CAPABILITY_ACCESSIBILITY 15

// `nui_application_announce`.
#define NUI_CAPABILITY_ANNOUNCEMENTS 16

// `NUI_EVENT_SUSPENDED` et `NUI_EVENT_RESUMED`.
#define NUI_CAPABILITY_SUSPEND_RESUME 17

// Texte ordinaire.
#define NUI_LINE_EDIT_TEXT 0

// Mot de passe, masqué.
#define NUI_LINE_EDIT_PASSWORD 1

// Recherche.
#define NUI_LINE_EDIT_SEARCH 2

// Liste déroulante.
#define NUI_CHOICE_COMBO 0

// Segments, tous visibles.
#define NUI_CHOICE_SEGMENTED 1

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

// Version de l'ABI de la bibliothèque chargée : majeure × 65536 + mineure. À
// comparer à `NUI_ABI_VERSION_MAJOR` et `NUI_ABI_VERSION_MINOR` de l'en-tête :
// même majeure, et mineure au moins égale (en version 0 : exactement égale).
uint32_t nui_abi_version(void);

// Version de NativeUI, « 1.0.0 ». Ne pas libérer.
const char *nui_version(void);

// Crée l'application avec l'interface du système. À faire avant tout le
// reste, sur le thread qui fera tourner la boucle : le thread principal,
// obligatoirement sous macOS. `app_id` : « org.exemple.bonjour ».
//
// Une seule application par processus. NULL si l'interface est indisponible
// (aucun affichage : `NUI_ERROR_PLATFORM`).
NuiApplication *nui_application_create(const char *app_id);

// Fait tourner la boucle d'événements. Rend la main après
// `nui_application_quit`, ou à la fermeture de la dernière fenêtre.
//
// **Sur Android et iOS**, le système tient déjà la boucle : la fonction rend
// la main tout de suite et l'interface continue de vivre. Ce dont se servent
// les rappels doit donc survivre à la fonction qui a appelé celle-ci. Voir
// `nui_application_is_running`.
//
// **Une seule fois** par application : ensuite, il ne reste qu'à la détruire.
// Seule une application sans affichage (`nui_test_application_create`) se
// relance ; pour une autre, `NUI_ERROR_INVALID_STATE`.
NuiStatus nui_application_run(NuiApplication *app);

// La boucle tourne-t-elle ? Sur Android et iOS, oui aussi **après** le retour
// de `nui_application_run`, et jusqu'à la fin de l'activité ou du processus.
// Détruire l'application est alors sans effet : elle part avec eux.
NuiStatus nui_application_is_running(NuiApplication *app, NuiBool *result);

// Demande l'arrêt de la boucle. Les objets restent jusqu'à la destruction de
// l'application, mais ne montrent plus rien. Sur Android, ferme l'activité ;
// sans effet sur iOS, où une application ne se ferme pas elle-même.
NuiStatus nui_application_quit(NuiApplication *app);

// Arrêter la boucle à la fermeture de la dernière fenêtre ? Oui par défaut.
NuiStatus nui_application_set_quit_on_last_window(NuiApplication *app, NuiBool quit);

// Suit le thème du système, ou en impose un.
NuiStatus nui_application_set_color_scheme(NuiApplication *app, NuiColorScheme scheme);

// Couleur d'accent de l'application ; NULL : celle du système.
NuiStatus nui_application_set_accent_color(NuiApplication *app, const NuiColor *accent);

// L'interface est-elle sombre en ce moment ?
NuiStatus nui_application_is_dark(NuiApplication *app, NuiBool *result);

// Langue du système, « fr-FR ». À libérer par `nui_string_free`.
char *nui_application_locale(NuiApplication *app);

// Ajoute une feuille de style `.nuis`, ou remplace celle du même nom. Une
// erreur de syntaxe laisse l'ancienne en place.
NuiStatus nui_application_set_style_sheet(NuiApplication *app,
                                          const char *name,
                                          const char *source);

// Retire une feuille de style.
NuiStatus nui_application_remove_style_sheet(NuiApplication *app, const char *name);

// Fait lire un texte par le lecteur d'écran.
NuiStatus nui_application_announce(NuiApplication *app, const char *message, NuiPoliteness when);

// L'appel vient-il du thread de l'interface ? 0 sans application. Depuis
// n'importe quel thread.
NuiBool nui_is_ui_thread(void);

// Système sur lequel tourne l'application.
NuiStatus nui_application_platform(NuiApplication *app, NuiPlatform *result);

// Bibliothèque graphique du système, « GTK 4.14 / libadwaita 1.5 ». À libérer
// par `nui_string_free`.
char *nui_application_toolkit(NuiApplication *app);

// Ce système fournit-il cette fonctionnalité ?
NuiStatus nui_application_support(NuiApplication *app, NuiCapability feature, NuiSupport *result);

// Crée un minuteur arrêté, qui émettra `NUI_EVENT_TIMEOUT` toutes les
// `interval_ms` millisecondes. L'arrêter dans son rappel en fait un minuteur
// à un seul battement.
NuiTimer *nui_timer_create(uint32_t interval_ms);

// Démarre, ou repart de zéro.
NuiStatus nui_timer_start(NuiTimer *timer);

// Arrête.
NuiStatus nui_timer_stop(NuiTimer *timer);

// Change le délai ; un minuteur en marche repart de zéro.
NuiStatus nui_timer_set_interval(NuiTimer *timer, uint32_t interval_ms);

// Crée une surface vide. Elle émet `NUI_EVENT_RESIZED`, les événements
// `NUI_EVENT_POINTER_…`, `NUI_EVENT_SCROLLED`, `NUI_EVENT_KEY_PRESSED`,
// `NUI_EVENT_TEXT_INPUT` et `NUI_EVENT_APPEARANCE_CHANGED`.
//
// Lui donner un rôle et un nom accessibles : un lecteur d'écran ne voit pas un
// dessin.
NuiCanvas *nui_canvas_create(void);

// Remplace ce que montre la surface par une copie de `drawing`. À refaire
// quand la taille ou le contenu change. Un tracé que rien n'a peint est ignoré.
NuiStatus nui_canvas_set_drawing(NuiCanvas *canvas, NuiDrawing *drawing);

// Taille actuelle, en pixels logiques ; 0 tant que la surface n'est pas à
// l'écran.
NuiStatus nui_canvas_size(NuiCanvas *canvas, int32_t *width, int32_t *height);

// Crée un dessin vide, à donner à `nui_canvas_set_drawing`. Il peut resservir :
// voir `nui_drawing_clear`.
//
// Un tracé se compose (`move_to`, `line_to`, `rect`, `circle`…), puis
// `nui_drawing_paint` le peint et en commence un autre. Coordonnées en pixels
// logiques, depuis le coin haut gauche.
NuiDrawing *nui_drawing_create(void);

// Oublie tout : le dessin est de nouveau vide.
NuiStatus nui_drawing_clear(NuiDrawing *drawing);

// Commence une ligne au point donné.
NuiStatus nui_drawing_move_to(NuiDrawing *drawing, double x, double y);

// Droite jusqu'au point donné.
NuiStatus nui_drawing_line_to(NuiDrawing *drawing, double x, double y);

// Courbe de Bézier jusqu'à `(x, y)`, par deux points de contrôle.
NuiStatus nui_drawing_cubic_to(NuiDrawing *drawing,
                               double x1,
                               double y1,
                               double x2,
                               double y2,
                               double x,
                               double y);

// Arc de cercle, relié par une droite à ce qui précède. Angles en radians : 0
// à droite, dans le sens des aiguilles d'une montre.
NuiStatus nui_drawing_arc(NuiDrawing *drawing,
                          double center_x,
                          double center_y,
                          double radius,
                          double start,
                          double sweep);

// Relie le dernier point au premier.
NuiStatus nui_drawing_close_path(NuiDrawing *drawing);

// Ajoute un rectangle au tracé ; `radius` : rayon des coins, 0 pour des
// angles droits.
NuiStatus nui_drawing_rect(NuiDrawing *drawing,
                           double x,
                           double y,
                           double width,
                           double height,
                           double radius);

// Ajoute un cercle au tracé.
NuiStatus nui_drawing_circle(NuiDrawing *drawing, double center_x, double center_y, double radius);

// Peint le tracé, puis en commence un autre. `fill` : couleur de l'intérieur ;
// `stroke` : couleur du trait, épais de `stroke_width` ; NULL : sans.
NuiStatus nui_drawing_paint(NuiDrawing *drawing,
                            const NuiColor *fill,
                            const NuiColor *stroke,
                            double stroke_width);

// Écrit une ligne dans la police de l'interface. `horizontal` et `vertical` :
// ce que `(x, y)` désigne dans le texte, son début, son milieu ou sa fin. Un
// texte n'interrompt pas le tracé en cours.
NuiStatus nui_drawing_text(NuiDrawing *drawing,
                           double x,
                           double y,
                           const char *content,
                           double size,
                           NuiBool bold,
                           const NuiColor *foreground,
                           NuiAlign horizontal,
                           NuiAlign vertical);

// Limite la suite du dessin à un rectangle, jusqu'à `nui_drawing_pop_clip`.
NuiStatus nui_drawing_push_clip(NuiDrawing *drawing,
                                double x,
                                double y,
                                double width,
                                double height);

// Lève la dernière limite.
NuiStatus nui_drawing_pop_clip(NuiDrawing *drawing);

// Fait comme si la disposition donnait cette taille à la surface.
NuiStatus nui_test_canvas_resize(NuiCanvas *canvas, int32_t width, int32_t height);

// Souris : `kind` est l'un des `NUI_EVENT_POINTER_…`. Bouton principal, un
// clic.
NuiStatus nui_test_canvas_pointer(NuiCanvas *canvas, NuiEventType kind, double x, double y);

// Touche, écrite comme un raccourci : « Left », « Primary+S ».
NuiStatus nui_test_canvas_key(NuiCanvas *canvas, const char *key);

// Ce que montre la surface, une opération par ligne : le même dessin donne le
// même texte dans tous les langages.
char *nui_test_canvas_drawing(NuiCanvas *canvas);

// Appelle `callback` à chaque événement `kind` de `object`. Plusieurs
// abonnements au même événement sont appelés dans l'ordre.
//
// L'abonnement dure autant que l'objet. Le handle rendu permet de l'arrêter
// avant (`nui_connection_disconnect`) ; il peut être ignoré. Un changement fait
// par le programme n'émet rien, sauf la sélection des onglets et la page
// d'une fenêtre.
//
// NULL en cas d'erreur, par exemple si l'objet n'émet pas cet événement.
NuiConnection *nui_object_connect(NuiObject *object,
                                  NuiEventType kind,
                                  NuiCallback callback,
                                  void *user_data,
                                  NuiDestroy destroy);

// Arrête un abonnement, même pendant son propre rappel. Équivaut à
// `nui_object_destroy`.
NuiStatus nui_connection_disconnect(NuiConnection *connection);

// Fait appeler `callback` par le thread de l'interface, au prochain tour de
// la boucle. **Seule fonction, avec `nui_object_release`, qui s'appelle depuis
// n'importe quel thread** pour agir sur l'interface. Les appels gardent leur
// ordre.
//
// Un appel encore en attente quand l'application est détruite n'a pas lieu ;
// ses données sont libérées.
NuiStatus nui_application_post(NuiCallback callback, void *user_data, NuiDestroy destroy);

// Retire un widget de son parent sans le détruire. Sans effet s'il n'en a pas.
NuiStatus nui_widget_remove_from_parent(NuiWidget *widget);

// Crée une disposition verticale ou horizontale.
NuiLayout *nui_layout_create(NuiOrientation direction);

// Crée une disposition qui passe à la ligne : autant de colonnes d'au moins
// `item_width` pixels que la largeur en permet.
NuiLayout *nui_layout_create_flow(int32_t item_width);

// Crée une superposition : le premier widget est au fond.
NuiLayout *nui_layout_create_overlay(void);

// Ajoute un widget à la fin. S'il est déjà ailleurs, il en est retiré.
NuiStatus nui_layout_add(NuiLayout *layout, NuiWidget *child);

// Insère un widget avant la position `index` ; au-delà de la fin : à la fin.
NuiStatus nui_layout_insert(NuiLayout *layout, size_t index, NuiWidget *child);

// Ajoute un espace extensible. Dispositions verticales et horizontales.
NuiStatus nui_layout_add_stretch(NuiLayout *layout);

// Ajoute un espace fixe, en pixels. Dispositions verticales et horizontales.
NuiStatus nui_layout_add_spacing(NuiLayout *layout, int32_t pixels);

// Espace entre les widgets, en pixels. Sans objet pour une superposition.
NuiStatus nui_layout_set_spacing(NuiLayout *layout, int32_t pixels);

// Donne la même taille à tous les widgets. Dispositions verticales et
// horizontales.
NuiStatus nui_layout_set_homogeneous(NuiLayout *layout, NuiBool homogeneous);

// Nombre de widgets, espaces compris.
NuiStatus nui_layout_count(NuiLayout *layout, size_t *result);

// Détruit tous les widgets de la disposition.
NuiStatus nui_layout_clear(NuiLayout *layout);

// Crée une grille.
NuiGrid *nui_grid_create(void);

// Place un widget sur une ou plusieurs cases, comptées depuis 0. Pour en
// déplacer un, l'appeler de nouveau.
NuiStatus nui_grid_set(NuiGrid *grid,
                       NuiWidget *child,
                       int32_t row,
                       int32_t column,
                       int32_t row_span,
                       int32_t column_span);

// Espace entre les lignes et entre les colonnes, en pixels.
NuiStatus nui_grid_set_spacing(NuiGrid *grid, int32_t rows, int32_t columns);

// Détruit tous les widgets de la grille.
NuiStatus nui_grid_clear(NuiGrid *grid);

// Crée une carte.
NuiCard *nui_card_create(void);

// Place le contenu, à la place du précédent.
NuiStatus nui_card_set_child(NuiCard *card, NuiWidget *child);

// Marge intérieure, en pixels.
NuiStatus nui_card_set_padding(NuiCard *card, int32_t pixels);

// Crée une zone défilante.
NuiScrollArea *nui_scroll_area_create(void);

// Place le contenu, à la place du précédent.
NuiStatus nui_scroll_area_set_child(NuiScrollArea *area, NuiWidget *child);

// Fait défiler jusqu'à `offset` pixels du haut.
NuiStatus nui_scroll_area_scroll_to(NuiScrollArea *area, double offset);

// Suit la fin du contenu quand il grandit (journal).
NuiStatus nui_scroll_area_set_follow_end(NuiScrollArea *area, NuiBool follow);

// Crée une section dépliée.
NuiExpander *nui_expander_create(const char *title);

// Place le contenu, à la place du précédent.
NuiStatus nui_expander_set_child(NuiExpander *expander, NuiWidget *child);

// Déplie ou replie.
NuiStatus nui_expander_set_expanded(NuiExpander *expander, NuiBool expanded);

// La section est-elle dépliée ?
NuiStatus nui_expander_is_expanded(NuiExpander *expander, NuiBool *result);

// Crée une pile de pages.
NuiStack *nui_stack_create(void);

// Ajoute une page à la fin ; la première s'affiche.
NuiStatus nui_stack_add(NuiStack *stack, NuiWidget *page);

// Affiche une page.
NuiStatus nui_stack_set_current(NuiStack *stack, size_t index);

// Position de la page affichée, `NUI_NO_INDEX` si la pile est vide.
NuiStatus nui_stack_current(NuiStack *stack, int64_t *result);

// Crée des onglets.
NuiTabs *nui_tabs_create(void);

// Ajoute un onglet à la fin. Le bouton de fermeture n'enlève rien : il émet
// `NUI_EVENT_TAB_CLOSE_REQUESTED`.
NuiStatus nui_tabs_add(NuiTabs *tabs,
                       NuiWidget *page,
                       const char *title,
                       const char *icon_name,
                       NuiBool closable);

// Retire un onglet ; sa page n'est pas détruite.
NuiStatus nui_tabs_remove(NuiTabs *tabs, size_t index);

// Change le titre d'un onglet.
NuiStatus nui_tabs_set_title(NuiTabs *tabs, size_t index, const char *title);

// Marque un onglet comme modifié, pas encore enregistré.
NuiStatus nui_tabs_set_modified(NuiTabs *tabs, size_t index, NuiBool modified);

// Affiche un onglet.
NuiStatus nui_tabs_set_current(NuiTabs *tabs, size_t index);

// Position de l'onglet affiché, `NUI_NO_INDEX` s'il n'y en a pas.
NuiStatus nui_tabs_current(NuiTabs *tabs, int64_t *result);

// Nombre d'onglets.
NuiStatus nui_tabs_count(NuiTabs *tabs, size_t *result);

// Crée deux volets séparés par une poignée.
NuiSplitter *nui_splitter_create(NuiOrientation direction, NuiWidget *start, NuiWidget *end);

// Taille du volet gardé, en pixels. `keep_end` : c'est le second volet qui
// garde sa taille quand la place change ; sinon le premier.
NuiStatus nui_splitter_set_position(NuiSplitter *splitter, int32_t pixels, NuiBool keep_end);

// Dernière taille connue du volet gardé, -1 si elle est inconnue.
NuiStatus nui_splitter_position(NuiSplitter *splitter, int32_t *result);

// Crée un menu vide. `title` sert dans une barre de menus ou pour un
// sous-menu.
//
// Un menu est un modèle : le donner à une fenêtre ou à un widget le copie. Le
// modifier ensuite demande de le donner à nouveau.
NuiMenu *nui_menu_create(const char *title);

// Ajoute une commande. Choisie, elle émet `NUI_EVENT_ACTION` sur la fenêtre ou
// le widget qui porte le menu, avec `id` pour texte.
//
// `icon_name` : nom d'une icône commune (« save »), ou NULL. `shortcut` :
// « Primary+S », « F5 », ou NULL ; `Primary` est Ctrl, ou ⌘ sous macOS.
NuiStatus nui_menu_add_item(NuiMenu *menu,
                            const char *id,
                            const char *title,
                            const char *icon_name,
                            const char *shortcut);

// Ajoute un séparateur.
NuiStatus nui_menu_add_separator(NuiMenu *menu);

// Ajoute une copie de `submenu`.
NuiStatus nui_menu_add_submenu(NuiMenu *menu, NuiMenu *submenu);

// Active ou grise une commande, sous-menus compris.
NuiStatus nui_menu_set_enabled(NuiMenu *menu, const char *id, NuiBool enabled);

// Fait d'une commande une case, cochée ou non. Menus de widgets seulement.
NuiStatus nui_menu_set_checked(NuiMenu *menu, const char *id, NuiBool checked);

// Signale une commande qui détruit des données. Menus de widgets seulement.
NuiStatus nui_menu_set_destructive(NuiMenu *menu, const char *id, NuiBool destructive);

// Lance l'application depuis `main`, sur le thread principal. Sur un
// ordinateur, appelle simplement `function`, puis rend la main. **Sur iOS, ne
// rend jamais la main** : le système appelle `function` quand l'écran est
// prêt, et `user_data` doit rester valable jusque-là.
//
// Sous Android, il n'y a pas de `main` : `NUI_ERROR_INVALID_STATE`. `NUI_MAIN`
// convient partout.
NuiStatus nui_launch(NuiMain function, void *user_data);

// Android : lance l'application dans l'activité. Écrit par `NUI_MAIN` ; à
// appeler soi-même seulement depuis une autre liaison. `env` est le `JNIEnv *`
// du thread principal, `host` l'objet reçu par `ax.ibr.nativeui.Native.start`.
// Rend la main une fois `function` finie. `NUI_ERROR_UNSUPPORTED` ailleurs.
//
// Appelée à chaque création de l'activité : Android garde souvent le processus
// entre deux. L'application précédente est alors déjà détruite.
NuiStatus nui_android_start(void *env, void *host, NuiMain function, void *user_data);

// Détruit un objet et son contenu, tout de suite. Une fenêtre, un dialogue ou
// une bulle se ferme ; un minuteur s'arrête ; un abonnement cesse. Détruire
// l'application ferme tout et libère les données de tous les rappels ; ce
// n'est pas permis pendant `nui_application_run`.
//
// Un objet peut être détruit depuis son propre rappel.
NuiStatus nui_object_destroy(NuiObject *object);

// Le programme n'utilisera plus ce handle. L'objet reste s'il est dans une
// fenêtre ou à l'écran, et disparaîtra avec elle ; sinon il est détruit.
//
// Fait pour les ramasse-miettes : s'appelle **depuis n'importe quel thread**,
// et n'échoue pas si l'objet ou l'application n'existent plus. Sans effet sur
// l'application et les abonnements, qui se terminent autrement.
NuiStatus nui_object_release(NuiObject *object);

// L'objet existe-t-il encore ? 0 aussi depuis un autre thread que celui de
// l'interface.
NuiBool nui_object_is_alive(NuiObject *object);

// Affiche un message du système. `callback` reçoit `NUI_EVENT_RESPONSE`.
//
// `owner` : la fenêtre concernée, ou NULL. De un à trois boutons, du plus
// recommandé au moins recommandé, celui qui renonce en dernier ; `roles` a
// autant d'éléments que `labels`. Le système les range à sa façon.
NuiStatus nui_show_message(NuiWidget *owner,
                           NuiDialogKind kind,
                           const char *title,
                           const char *message,
                           const char *const *labels,
                           const NuiButtonRole *roles,
                           size_t button_count,
                           NuiCallback callback,
                           void *user_data,
                           NuiDestroy destroy);

// Demande un texte. `callback` reçoit `NUI_EVENT_RESPONSE` : `index` vaut 0 si
// l'utilisateur valide, et `text` est sa réponse.
NuiStatus nui_show_text_prompt(NuiWidget *owner,
                               const char *title,
                               const char *message,
                               const char *initial_text,
                               const char *accept_label,
                               const char *cancel_label,
                               NuiCallback callback,
                               void *user_data,
                               NuiDestroy destroy);

// Ouvre le sélecteur de fichiers du système. `callback` reçoit
// `NUI_EVENT_FILES_CHOSEN`.
//
// `directory` : dossier de départ, ou NULL. `file_name` : nom proposé pour
// enregistrer, ou NULL. Sans filtre, tous les fichiers sont proposés.
NuiStatus nui_show_file_dialog(NuiWidget *owner,
                               NuiFileDialogMode mode,
                               const char *title,
                               const char *directory,
                               const char *file_name,
                               const NuiFileFilter *filters,
                               size_t filter_count,
                               NuiCallback callback,
                               void *user_data,
                               NuiDestroy destroy);

// Copie un texte dans le presse-papiers.
NuiStatus nui_application_set_clipboard_text(NuiApplication *app, const char *content);

// Lit le texte du presse-papiers. `callback` reçoit
// `NUI_EVENT_CLIPBOARD_TEXT`.
NuiStatus nui_application_request_clipboard_text(NuiApplication *app,
                                                 NuiCallback callback,
                                                 void *user_data,
                                                 NuiDestroy destroy);

// Ouvre une adresse dans l'application prévue par le système.
NuiStatus nui_application_open_uri(NuiApplication *app, const char *uri);

// Envoie une notification.
NuiStatus nui_application_notify(NuiApplication *app, const char *title, const char *body);

// Met un fichier ou un dossier à la corbeille.
NuiStatus nui_application_move_to_trash(NuiApplication *app, const char *file);

// Montre un fichier dans le gestionnaire de fichiers.
NuiStatus nui_application_reveal_file(NuiApplication *app, const char *file);

// Code de la dernière erreur de ce thread, `NUI_OK` s'il n'y en a pas eu. À
// lire quand une fonction a rendu NULL ; un appel réussi ne l'efface pas.
NuiStatus nui_last_error(void);

// Description de la dernière erreur de ce thread, pour le développeur. Le
// texte reste valable jusqu'à l'erreur suivante du même thread ; ne pas le
// libérer.
const char *nui_last_error_message(void);

// Crée une application sans affichage, avec une vraie boucle d'événements,
// des minuteurs, un presse-papiers et des dialogues simulés. Peut être
// recréée dans le même processus après sa destruction.
NuiApplication *nui_test_application_create(const char *app_id);

// Clic.
NuiStatus nui_test_click(NuiWidget *widget);

// Saisie : le champ contient maintenant `content`.
NuiStatus nui_test_type(NuiWidget *widget, const char *content);

// Touche Entrée.
NuiStatus nui_test_activate(NuiWidget *widget);

// Coche, décoche, déplie ou replie.
NuiStatus nui_test_toggle(NuiWidget *widget, NuiBool checked);

// Règle un curseur ou un champ numérique.
NuiStatus nui_test_set_value(NuiWidget *widget, double value);

// Choisit un élément ; `NUI_NO_INDEX` : aucun.
NuiStatus nui_test_select(NuiWidget *widget, int64_t position);

// Choisit une commande de menu ou de barre, ou un bouton de dialogue.
NuiStatus nui_test_action(NuiWidget *widget, const char *id);

// Ferme une fenêtre, un dialogue, une bulle ou un bandeau.
NuiStatus nui_test_close(NuiWidget *widget);

// Répond au plus ancien message ouvert. Application sans affichage seulement.
NuiStatus nui_test_answer_dialog(int64_t button, const char *content);

// Répond au plus ancien sélecteur de fichiers ouvert. Application sans
// affichage seulement.
NuiStatus nui_test_answer_files(const char *const *paths, size_t count);

// Provoque un défaut interne : `NUI_ERROR_INTERNAL`, sans arrêter le
// programme.
NuiStatus nui_test_panic(void);

// Libère une chaîne rendue par NativeUI (`char *`, jamais `const char *`).
// NULL est accepté. Depuis n'importe quel thread.
void nui_string_free(char *string);

// Montre ou cache le widget.
NuiStatus nui_widget_set_visible(NuiWidget *widget, NuiBool visible);

// Active ou grise le widget.
NuiStatus nui_widget_set_enabled(NuiWidget *widget, NuiBool enabled);

// Bulle d'aide.
NuiStatus nui_widget_set_tooltip(NuiWidget *widget, const char *tooltip);

// Marges extérieures, en pixels.
NuiStatus nui_widget_set_margins(NuiWidget *widget,
                                 int32_t top,
                                 int32_t right,
                                 int32_t bottom,
                                 int32_t left);

// Prend la place libre, en largeur et en hauteur.
NuiStatus nui_widget_set_expand(NuiWidget *widget, NuiBool horizontal, NuiBool vertical);

// Place dans l'espace donné par la disposition.
NuiStatus nui_widget_set_align(NuiWidget *widget, NuiAlign horizontal, NuiAlign vertical);

// Taille minimale, en pixels ; -1 : celle du système.
NuiStatus nui_widget_set_minimum_size(NuiWidget *widget, int32_t width, int32_t height);

// Largeur maximale, en pixels ; -1 : aucune.
NuiStatus nui_widget_set_maximum_width(NuiWidget *widget, int32_t width);

// Opacité, de 0 à 1.
NuiStatus nui_widget_set_opacity(NuiWidget *widget, double opacity);

// Couleur du texte ou de l'icône ; NULL : celle du système.
NuiStatus nui_widget_set_foreground(NuiWidget *widget, const NuiColor *foreground);

// Couleur du fond ; NULL : celle du système.
NuiStatus nui_widget_set_background(NuiWidget *widget, const NuiColor *background);

// Rayon des coins, en pixels.
NuiStatus nui_widget_set_corner_radius(NuiWidget *widget, int32_t pixels);

// Matériau du fond. Le système prend le plus proche de ceux qu'il a.
NuiStatus nui_widget_set_material(NuiWidget *widget, NuiMaterial wanted);

// Nom du widget dans les feuilles de style (`#nom`).
NuiStatus nui_widget_set_name(NuiWidget *widget, const char *name);

// Ajoute ou retire une classe de style (`.classe`).
NuiStatus nui_widget_set_class(NuiWidget *widget, const char *class_name, NuiBool on);

// Style propre à ce widget : « margin: 4; tone: dim ».
NuiStatus nui_widget_set_style(NuiWidget *widget, const char *style);

// Donne le focus clavier au widget.
NuiStatus nui_widget_focus(NuiWidget *widget);

// Le focus clavier est-il dans le widget ou son contenu ?
NuiStatus nui_widget_has_focus(NuiWidget *widget, NuiBool *result);

// Place du widget dans sa fenêtre. `NUI_ERROR_INVALID_STATE` s'il n'est pas
// affiché.
NuiStatus nui_widget_bounds(NuiWidget *widget, NuiRect *result);

// Nom lu par les lecteurs d'écran (bouton à icône seule).
NuiStatus nui_widget_set_accessible_name(NuiWidget *widget, const char *name);

// Description lue après le nom.
NuiStatus nui_widget_set_accessible_description(NuiWidget *widget, const char *description);

// Rôle pour les lecteurs d'écran. À donner avant l'affichage.
NuiStatus nui_widget_set_accessible_role(NuiWidget *widget, NuiAccessibleRole role);

// `label` nomme ce widget pour les lecteurs d'écran.
NuiStatus nui_widget_set_accessible_label(NuiWidget *widget, NuiWidget *label);

// Menu du clic droit ; NULL l'enlève. Le choix émet `NUI_EVENT_ACTION` sur le
// widget. Le menu est copié.
NuiStatus nui_widget_set_context_menu(NuiWidget *widget, NuiMenu *menu);

// Crée un texte.
NuiLabel *nui_label_create(const char *content);

// Change le texte.
NuiStatus nui_label_set_text(NuiLabel *label, const char *content);

// Texte affiché. À libérer par `nui_string_free`.
char *nui_label_text(NuiLabel *label);

// Rôle typographique.
NuiStatus nui_label_set_style(NuiLabel *label, NuiTextStyle style);

// Couleur, selon le sens du texte.
NuiStatus nui_label_set_tone(NuiLabel *label, NuiTone label_tone);

// Autorise le texte à passer à la ligne.
NuiStatus nui_label_set_wrap(NuiLabel *label, NuiBool wrap);

// Coupe le texte par « … » quand la place manque.
NuiStatus nui_label_set_elided(NuiLabel *label, NuiBool elided);

// Crée un bouton. Clic : `NUI_EVENT_CLICKED`.
NuiButton *nui_button_create(const char *content);

// Change le texte. Vide : l'icône seule ; donner alors un nom accessible.
NuiStatus nui_button_set_text(NuiButton *button, const char *content);

// Change l'icône, par son nom commun (« save », « folder-open »).
NuiStatus nui_button_set_icon(NuiButton *button, const char *icon_name);

// Change l'apparence.
NuiStatus nui_button_set_style(NuiButton *button, NuiButtonStyle style);

// État enfoncé.
NuiStatus nui_button_set_checked(NuiButton *button, NuiBool checked);

// Fait ouvrir un menu par le bouton ; NULL l'enlève. Le choix émet
// `NUI_EVENT_ACTION` sur le bouton. Le menu est copié.
NuiStatus nui_button_set_menu(NuiButton *button, NuiMenu *menu);

// Crée un champ d'une ligne. Saisie : `NUI_EVENT_TEXT_CHANGED` ; touche Entrée :
// `NUI_EVENT_ACTIVATED`.
NuiLineEdit *nui_line_edit_create(NuiLineEditKind kind);

// Change le texte.
NuiStatus nui_line_edit_set_text(NuiLineEdit *edit, const char *content);

// Texte saisi. À libérer par `nui_string_free`.
char *nui_line_edit_text(NuiLineEdit *edit);

// Texte montré quand le champ est vide.
NuiStatus nui_line_edit_set_placeholder(NuiLineEdit *edit, const char *content);

// Crée une zone de texte de plusieurs lignes. Saisie :
// `NUI_EVENT_TEXT_CHANGED`. `code` : chasse fixe.
NuiTextEdit *nui_text_edit_create(NuiBool code);

// Change le texte.
NuiStatus nui_text_edit_set_text(NuiTextEdit *edit, const char *content);

// Texte complet. À libérer par `nui_string_free`.
char *nui_text_edit_text(NuiTextEdit *edit);

// Retour à la ligne automatique (oui par défaut).
NuiStatus nui_text_edit_set_wrap(NuiTextEdit *edit, NuiBool wrap);

// Crée une case à cocher : `NUI_EVENT_TOGGLED`.
NuiCheckBox *nui_check_box_create(const char *content, NuiBool checked);

// Change le texte.
NuiStatus nui_check_box_set_text(NuiCheckBox *check_box, const char *content);

// Coche ou décoche.
NuiStatus nui_check_box_set_checked(NuiCheckBox *check_box, NuiBool checked);

// La case est-elle cochée ?
NuiStatus nui_check_box_is_checked(NuiCheckBox *check_box, NuiBool *result);

// Crée un interrupteur : `NUI_EVENT_TOGGLED`.
NuiSwitch *nui_switch_create(NuiBool checked);

// Allume ou éteint.
NuiStatus nui_switch_set_checked(NuiSwitch *switch_, NuiBool checked);

// L'interrupteur est-il allumé ?
NuiStatus nui_switch_is_checked(NuiSwitch *switch_, NuiBool *result);

// Crée un curseur : `NUI_EVENT_VALUE_CHANGED`.
NuiSlider *nui_slider_create(double min, double max, double step);

// Change les bornes et le pas.
NuiStatus nui_slider_set_range(NuiSlider *slider, double min, double max, double step);

// Change la valeur.
NuiStatus nui_slider_set_value(NuiSlider *slider, double value);

// Valeur courante.
NuiStatus nui_slider_value(NuiSlider *slider, double *result);

// Crée un champ numérique : `NUI_EVENT_VALUE_CHANGED`.
NuiNumberField *nui_number_field_create(double min, double max, double step);

// Change les bornes et le pas.
NuiStatus nui_number_field_set_range(NuiNumberField *field, double min, double max, double step);

// Change la valeur.
NuiStatus nui_number_field_set_value(NuiNumberField *field, double value);

// Valeur courante.
NuiStatus nui_number_field_value(NuiNumberField *field, double *result);

// Nombre de décimales affichées.
NuiStatus nui_number_field_set_digits(NuiNumberField *field, uint32_t digits);

// Crée un choix parmi des textes : `NUI_EVENT_SELECTION_CHANGED`. Rien n'est
// choisi au départ.
NuiChoice *nui_choice_create(NuiChoiceKind kind, const char *const *items, size_t count);

// Remplace les textes. Plus rien n'est choisi.
NuiStatus nui_choice_set_items(NuiChoice *choice, const char *const *items, size_t count);

// Choisit un élément ; `NUI_NO_INDEX` : aucun.
NuiStatus nui_choice_set_current(NuiChoice *choice, int64_t position);

// Position du choix, `NUI_NO_INDEX` s'il n'y en a pas.
NuiStatus nui_choice_current(NuiChoice *choice, int64_t *result);

// Crée une liste de lignes : `NUI_EVENT_SELECTION_CHANGED`.
NuiList *nui_list_create(void);

// Insère une ligne ; au-delà de la fin : à la fin. `subtitle` et `icon_name`
// peuvent être NULL.
NuiStatus nui_list_insert(NuiList *list,
                          size_t position,
                          const char *title,
                          const char *subtitle,
                          const char *icon_name);

// Remplace une ligne.
NuiStatus nui_list_set(NuiList *list,
                       size_t position,
                       const char *title,
                       const char *subtitle,
                       const char *icon_name);

// Remplace toutes les lignes par ces titres. Les lignes inchangées gardent leur
// affichage.
NuiStatus nui_list_set_titles(NuiList *list, const char *const *titles, size_t count);

// Retire `count` lignes à partir de `position`.
NuiStatus nui_list_remove(NuiList *list, size_t position, size_t count);

// Nombre de lignes.
NuiStatus nui_list_count(NuiList *list, size_t *result);

// Choisit une ligne ; `NUI_NO_INDEX` : aucune.
NuiStatus nui_list_set_current(NuiList *list, int64_t position);

// Position de la ligne choisie, `NUI_NO_INDEX` s'il n'y en a pas.
NuiStatus nui_list_current(NuiList *list, int64_t *result);

// Crée un choix de date, vide : `NUI_EVENT_DATE_CHANGED`.
NuiDatePicker *nui_date_picker_create(void);

// Change la date (mois de 1 à 12) ; tout à 0 l'efface.
NuiStatus nui_date_picker_set_date(NuiDatePicker *picker, int32_t year, int32_t month, int32_t day);

// Date choisie, à 0 si le champ est vide.
NuiStatus nui_date_picker_date(NuiDatePicker *picker, int32_t *year, int32_t *month, int32_t *day);

// Crée une barre de progression, de 0 à 1.
NuiProgressBar *nui_progress_bar_create(void);

// Avancement, de 0 à 1.
NuiStatus nui_progress_bar_set_value(NuiProgressBar *bar, double value);

// Crée un indicateur d'activité, en marche.
NuiSpinner *nui_spinner_create(void);

// Montre et anime l'indicateur, ou le cache.
NuiStatus nui_spinner_set_active(NuiSpinner *spinner, NuiBool active);

// Crée une icône, par son nom commun. `size` : côté en pixels, 0 pour la taille
// ordinaire.
NuiIcon *nui_icon_create(const char *icon_name, int32_t size);

// Couleur, selon le sens.
NuiStatus nui_icon_set_tone(NuiIcon *icon_widget, NuiTone icon_tone);

// Crée une pastille colorée.
NuiBadge *nui_badge_create(const char *content, NuiTone badge_tone);

// Change le texte et la couleur.
NuiStatus nui_badge_set(NuiBadge *badge, const char *content, NuiTone badge_tone);

// Crée une image vide.
NuiImage *nui_image_create(void);

// Change l'image : quatre octets par pixel (rouge, vert, bleu, opacité), ligne
// par ligne. `length` doit valoir `width * height * 4`. Les pixels sont copiés.
NuiStatus nui_image_set_rgba(NuiImage *image,
                             uint32_t width,
                             uint32_t height,
                             const uint8_t *pixels,
                             size_t length);

// Crée un bandeau. `NUI_EVENT_ACTION` pour son bouton, `NUI_EVENT_CLOSED` quand
// l'utilisateur le ferme.
NuiInfoBar *nui_info_bar_create(const char *title, const char *message, NuiTone bar_tone);

// Change le message.
NuiStatus nui_info_bar_set_text(NuiInfoBar *bar, const char *message);

// Ajoute un bouton d'action, ou le remplace.
NuiStatus nui_info_bar_set_action(NuiInfoBar *bar, const char *id, const char *title);

// Montre ou cache le bouton de fermeture.
NuiStatus nui_info_bar_set_closable(NuiInfoBar *bar, NuiBool closable);

// Crée un trait de séparation.
NuiSeparator *nui_separator_create(void);

// Crée une fenêtre cachée. Elle appartient à l'application et disparaît quand
// elle se ferme : son handle et ceux de son contenu ne valent alors plus rien.
NuiWindow *nui_window_create(const char *title);

// Change le titre.
NuiStatus nui_window_set_title(NuiWindow *window, const char *title);

// Change le sous-titre.
NuiStatus nui_window_set_subtitle(NuiWindow *window, const char *subtitle);

// Taille du contenu, en pixels logiques.
NuiStatus nui_window_resize(NuiWindow *window, int32_t width, int32_t height);

// Taille en dessous de laquelle la fenêtre ne se réduit pas.
NuiStatus nui_window_set_minimum_size(NuiWindow *window, int32_t width, int32_t height);

// Place le contenu de la fenêtre, à la place du précédent. Une fenêtre a soit
// un contenu, soit des pages.
NuiStatus nui_window_set_child(NuiWindow *window, NuiWidget *child);

// Ajoute une page à la navigation de la fenêtre (barre latérale). La première
// s'affiche. Une page reste jusqu'à la fermeture de la fenêtre.
NuiStatus nui_window_add_page(NuiWindow *window,
                              const char *id,
                              const char *title,
                              const char *icon_name,
                              NuiWidget *page);

// Affiche une page.
NuiStatus nui_window_set_current_page(NuiWindow *window, const char *id);

// Identifiant de la page affichée, vide s'il n'y en a pas. À libérer par
// `nui_string_free`.
char *nui_window_current_page(NuiWindow *window);

// Pastille d'une page dans la navigation ; NULL l'enlève.
NuiStatus nui_window_set_page_badge(NuiWindow *window, const char *id, const char *badge);

// Montre ou replie la barre latérale.
NuiStatus nui_window_set_sidebar_visible(NuiWindow *window, NuiBool visible);

// Ajoute un bouton à la barre de la fenêtre, placé selon le système.
// `secondary` : commande annexe, à l'écart de la principale.
NuiStatus nui_window_add_action(NuiWindow *window,
                                const char *id,
                                const char *title,
                                const char *icon_name,
                                NuiBool secondary);

// Active ou grise une commande de la barre et des menus de la fenêtre.
NuiStatus nui_window_set_action_enabled(NuiWindow *window, const char *id, NuiBool enabled);

// Menus de l'application, placés selon le système ; leurs raccourcis sont
// actifs dans toute la fenêtre. Les menus sont copiés.
NuiStatus nui_window_set_menu_bar(NuiWindow *window, NuiMenu *const *menus, size_t count);

// Montre le champ de recherche de la fenêtre, avec ce texte d'invite ; NULL
// le retire.
NuiStatus nui_window_set_search(NuiWindow *window, const char *placeholder);

// Accepte les fichiers déposés : `NUI_EVENT_FILES_DROPPED`.
NuiStatus nui_window_set_accept_files(NuiWindow *window, NuiBool accept);

// Message bref en bas de la fenêtre.
NuiStatus nui_window_toast(NuiWindow *window, const char *message, NuiTone message_tone);

// Avec 1, fermer la fenêtre n'émet que `NUI_EVENT_CLOSE_REQUESTED` : au
// programme de la fermer, après avoir proposé d'enregistrer.
NuiStatus nui_window_set_confirm_close(NuiWindow *window, NuiBool confirm);

// Affiche la fenêtre.
NuiStatus nui_window_show(NuiWindow *window);

// Ferme et détruit la fenêtre, avec son contenu.
NuiStatus nui_window_close(NuiWindow *window);

// Enregistre l'image de la fenêtre affichée.
NuiStatus nui_window_save_png(NuiWindow *window, const char *file);

// Crée un dialogue caché, attaché à la fenêtre de `owner`. Pour un simple
// message, voir `nui_show_message`.
NuiDialog *nui_dialog_create(NuiWidget *owner, const char *title);

// Place le contenu, à la place du précédent.
NuiStatus nui_dialog_set_child(NuiDialog *dialog, NuiWidget *child);

// Ajoute un bouton. Choisi, il émet `NUI_EVENT_ACTION` avec `id` ; le dialogue
// reste ouvert jusqu'à `nui_dialog_close`.
NuiStatus nui_dialog_add_button(NuiDialog *dialog,
                                const char *id,
                                const char *title,
                                NuiButtonRole role);

// Active ou grise un bouton.
NuiStatus nui_dialog_set_button_enabled(NuiDialog *dialog, const char *id, NuiBool enabled);

// Affiche le dialogue. L'utilisateur peut le refermer : `NUI_EVENT_CLOSED`. Il
// est alors masqué, et peut être affiché de nouveau.
NuiStatus nui_dialog_show(NuiDialog *dialog);

// Ferme et détruit le dialogue.
NuiStatus nui_dialog_close(NuiDialog *dialog);

// Crée une bulle cachée, attachée à `anchor`.
NuiPopover *nui_popover_create(NuiWidget *anchor);

// Place le contenu, à la place du précédent.
NuiStatus nui_popover_set_child(NuiPopover *popover, NuiWidget *child);

// Affiche la bulle.
NuiStatus nui_popover_show(NuiPopover *popover);

// Masque la bulle, qui peut resservir.
NuiStatus nui_popover_hide(NuiPopover *popover);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* NATIVEUI_H */
