package ax.ibr.nativeui;

import android.content.res.ColorStateList;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.drawable.Drawable;
import java.nio.ByteBuffer;
import java.util.HashMap;
import java.util.Map;

/** Icône standard de NativeUI, à partir du tracé embarqué côté Rust. */
final class IconDrawable extends Drawable {
    private static final Map<String, Path> SHAPES = new HashMap<>();
    private static final float BOX = 256;

    private final Path path;
    private final int size;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private ColorStateList color;

    IconDrawable(String name, int size, ColorStateList color) {
        this.path = SHAPES.computeIfAbsent(name, n -> {
            byte[] shape = Native.icon(n);
            return shape == null ? new Path() : DrawOps.path(ByteBuffer.wrap(shape));
        });
        this.size = size;
        this.color = color;
        setBounds(0, 0, size, size);
        onStateChange(getState());
    }

    static IconDrawable of(Theme theme, String name, double dp, int color) {
        return new IconDrawable(name, theme.px(dp), theme.enabled(color));
    }

    @Override
    public void draw(Canvas c) {
        c.save();
        c.translate(getBounds().left, getBounds().top);
        c.scale(getBounds().width() / BOX, getBounds().height() / BOX);
        c.drawPath(path, paint);
        c.restore();
    }

    @Override
    public void setTintList(ColorStateList tint) {
        if (tint != null) {
            color = tint;
            onStateChange(getState());
            invalidateSelf();
        }
    }

    @Override
    protected boolean onStateChange(int[] state) {
        int c = color.getColorForState(state, color.getDefaultColor());
        boolean changed = c != paint.getColor();
        paint.setColor(c);
        return changed;
    }

    @Override
    public boolean isStateful() {
        return color.isStateful();
    }

    @Override
    public int getIntrinsicWidth() {
        return size;
    }

    @Override
    public int getIntrinsicHeight() {
        return size;
    }

    @Override
    public void setAlpha(int alpha) {
        paint.setAlpha(alpha);
    }

    @Override
    public void setColorFilter(ColorFilter f) {
        paint.setColorFilter(f);
    }

    @Override
    @SuppressWarnings("deprecation")
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}
