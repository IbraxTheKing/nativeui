// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Matériau voulu ; le système donne celui qu'il a. */
public enum Material {
    /** Fond opaque. */
    SOLID(0),
    /** Verre (Liquid Glass, Acrylic). */
    GLASS(1),
    /** Verre très transparent. */
    CLEAR_GLASS(2),
    /** Fond d'application (Mica). */
    SURFACE(3),
    /** Barre latérale. */
    SIDEBAR(4);

    final int value;

    Material(int value) {
        this.value = value;
    }
}
