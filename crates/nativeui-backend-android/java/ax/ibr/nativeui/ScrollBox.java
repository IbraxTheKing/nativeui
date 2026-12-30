package ax.ibr.nativeui;

import android.content.Context;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ScrollView;

/** Zone défilante verticale (celle du système) autour d'un contenu unique. */
final class ScrollBox extends ScrollView {
    interface Viewport {
        void changed(int offset, int height);
    }

    final LayerPane slot;
    boolean followEnd;
    private Viewport viewport;
    private int reportedOffset = -1, reportedHeight = -1;
    private int pending = -1;
    private int contentHeight;

    ScrollBox(Context c) {
        super(c);
        slot = new LayerPane(c);
        // Sans quoi la première touche d'un clavier physique grise toute la page.
        setDefaultFocusHighlightEnabled(false);
        setFillViewport(true);
        Theme.fade(this);
        addView(slot, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
    }

    /** Material 3 Expressive : le contenu s'efface avant la barre flottante. */
    @Override
    protected float getTopFadingEdgeStrength() {
        return 0;
    }

    void report(Viewport v) {
        viewport = v;
        reportedOffset = -1;
        changed();
    }

    /** Le contenu demandé peut ne pas encore être mis en page. */
    void scrollToOffset(int y) {
        if (isLaidOut() && !isLayoutRequested()) {
            scrollTo(0, y);
        } else {
            pending = y;
        }
    }

    private void changed() {
        if (viewport == null || getHeight() == 0 || (getScrollY() == reportedOffset && getHeight() == reportedHeight)) {
            return;
        }
        reportedOffset = getScrollY();
        reportedHeight = getHeight();
        viewport.changed(reportedOffset, reportedHeight);
    }

    @Override
    protected void onScrollChanged(int l, int t, int oldl, int oldt) {
        super.onScrollChanged(l, t, oldl, oldt);
        WindowView w = WindowView.of(this);
        if (w != null) {
            w.headline();
        }
        changed();
    }

    @Override
    protected void onLayout(boolean changed, int l, int t, int r, int b) {
        boolean atEnd = getScrollY() + getHeight() >= contentHeight - 2;
        super.onLayout(changed, l, t, r, b);
        if (pending >= 0) {
            scrollTo(0, pending);
            pending = -1;
        } else if (followEnd && atEnd && slot.getHeight() > contentHeight) {
            scrollTo(0, slot.getHeight());
        }
        contentHeight = slot.getHeight();
        // Après la mise en page : l'application peut modifier l'arbre.
        post(this::changed);
    }

    /** Une liste ou un éditeur imbriqué garde la main sur son défilement. */
    static void ownScrolling(View v) {
        v.setOnTouchListener((view, e) -> {
            if (e.getActionMasked() == android.view.MotionEvent.ACTION_DOWN && (view.canScrollVertically(1) || view.canScrollVertically(-1))) {
                ((ViewGroup) view.getParent()).requestDisallowInterceptTouchEvent(true);
            }
            return false;
        });
    }
}
