// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Rôle d'un bouton de dialogue. */
public enum ButtonRole {
    /** Bouton ordinaire. */
    NORMAL(0),
    /** Action recommandée (Entrée). */
    DEFAULT(1),
    /** Action qui perd des données. */
    DESTRUCTIVE(2),
    /** Renonce (Échap). */
    CANCEL(3);

    final int value;

    ButtonRole(int value) {
        this.value = value;
    }
}
