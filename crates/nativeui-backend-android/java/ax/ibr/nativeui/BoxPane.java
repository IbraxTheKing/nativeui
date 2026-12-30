package ax.ibr.nativeui;

import android.content.Context;
import android.view.View;

/** Boîte horizontale ou verticale. */
class BoxPane extends Pane {
    /** Une destination change de sens entre la barre et le rail. */
    boolean horizontal;
    /** Contenu groupé au milieu, au lieu du début. */
    boolean centered;
    int spacing;
    boolean homogeneous;

    BoxPane(Context c, boolean horizontal) {
        super(c);
        this.horizontal = horizontal;
    }

    private long child(View v, int main, int cross, boolean fixedMain, boolean fixedCross) {
        return horizontal ? wanted(v, main, cross, fixedMain, fixedCross) : wanted(v, cross, main, fixedCross, fixedMain);
    }

    private int main(long size) {
        return horizontal ? w(size) : h(size);
    }

    private int cross(long size) {
        return horizontal ? h(size) : w(size);
    }

    private int[] mains(View[] c, int main, int cross, boolean fixedMain, boolean fixedCross) {
        int room = Math.max(0, main - spacing * Math.max(0, c.length - 1));
        int[] sizes = new int[c.length];
        boolean[] expand = new boolean[c.length];
        int left = room, expanding = 0;
        // Les enfants qui s'étendent se partagent ce que laissent les autres.
        for (int i = 0; i < c.length; i++) {
            expand[i] = expands(c[i], horizontal);
            if (expand[i]) {
                expanding++;
            } else {
                sizes[i] = main(child(c[i], left, cross, false, fixedCross));
                left = main >= FREE / 2 ? left : Math.max(0, left - sizes[i]);
            }
        }
        int[] flexible = new int[expanding];
        for (int i = 0, k = 0; i < c.length; i++) {
            if (expand[i]) {
                flexible[k++] = main(child(c[i], left, cross, false, fixedCross));
            }
        }
        shrink(flexible, left);
        for (int i = 0, k = 0; i < c.length; i++) {
            if (expand[i]) {
                sizes[i] = flexible[k++];
            }
        }
        if (homogeneous && c.length > 0) {
            int each = 0;
            for (int s : sizes) {
                each = Math.max(each, s);
            }
            if (fixedMain && expanding > 0 || (long) each * c.length > room) {
                each = room / c.length;
            }
            java.util.Arrays.fill(sizes, each);
        } else if (fixedMain && expanding > 0) {
            share(sizes, expand, room - sum(sizes));
        }
        return sizes;
    }

    @Override
    long natural(int w, int h, boolean fixedW, boolean fixedH) {
        View[] c = shown();
        int main = horizontal ? w : h, cross = horizontal ? h : w;
        boolean fixedMain = horizontal ? fixedW : fixedH, fixedCross = horizontal ? fixedH : fixedW;
        int[] sizes = mains(c, main, cross, fixedMain, fixedCross);
        int other = 0;
        for (int i = 0; i < c.length; i++) {
            other = Math.max(other, cross(child(c[i], sizes[i], cross, true, false)));
        }
        int total = sum(sizes) + spacing * Math.max(0, c.length - 1);
        return horizontal ? size(total, other) : size(other, total);
    }

    @Override
    void arrange(int w, int h) {
        View[] c = shown();
        int[] sizes = mains(c, horizontal ? w : h, horizontal ? h : w, true, true);
        int at = centered ? Math.max(0, ((horizontal ? w : h) - sum(sizes) - spacing * Math.max(0, c.length - 1)) / 2) : 0;
        for (int i = 0; i < c.length; i++) {
            if (horizontal) {
                place(c[i], at, 0, sizes[i], h);
            } else {
                place(c[i], 0, at, w, sizes[i]);
            }
            at += sizes[i] + spacing;
        }
    }
}
