// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Ce que choisit un sélecteur de fichiers. */
public enum FileDialogMode {
    /** Un fichier. */
    OPEN(0),
    /** Plusieurs fichiers. */
    OPEN_MANY(1),
    /** Un dossier. */
    FOLDER(2),
    /** Où enregistrer. */
    SAVE(3);

    final int value;

    FileDialogMode(int value) {
        this.value = value;
    }
}
