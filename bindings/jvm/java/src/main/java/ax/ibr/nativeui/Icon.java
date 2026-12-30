package ax.ibr.nativeui;

/** Icône du système, par son nom commun. */
public final class Icon extends Widget {
    public Icon(String name) {
        this(name, 16);
    }

    public Icon(String name, int size) {
        super(Abi.iconCreate(Convert.text(name), size));
    }

    public void setTone(Tone tone) {
        Abi.iconSetTone(handle, tone.value);
    }

    public Connection onClicked(Runnable function) {
        return connect(Abi.EVENT_CLICKED, e -> function.run());
    }
}
