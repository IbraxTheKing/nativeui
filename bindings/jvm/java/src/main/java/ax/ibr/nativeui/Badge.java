package ax.ibr.nativeui;

/** Pastille. */
public final class Badge extends Widget {
    public Badge(String text, Tone tone) {
        super(Abi.badgeCreate(Convert.text(text), tone.value));
    }

    public void set(String text, Tone tone) {
        Abi.badgeSet(handle, Convert.text(text), tone.value);
    }

    public Connection onClicked(Runnable function) {
        return connect(Abi.EVENT_CLICKED, e -> function.run());
    }
}
