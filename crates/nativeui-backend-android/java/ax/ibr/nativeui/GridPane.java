package ax.ibr.nativeui;

import android.content.Context;
import android.view.View;

/** Grille : lignes et colonnes à la taille de leur contenu. */
final class GridPane extends Pane {
    int rowSpacing, columnSpacing;
    boolean homogeneous;

    GridPane(Context c) {
        super(c);
    }

    /** Une dimension de la grille : tailles, et pistes sans contenu. */
    private static final class Tracks {
        int[] sizes = {};
        boolean[] expand = {};
        boolean[] used = {};
        int gap;

        int gaps() {
            int n = 0;
            for (boolean u : used) {
                n += u ? 1 : 0;
            }
            return gap * Math.max(0, n - 1);
        }

        int total() {
            return sum(sizes) + gaps();
        }

        /** Place occupée par {@code count} pistes à partir de {@code at}. */
        int span(int at, int count) {
            int s = 0, n = 0;
            for (int i = at; i < at + count && i < sizes.length; i++) {
                s += sizes[i];
                n += used[i] ? 1 : 0;
            }
            return s + gap * Math.max(0, n - 1);
        }

        int start(int at) {
            int s = 0;
            for (int i = 0; i < at && i < sizes.length; i++) {
                s += sizes[i] + (used[i] ? gap : 0);
            }
            return s;
        }
    }

    /**
     * @param columns largeurs déjà fixées quand on calcule les lignes
     */
    private Tracks tracks(View[] views, boolean horizontal, int room, boolean fixed, Tracks columns, int cross) {
        int at = horizontal ? 1 : 0, span = horizontal ? 3 : 2;
        int n = 0;
        for (View v : views) {
            int[] c = lp(v).cell;
            n = Math.max(n, c[at] + c[span]);
        }
        Tracks t = new Tracks();
        t.gap = horizontal ? columnSpacing : rowSpacing;
        t.sizes = new int[n];
        t.expand = new boolean[n];
        t.used = new boolean[n];
        // Les cellules simples d'abord ; une cellule étendue ne compte que
        // pour ce qui lui manque.
        for (int pass = 0; pass < 2; pass++) {
            for (View v : views) {
                int[] c = lp(v).cell;
                if ((c[span] > 1) != (pass == 1)) {
                    continue;
                }
                long s = horizontal ? wanted(v, room, cross, false, false) : wanted(v, columns.span(c[1], c[3]), room, true, false);
                int need = horizontal ? w(s) : h(s);
                boolean wide = expands(v, horizontal), some = false;
                for (int i = c[at]; i < c[at] + c[span]; i++) {
                    t.used[i] |= pass == 0 || c[span] == 1;
                    some |= t.expand[i];
                }
                int last = c[at] + c[span] - 1;
                if (pass == 1 && !anyUsed(t.used, c[at], c[span])) {
                    t.used[last] = true;
                }
                if (wide && !some) {
                    t.expand[last] = true;
                }
                t.sizes[last] += Math.max(0, need - t.span(c[at], c[span]));
            }
        }
        int free = Math.max(0, room - t.gaps());
        if (homogeneous && n > 0) {
            int each = 0;
            for (int s : t.sizes) {
                each = Math.max(each, s);
            }
            if (fixed || (long) each * n > free) {
                each = free / n;
            }
            java.util.Arrays.fill(t.sizes, each);
            return t;
        }
        if (room < FREE / 2) {
            shrink(t.sizes, free);
        }
        if (fixed) {
            share(t.sizes, t.expand, free - sum(t.sizes));
        }
        return t;
    }

    private static boolean anyUsed(boolean[] used, int at, int count) {
        for (int i = at; i < at + count; i++) {
            if (used[i]) {
                return true;
            }
        }
        return false;
    }

    @Override
    long natural(int w, int h, boolean fixedW, boolean fixedH) {
        View[] views = shown();
        Tracks columns = tracks(views, true, w, fixedW, null, h);
        Tracks rows = tracks(views, false, h, fixedH, columns, 0);
        return size(columns.total(), rows.total());
    }

    @Override
    void arrange(int w, int h) {
        View[] views = shown();
        Tracks columns = tracks(views, true, w, true, null, h);
        Tracks rows = tracks(views, false, h, true, columns, 0);
        for (View v : views) {
            int[] c = lp(v).cell;
            place(v, columns.start(c[1]), rows.start(c[0]), columns.span(c[1], c[3]), rows.span(c[0], c[2]));
        }
    }
}
