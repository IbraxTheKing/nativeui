package ax.ibr.nativeui;

/** Carte. */
public final class Card extends Widget {
    public Card(Widget child) {
        super(Abi.cardCreate());
        setChild(child);
    }

    /** Remplace le contenu. */
    public void setChild(Widget child) {
        Abi.cardSetChild(handle, child.handle);
    }

    /** Marge intérieure. */
    public void setPadding(int pixels) {
        Abi.cardSetPadding(handle, pixels);
    }

    public Connection onClicked(Runnable function) {
        return connect(Abi.EVENT_CLICKED, e -> function.run());
    }
}
