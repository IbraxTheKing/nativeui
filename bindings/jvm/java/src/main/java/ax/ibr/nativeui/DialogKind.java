// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Gravité d'un message. */
public enum DialogKind {
    /** Information. */
    INFO(0),
    /** Question. */
    QUESTION(1),
    /** Avertissement. */
    WARNING(2),
    /** Erreur. */
    ERROR(3);

    final int value;

    DialogKind(int value) {
        this.value = value;
    }
}
