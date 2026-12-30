// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Rôle lu par les lecteurs d'écran. */
public enum AccessibleRole {
    /** Conteneur sans sémantique propre. */
    GENERIC(0),
    /** Décoratif. */
    PRESENTATION(1),
    /** Groupe. */
    GROUP(2),
    /** Bouton. */
    BUTTON(3),
    /** Lien. */
    LINK(4),
    /** Image. */
    IMAGE(5),
    /** Titre de premier niveau. */
    HEADING(6),
    /** Liste. */
    LIST(7),
    /** Ligne d'une liste. */
    LIST_ITEM(8),
    /** Alerte. */
    ALERT(9),
    /** Zone d'état. */
    STATUS(10);

    final int value;

    AccessibleRole(int value) {
        this.value = value;
    }
}
