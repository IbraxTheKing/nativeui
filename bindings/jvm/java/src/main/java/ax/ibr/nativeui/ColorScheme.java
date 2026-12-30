// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Apparence claire ou sombre. */
public enum ColorScheme {
    /** Celui du système. */
    SYSTEM(0),
    /** Toujours clair. */
    LIGHT(1),
    /** Toujours sombre. */
    DARK(2);

    final int value;

    ColorScheme(int value) {
        this.value = value;
    }
}
