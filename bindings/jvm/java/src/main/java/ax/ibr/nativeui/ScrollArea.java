package ax.ibr.nativeui;

/** Zone défilante. */
public final class ScrollArea extends Widget {
    public ScrollArea(Widget child) {
        super(Abi.scrollAreaCreate());
        setChild(child);
    }

    /** Remplace le contenu. */
    public void setChild(Widget child) {
        Abi.scrollAreaSetChild(handle, child.handle);
    }

    /** Reste en bas quand le contenu grandit. */
    public void setFollowEnd(boolean followEnd) {
        Abi.scrollAreaSetFollowEnd(handle, followEnd);
    }

    public void scrollTo(double offset) {
        Abi.scrollAreaScrollTo(handle, offset);
    }
}
