package ax.ibr.nativeui;

import android.graphics.Canvas;
import android.graphics.DashPathEffect;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Shader;
import android.graphics.Typeface;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * Opérations de dessin d'un {@code Canvas}, décodées une fois puis rejouées à
 * chaque image. Format écrit par {@code protocol::draw_ops}.
 */
final class DrawOps {
    /** Police du canvas, partagée par les opérations de texte. */
    interface Fonts {
        Paint text(boolean bold, boolean italic);

        float ascent();
    }

    private interface Op {
        void draw(Canvas c, Fonts fonts);
    }

    private final List<Op> ops = new ArrayList<>();

    static DrawOps decode(byte[] blob) {
        DrawOps d = new DrawOps();
        ByteBuffer b = ByteBuffer.wrap(blob);
        while (b.hasRemaining()) {
            d.ops.add(op(b));
        }
        return d;
    }

    void draw(Canvas c, Fonts fonts) {
        int saved = c.save();
        for (Op o : ops) {
            o.draw(c, fonts);
        }
        // Un `PushClip` sans son `PopClip` ne déborde pas sur la suite.
        c.restoreToCount(saved);
    }

    private static Op op(ByteBuffer b) {
        switch (b.get()) {
            case 1: {
                float x = b.getFloat(), y = b.getFloat(), w = b.getFloat(), h = b.getFloat();
                Paint p = new Paint();
                p.setColor(b.getInt());
                return (c, f) -> c.drawRect(x, y, x + w, y + h, p);
            }
            case 2: {
                float x = b.getFloat(), y = b.getFloat();
                int color = b.getInt();
                byte flags = b.get();
                String text = string(b);
                return (c, f) -> {
                    Paint p = f.text((flags & 1) != 0, (flags & 2) != 0);
                    p.setColor(color);
                    c.drawText(text, x, y + f.ascent(), p);
                };
            }
            case 3: {
                Path path = path(b);
                Paint fill = b.get() != 0 ? paint(b) : null;
                Paint stroke = null;
                if (b.get() != 0) {
                    float width = b.getFloat();
                    stroke = paint(b);
                    stroke.setStyle(Paint.Style.STROKE);
                    stroke.setStrokeWidth(width);
                    stroke.setStrokeCap(new Paint.Cap[] {Paint.Cap.BUTT, Paint.Cap.ROUND, Paint.Cap.SQUARE}[b.get()]);
                    stroke.setStrokeJoin(new Paint.Join[] {Paint.Join.MITER, Paint.Join.ROUND, Paint.Join.BEVEL}[b.get()]);
                    float[] dash = new float[b.getInt()];
                    for (int i = 0; i < dash.length; i++) {
                        dash[i] = b.getFloat();
                    }
                    if (dash.length > 0) {
                        // Android veut un nombre pair d'intervalles.
                        float[] even = dash.length % 2 == 0 ? dash : new float[dash.length * 2];
                        for (int i = 0; i < even.length; i++) {
                            even[i] = dash[i % dash.length];
                        }
                        stroke.setPathEffect(new DashPathEffect(even, 0));
                    }
                }
                Paint line = stroke;
                return (c, f) -> {
                    if (fill != null) {
                        c.drawPath(path, fill);
                    }
                    if (line != null) {
                        c.drawPath(path, line);
                    }
                };
            }
            case 4: {
                float x = b.getFloat(), y = b.getFloat();
                Paint p = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.SUBPIXEL_TEXT_FLAG);
                p.setTextSize(b.getFloat());
                p.setColor(b.getInt());
                p.setTypeface(new Typeface[] {Typeface.DEFAULT, Typeface.create("sans-serif-medium", Typeface.NORMAL), Typeface.DEFAULT_BOLD}[b.get()]);
                p.setTextAlign(new Paint.Align[] {Paint.Align.LEFT, Paint.Align.CENTER, Paint.Align.RIGHT}[b.get()]);
                byte baseline = b.get();
                if (b.get() != 0) {
                    p.setFontFeatureSettings("tnum");
                }
                String text = string(b);
                Paint.FontMetrics m = p.getFontMetrics();
                float shift = baseline == 0 ? -m.ascent : baseline == 1 ? -(m.ascent + m.descent) / 2 : -m.descent;
                return (c, f) -> c.drawText(text, x, y + shift, p);
            }
            case 5: {
                float x = b.getFloat(), y = b.getFloat(), w = b.getFloat(), h = b.getFloat();
                return (c, f) -> {
                    c.save();
                    c.clipRect(x, y, x + w, y + h);
                };
            }
            case 6:
                return (c, f) -> {
                    if (c.getSaveCount() > 1) {
                        c.restore();
                    }
                };
            default:
                throw new IllegalArgumentException("opération de dessin inconnue");
        }
    }

    private static String string(ByteBuffer b) {
        byte[] s = new byte[b.getInt()];
        b.get(s);
        return new String(s, StandardCharsets.UTF_8);
    }

    static Path path(ByteBuffer b) {
        Path p = new Path();
        for (int n = b.getInt(); n > 0; n--) {
            switch (b.get()) {
                case 0: p.moveTo(b.getFloat(), b.getFloat()); break;
                case 1: p.lineTo(b.getFloat(), b.getFloat()); break;
                case 2: p.cubicTo(b.getFloat(), b.getFloat(), b.getFloat(), b.getFloat(), b.getFloat(), b.getFloat()); break;
                default: p.close(); break;
            }
        }
        return p;
    }

    private static Paint paint(ByteBuffer b) {
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        if (b.get() == 0) {
            p.setColor(b.getInt());
            return p;
        }
        float x0 = b.getFloat(), y0 = b.getFloat(), x1 = b.getFloat(), y1 = b.getFloat();
        int n = b.getInt();
        float[] at = new float[Math.max(2, n)];
        int[] colors = new int[Math.max(2, n)];
        for (int i = 0; i < n; i++) {
            at[i] = b.getFloat();
            colors[i] = b.getInt();
        }
        if (n == 1) {
            // Un dégradé d'une seule couleur est refusé par Android.
            at[1] = 1;
            colors[1] = colors[0];
        }
        p.setShader(new LinearGradient(x0, y0, x1, y1, colors, at, Shader.TileMode.CLAMP));
        return p;
    }
}
