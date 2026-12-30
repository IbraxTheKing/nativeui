package ax.ibr.nativeui;

/** Souris, doigt ou stylet dans une {@link Canvas}. */
public final class PointerEvent {
    /** Place dans la surface, en pixels logiques. */
    public final double x;
    public final double y;
    public final PointerButton button;
    /** 2 pour un double-clic. */
    public final int clicks;

    PointerEvent(double x, double y, PointerButton button, int clicks) {
        this.x = x;
        this.y = y;
        this.button = button;
        this.clicks = clicks;
    }
}
