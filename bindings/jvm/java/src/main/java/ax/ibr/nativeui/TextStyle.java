// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Rôle typographique d'un texte. */
public enum TextStyle {
    /** Texte courant. */
    BODY(0),
    /** Grand titre de page. */
    LARGE_TITLE(1),
    /** Titre. */
    TITLE(2),
    /** Intertitre. */
    HEADING(3),
    /** Légende. */
    CAPTION(4),
    /** Chiffres à chasse fixe. */
    NUMERIC(5),
    /** Chasse fixe. */
    MONOSPACE(6),
    /** Très grands chiffres. */
    DISPLAY(7),
    /** Texte secondaire en gras. */
    STRONG(8);

    final int value;

    TextStyle(int value) {
        this.value = value;
    }
}
