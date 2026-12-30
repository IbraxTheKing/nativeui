// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Placement d'un widget dans la place qu'on lui donne. */
public enum Align {
    /** Occupe tout l'espace. */
    FILL(0),
    /** À gauche, ou en haut. */
    START(1),
    /** Au centre. */
    CENTER(2),
    /** À droite, ou en bas. */
    END(3);

    final int value;

    Align(int value) {
        this.value = value;
    }
}
