// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Sorte de champ de saisie. */
public enum LineEditKind {
    /** Texte ordinaire. */
    TEXT(0),
    /** Mot de passe, masqué. */
    PASSWORD(1),
    /** Recherche. */
    SEARCH(2);

    final int value;

    LineEditKind(int value) {
        this.value = value;
    }
}
