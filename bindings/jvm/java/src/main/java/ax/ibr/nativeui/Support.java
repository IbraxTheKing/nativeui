// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Niveau de prise en charge. */
public enum Support {
    /** Absente. */
    UNSUPPORTED(0),
    /** Présente, avec une limite. */
    PARTIAL(1),
    /** Présente. */
    FULL(2);

    final int value;

    Support(int value) {
        this.value = value;
    }

    static Support of(int value) {
        for (Support v : values()) {
            if (v.value == value) return v;
        }
        throw new IllegalArgumentException("Support inconnue : " + value);
    }
}
