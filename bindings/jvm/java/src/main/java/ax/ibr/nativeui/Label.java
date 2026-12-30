package ax.ibr.nativeui;

/** Texte. */
public final class Label extends Widget {
    public Label(String text) {
        super(Abi.labelCreate(Convert.text(text)));
    }

    public void setText(String text) {
        Abi.labelSetText(handle, Convert.text(text));
    }

    public String getText() {
        return Abi.labelText(handle);
    }

    /** Rôle typographique. */
    public void setStyle(TextStyle style) {
        Abi.labelSetStyle(handle, style.value);
    }

    public void setTone(Tone tone) {
        Abi.labelSetTone(handle, tone.value);
    }

    /** Passe à la ligne. */
    public void setWrap(boolean wrap) {
        Abi.labelSetWrap(handle, wrap);
    }

    /** Coupe un texte trop long par des points de suspension. */
    public void setElided(boolean elided) {
        Abi.labelSetElided(handle, elided);
    }

    public Connection onClicked(Runnable function) {
        return connect(Abi.EVENT_CLICKED, e -> function.run());
    }
}
