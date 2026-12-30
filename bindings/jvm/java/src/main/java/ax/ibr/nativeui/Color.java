package ax.ibr.nativeui;

/** Couleur, chaque valeur de 0 à 255. */
public final class Color {
    public final int red;
    public final int green;
    public final int blue;
    public final int alpha;

    public Color(int red, int green, int blue) {
        this(red, green, blue, 255);
    }

    public Color(int red, int green, int blue, int alpha) {
        if (((red | green | blue | alpha) & ~255) != 0) throw new IllegalArgumentException("couleur hors de 0 à 255");
        this.red = red;
        this.green = green;
        this.blue = blue;
        this.alpha = alpha;
    }
}
