// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Bouton de la souris. */
public enum PointerButton {
    /** Aucun : simple survol. */
    NONE(0),
    /** Principal, gauche pour un droitier ; aussi le doigt et le stylet. */
    PRIMARY(1),
    /** Celui du milieu. */
    MIDDLE(2),
    /** Secondaire, droit pour un droitier. */
    SECONDARY(3);

    final int value;

    PointerButton(int value) {
        this.value = value;
    }

    static PointerButton of(int value) {
        for (PointerButton v : values()) {
            if (v.value == value) return v;
        }
        throw new IllegalArgumentException("PointerButton inconnue : " + value);
    }
}
