// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Ce qu'un système sait faire ou non. */
public enum Capability {
    /** Dialogues du système. */
    MESSAGE_DIALOGS(0),
    /** Sélecteurs de fichiers. */
    FILE_DIALOGS(1),
    /** Écrire dans le presse-papiers. */
    CLIPBOARD_WRITE(2),
    /** Lire le presse-papiers. */
    CLIPBOARD_READ(3),
    /** Ouvrir une adresse. */
    OPEN_URI(4),
    /** Flou natif derrière une fenêtre ou une surface. */
    NATIVE_BLUR(5),
    /** Notifications. */
    NOTIFICATIONS(6),
    /** Corbeille. */
    TRASH(7),
    /** Montrer un fichier dans le gestionnaire de fichiers. */
    REVEAL_FILE(8),
    /** `nui_widget_bounds`. */
    WIDGET_BOUNDS(9),
    /** `nui_window_save_png`. */
    WINDOW_CAPTURE(10),
    /** Menus contextuels. */
    CONTEXT_MENUS(11),
    /** Déposer des fichiers sur une fenêtre. */
    FILE_DROP(12),
    /** `NUI_EVENT_ACTIVE_CHANGED`. */
    WINDOW_FOCUS(13),
    /** `NUI_EVENT_FOCUS_CHANGED`. */
    WIDGET_FOCUS(14),
    /** Noms et rôles donnés aux lecteurs d'écran. */
    ACCESSIBILITY(15),
    /** `nui_application_announce`. */
    ANNOUNCEMENTS(16),
    /** `NUI_EVENT_SUSPENDED` et `NUI_EVENT_RESUMED`. */
    SUSPEND_RESUME(17);

    final int value;

    Capability(int value) {
        this.value = value;
    }
}
