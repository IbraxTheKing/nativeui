// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Forme d'un choix. */
public enum ChoiceKind {
    /** Liste déroulante. */
    COMBO(0),
    /** Segments, tous visibles. */
    SEGMENTED(1);

    final int value;

    ChoiceKind(int value) {
        this.value = value;
    }
}
