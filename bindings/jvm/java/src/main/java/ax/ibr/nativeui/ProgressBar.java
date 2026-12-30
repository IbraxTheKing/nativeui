package ax.ibr.nativeui;

/** Barre de progression. */
public final class ProgressBar extends Widget {
    public ProgressBar() {
        super(Abi.progressBarCreate());
    }

    /** De 0 à 1. */
    public void setValue(double value) {
        Abi.progressBarSetValue(handle, value);
    }
}
