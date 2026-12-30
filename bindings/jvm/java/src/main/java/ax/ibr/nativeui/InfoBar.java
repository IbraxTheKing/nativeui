package ax.ibr.nativeui;

/** Bandeau d'information. */
public final class InfoBar extends Widget {
    public InfoBar(String title, String message, Tone tone) {
        super(Abi.infoBarCreate(Convert.text(title), Convert.text(message), tone.value));
    }

    /** Le message. */
    public void setText(String text) {
        Abi.infoBarSetText(handle, Convert.text(text));
    }

    /** Son bouton, qui arrive à {@link #onAction}. */
    public void setAction(String id, String title) {
        Abi.infoBarSetAction(handle, Convert.text(id), Convert.text(title));
    }

    public void setClosable(boolean closable) {
        Abi.infoBarSetClosable(handle, closable);
    }

    /** Refermé par l'utilisateur. */
    public Connection onClosed(Runnable function) {
        return connect(Abi.EVENT_CLOSED, e -> function.run());
    }
}
