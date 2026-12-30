// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Ton d'un texte, d'une icône ou d'un message. */
public enum Tone {
    /** Couleur ordinaire. */
    NEUTRAL(0),
    /** Couleur d'accent. */
    ACCENT(1),
    /** Réussite. */
    SUCCESS(2),
    /** Avertissement. */
    WARNING(3),
    /** Erreur. */
    ERROR(4),
    /** Texte secondaire. */
    DIM(5);

    final int value;

    Tone(int value) {
        this.value = value;
    }
}
