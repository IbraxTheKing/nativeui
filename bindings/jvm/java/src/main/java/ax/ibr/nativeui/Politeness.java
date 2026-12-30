// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Une annonce attend, ou interrompt. */
public enum Politeness {
    /** Quand il a fini sa phrase. */
    POLITE(0),
    /** Tout de suite. */
    ASSERTIVE(1);

    final int value;

    Politeness(int value) {
        this.value = value;
    }
}
