// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Apparence d'un bouton. */
public enum ButtonStyle {
    /** Bouton ordinaire. */
    STANDARD(0),
    /** Action principale. */
    ACCENT(1),
    /** Sans fond. */
    FLAT(2),
    /** Action qui détruit des données. */
    DESTRUCTIVE(3),
    /** En verre, là où le système en a. */
    GLASS(4),
    /** Lien. */
    LINK(5),
    /** Fond léger. */
    TONAL(6);

    final int value;

    ButtonStyle(int value) {
        this.value = value;
    }
}
