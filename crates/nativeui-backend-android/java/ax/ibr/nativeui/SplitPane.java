package ax.ibr.nativeui;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.MotionEvent;
import android.view.View;

/** Deux volets et une poignée, assez large pour le doigt. */
final class SplitPane extends Pane {
    interface Moved {
        void moved(int px);
    }

    final boolean horizontal;
    /** Taille du volet gardé ; négative : sa taille naturelle. */
    int position = -1;
    boolean keepEnd;
    private final Moved moved;
    private final int handle;
    private final Paint line = new Paint();
    private boolean dragging;
    private float grab;

    SplitPane(Context c, Theme theme, boolean horizontal, Moved moved) {
        super(c);
        this.horizontal = horizontal;
        this.moved = moved;
        handle = theme.px(16);
        line.setColor(theme.divider);
        line.setStrokeWidth(theme.px(1));
        setWillNotDraw(false);
    }

    private View pane(boolean end) {
        View v = getChildAt(end ? 1 : 0);
        return v != null && v.getVisibility() != GONE ? v : null;
    }

    private boolean both() {
        return pane(false) != null && pane(true) != null;
    }

    private int kept(int main, int cross) {
        int room = Math.max(0, main - handle);
        if (position >= 0) {
            return Math.min(position, room);
        }
        View v = pane(keepEnd);
        return Math.min(horizontal ? w(wanted(v, room, cross, false, true)) : h(wanted(v, cross, room, true, false)), room / 2);
    }

    @Override
    long natural(int w, int h, boolean fixedW, boolean fixedH) {
        int main = 0, cross = 0;
        for (View v : shown()) {
            long s = wanted(v, w, h, !horizontal && fixedW, horizontal && fixedH);
            main += horizontal ? w(s) : h(s);
            cross = Math.max(cross, horizontal ? h(s) : w(s));
        }
        main += both() ? handle : 0;
        return horizontal ? size(main, cross) : size(cross, main);
    }

    @Override
    void arrange(int w, int h) {
        if (!both()) {
            for (View v : shown()) {
                place(v, 0, 0, w, h);
            }
            return;
        }
        int main = horizontal ? w : h, kept = kept(main, horizontal ? h : w);
        int first = keepEnd ? main - handle - kept : kept;
        if (horizontal) {
            place(pane(false), 0, 0, first, h);
            place(pane(true), first + handle, 0, w - first - handle, h);
        } else {
            place(pane(false), 0, 0, w, first);
            place(pane(true), 0, first + handle, w, h - first - handle);
        }
    }

    /** Milieu de la poignée, dans le sens de lecture. */
    private float middle() {
        int main = horizontal ? getWidth() : getHeight(), kept = kept(main, horizontal ? getHeight() : getWidth());
        return (keepEnd ? main - handle - kept : kept) + handle / 2f;
    }

    private float along(MotionEvent e) {
        return !horizontal ? e.getY() : getLayoutDirection() == LAYOUT_DIRECTION_RTL ? getWidth() - e.getX() : e.getX();
    }

    @Override
    protected void onDraw(Canvas c) {
        if (both()) {
            float m = middle();
            if (horizontal) {
                float x = getLayoutDirection() == LAYOUT_DIRECTION_RTL ? getWidth() - m : m;
                c.drawLine(x, 0, x, getHeight(), line);
            } else {
                c.drawLine(0, m, getWidth(), m, line);
            }
        }
    }

    @Override
    public boolean onInterceptTouchEvent(MotionEvent e) {
        return e.getActionMasked() == MotionEvent.ACTION_DOWN && hit(e);
    }

    private boolean hit(MotionEvent e) {
        return both() && Math.abs(along(e) - middle()) <= handle;
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                dragging = hit(e);
                grab = along(e) - middle();
                if (dragging) {
                    getParent().requestDisallowInterceptTouchEvent(true);
                }
                return dragging;
            case MotionEvent.ACTION_MOVE:
                if (dragging) {
                    int main = horizontal ? getWidth() : getHeight();
                    float first = along(e) - grab - handle / 2f;
                    position = Math.round(Math.max(0, Math.min(main - handle, keepEnd ? main - handle - first : first)));
                    requestLayout();
                    invalidate();
                    moved.moved(position);
                }
                return dragging;
            default:
                dragging = false;
                return true;
        }
    }
}
