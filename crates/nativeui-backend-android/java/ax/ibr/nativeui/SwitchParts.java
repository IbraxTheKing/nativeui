package ax.ibr.nativeui;

import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.drawable.Drawable;
import android.widget.Switch;

/**
 * Interrupteur de Material 3 : piste de 52 × 32 dp, bordée quand il est
 * éteint, et bouton rond de 16 dp (éteint), 24 (allumé) ou 28 (touché).
 */
final class SwitchParts extends Drawable {
    private final Theme theme;
    private final boolean thumb;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private boolean on, enabled = true, pressed;

    private SwitchParts(Theme theme, boolean thumb) {
        this.theme = theme;
        this.thumb = thumb;
    }

    static void dress(Switch s, Theme theme) {
        s.setShowText(false);
        s.setSplitTrack(false);
        s.setThumbDrawable(new SwitchParts(theme, true));
        s.setTrackDrawable(new SwitchParts(theme, false));
        s.setSwitchMinWidth(theme.px(52));
        s.setSwitchPadding(0);
        s.setBackground(null);
        s.setMinHeight(theme.px(48));
    }

    @Override
    public void draw(Canvas c) {
        RectF r = new RectF(getBounds());
        int off = enabled ? 0xFF : 97;
        if (thumb) {
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(on ? enabled ? theme.onAccent : theme.background : Theme.alpha(enabled ? theme.outline : theme.text, off));
            float d = theme.density * (pressed ? 28 : on ? 24 : 16);
            c.drawCircle(r.centerX(), r.centerY(), d / 2, paint);
            return;
        }
        float round = r.height() / 2;
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(on ? enabled ? theme.accent : Theme.alpha(theme.text, 31) : Theme.alpha(theme.field, off));
        c.drawRoundRect(r, round, round, paint);
        if (!on) {
            float w = 2 * theme.density;
            r.inset(w / 2, w / 2);
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(w);
            paint.setColor(enabled ? theme.outline : Theme.alpha(theme.text, 31));
            c.drawRoundRect(r, round, round, paint);
        }
    }

    @Override
    public boolean isStateful() {
        return true;
    }

    @Override
    protected boolean onStateChange(int[] state) {
        boolean o = false, e = false, p = false;
        for (int s : state) {
            o |= s == android.R.attr.state_checked;
            e |= s == android.R.attr.state_enabled;
            p |= s == android.R.attr.state_pressed;
        }
        boolean changed = o != on || e != enabled || p != pressed;
        on = o;
        enabled = e;
        pressed = p;
        if (changed) {
            invalidateSelf();
        }
        return changed;
    }

    /** Course du bouton : la piste moins deux fois sa largeur et ses marges. */
    @Override
    public boolean getPadding(Rect p) {
        int m = thumb ? 0 : theme.px(4);
        p.set(m, 0, m, 0);
        return !thumb;
    }

    @Override
    public int getIntrinsicWidth() {
        return theme.px(thumb ? 22 : 52);
    }

    @Override
    public int getIntrinsicHeight() {
        return theme.px(32);
    }

    @Override
    public void setAlpha(int alpha) {}

    @Override
    public void setColorFilter(ColorFilter f) {}

    @Override
    @SuppressWarnings("deprecation")
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}
