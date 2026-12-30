package ax.ibr.nativeui;

/** Place d'un widget dans sa fenêtre, en pixels logiques. */
public final class Rect {
    public final double x;
    public final double y;
    public final double width;
    public final double height;

    Rect(double[] r) {
        x = r[0];
        y = r[1];
        width = r[2];
        height = r[3];
    }

    @Override
    public String toString() {
        return "Rect(" + x + ", " + y + ", " + width + " × " + height + ")";
    }
}
