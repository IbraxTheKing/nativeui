package ax.ibr.nativeui;

/** Indicateur d'activité. */
public final class Spinner extends Widget {
    public Spinner() {
        super(Abi.spinnerCreate());
        setActive(true);
    }

    public void setActive(boolean active) {
        Abi.spinnerSetActive(handle, active);
    }
}
