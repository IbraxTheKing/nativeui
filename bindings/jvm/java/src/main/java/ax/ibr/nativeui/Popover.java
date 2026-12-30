package ax.ibr.nativeui;

/** Bulle attachée à un widget. */
public final class Popover extends Widget {
    public Popover(Widget anchor, Widget child) {
        super(Abi.popoverCreate(anchor.handle));
        setChild(child);
    }

    /** Remplace le contenu. */
    public void setChild(Widget child) {
        Abi.popoverSetChild(handle, child.handle);
    }

    public void show() {
        Abi.popoverShow(handle);
    }

    public void hide() {
        Abi.popoverHide(handle);
    }

    /** Refermé par l'utilisateur. */
    public Connection onClosed(Runnable function) {
        return connect(Abi.EVENT_CLOSED, e -> function.run());
    }
}
