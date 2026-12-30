package ax.ibr.nativeui;

import org.jspecify.annotations.Nullable;

/**
 * Dessin d'une {@link Canvas}. Un tracé se compose ({@link #rect}, {@link #moveTo}…), puis
 * {@link #paint} le peint et en commence un autre. En pixels logiques, depuis le coin haut gauche.
 */
public final class Drawing extends NativeObject {
    Drawing() {
        super(Abi.drawingCreate());
    }

    void clear() {
        Abi.drawingClear(handle);
    }

    /** Commence une ligne. */
    public Drawing moveTo(double x, double y) {
        Abi.drawingMoveTo(handle, x, y);
        return this;
    }

    public Drawing lineTo(double x, double y) {
        Abi.drawingLineTo(handle, x, y);
        return this;
    }

    /** Courbe de Bézier jusqu'à (x, y), par deux points de contrôle. */
    public Drawing cubicTo(double x1, double y1, double x2, double y2, double x, double y) {
        Abi.drawingCubicTo(handle, x1, y1, x2, y2, x, y);
        return this;
    }

    /** Arc de cercle, relié à ce qui précède. En radians : 0 à droite, sens des aiguilles d'une montre. */
    public Drawing arc(double centerX, double centerY, double radius, double start, double sweep) {
        Abi.drawingArc(handle, centerX, centerY, radius, start, sweep);
        return this;
    }

    /** Relie le dernier point au premier. */
    public Drawing closePath() {
        Abi.drawingClosePath(handle);
        return this;
    }

    /** `radius` : rayon des coins. */
    public Drawing rect(double x, double y, double width, double height, double radius) {
        Abi.drawingRect(handle, x, y, width, height, radius);
        return this;
    }

    public Drawing circle(double centerX, double centerY, double radius) {
        Abi.drawingCircle(handle, centerX, centerY, radius);
        return this;
    }

    /** Remplit le tracé. */
    public Drawing paint(Color fill) {
        return paint(fill, null, 0);
    }

    /** Peint l'intérieur et le trait du tracé ; null : sans. */
    public Drawing paint(@Nullable Color fill, @Nullable Color stroke, double strokeWidth) {
        Abi.drawingPaint(handle, Convert.color(fill), Convert.color(stroke), strokeWidth);
        return this;
    }

    /**
     * Écrit une ligne dans la police de l'interface. `horizontal` et `vertical` : ce que (x, y)
     * désigne dans le texte, son début (START), son milieu (CENTER) ou sa fin (END).
     */
    public Drawing text(double x, double y, String text, double size, boolean bold, Color color, Align horizontal, Align vertical) {
        Abi.drawingText(handle, x, y, Convert.text(text), size, bold, Convert.color(color), horizontal.value, vertical.value);
        return this;
    }

    /** Limite la suite du dessin à un rectangle, jusqu'à {@link #popClip}. */
    public Drawing pushClip(double x, double y, double width, double height) {
        Abi.drawingPushClip(handle, x, y, width, height);
        return this;
    }

    public Drawing popClip() {
        Abi.drawingPopClip(handle);
        return this;
    }
}
