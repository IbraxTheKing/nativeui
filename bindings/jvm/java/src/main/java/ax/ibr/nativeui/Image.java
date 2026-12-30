package ax.ibr.nativeui;

/** Image. */
public final class Image extends Widget {
    public Image() {
        super(Abi.imageCreate());
    }

    /** Quatre octets par pixel, ligne par ligne, sans marge. Copiés. */
    public void setRgba(int width, int height, byte[] pixels) {
        Abi.imageSetRgba(handle, width, height, pixels);
    }

    public Connection onClicked(Runnable function) {
        return connect(Abi.EVENT_CLICKED, e -> function.run());
    }
}
