package ax.ibr.nativeui;

/** Plusieurs widgets : {@link Column}, {@link Row}, {@link Flow} ou {@link Overlay}. */
public abstract class Layout extends Widget {
    Layout(long handle, Widget... children) {
        super(handle);
        for (Widget child : children) add(child);
    }

    /** Espace entre les widgets. */
    public void setSpacing(int pixels) {
        Abi.layoutSetSpacing(handle, pixels);
    }

    /** Même taille pour tous. */
    public void setHomogeneous(boolean homogeneous) {
        Abi.layoutSetHomogeneous(handle, homogeneous);
    }

    /** Un widget placé ailleurs est déplacé. */
    public void add(Widget child) {
        Abi.layoutAdd(handle, child.handle);
    }

    public void insert(int position, Widget child) {
        Abi.layoutInsert(handle, position, child.handle);
    }

    /** Un espace qui prend toute la place libre. */
    public void addStretch() {
        Abi.layoutAddStretch(handle);
    }

    public void addSpacing(int pixels) {
        Abi.layoutAddSpacing(handle, pixels);
    }

    /** Détruit tout son contenu, même ce que Java tient encore. */
    public void clear() {
        Abi.layoutClear(handle);
    }

    /** Nombre de widgets. */
    public int size() {
        return (int) Abi.layoutCount(handle);
    }

    public Connection onClicked(Runnable function) {
        return connect(Abi.EVENT_CLICKED, e -> function.run());
    }
}
