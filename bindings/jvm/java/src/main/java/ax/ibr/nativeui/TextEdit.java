package ax.ibr.nativeui;

import java.util.function.Consumer;

/** Zone de texte. */
public final class TextEdit extends Widget {
    public TextEdit() {
        this(false);
    }

    /** `code` : police à chasse fixe. */
    public TextEdit(boolean code) {
        super(Abi.textEditCreate(code));
    }

    public void setText(String text) {
        Abi.textEditSetText(handle, Convert.text(text));
    }

    /** Le texte saisi. */
    public String getText() {
        return Abi.textEditText(handle);
    }

    /** Passe à la ligne. */
    public void setWrap(boolean wrap) {
        Abi.textEditSetWrap(handle, wrap);
    }

    /** L'utilisateur a changé le texte. */
    public Connection onTextChanged(Consumer<String> function) {
        return connect(Abi.EVENT_TEXT_CHANGED, e -> function.accept(e.text()));
    }
}
