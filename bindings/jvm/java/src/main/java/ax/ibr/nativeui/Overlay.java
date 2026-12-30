package ax.ibr.nativeui;

/** Des widgets les uns sur les autres. */
public final class Overlay extends Layout {
    public Overlay(Widget... children) {
        super(Abi.layoutCreateOverlay(), children);
    }
}
