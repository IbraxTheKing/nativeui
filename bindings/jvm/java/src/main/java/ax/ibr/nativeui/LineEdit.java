package ax.ibr.nativeui;

import java.util.function.Consumer;

/** Champ de saisie d'une ligne. */
public final class LineEdit extends Widget {
    public LineEdit() {
        this(LineEditKind.TEXT);
    }

    public LineEdit(LineEditKind kind) {
        super(Abi.lineEditCreate(kind.value));
    }

    public void setText(String text) {
        Abi.lineEditSetText(handle, Convert.text(text));
    }

    /** Le texte saisi. */
    public String getText() {
        return Abi.lineEditText(handle);
    }

    /** Invite affichée quand le champ est vide. */
    public void setPlaceholder(String placeholder) {
        Abi.lineEditSetPlaceholder(handle, Convert.text(placeholder));
    }

    /** L'utilisateur a changé le texte. */
    public Connection onTextChanged(Consumer<String> function) {
        return connect(Abi.EVENT_TEXT_CHANGED, e -> function.accept(e.text()));
    }

    /** Touche Entrée. */
    public Connection onActivated(Runnable function) {
        return connect(Abi.EVENT_ACTIVATED, e -> function.run());
    }
}
