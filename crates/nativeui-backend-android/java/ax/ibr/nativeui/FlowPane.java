package ax.ibr.nativeui;

import android.content.Context;
import android.view.View;

/** Grille fluide : autant de colonnes égales que la largeur le permet. */
final class FlowPane extends Pane {
    int spacing;
    /** Largeur minimale d'un élément ; 0 : largeur naturelle du plus large. */
    int itemWidth;

    FlowPane(Context c) {
        super(c);
    }

    private int columns(View[] c, int w) {
        int item = itemWidth;
        for (int i = 0; itemWidth == 0 && i < c.length; i++) {
            item = Math.max(item, w(wanted(c[i], w, FREE, false, false)));
        }
        return Math.max(1, Math.min(c.length, (w + spacing) / Math.max(1, item + spacing)));
    }

    private int run(int w, boolean place) {
        View[] c = shown();
        if (c.length == 0) {
            return 0;
        }
        int n = columns(c, w), cell = (w - spacing * (n - 1)) / n, y = 0;
        for (int i = 0; i < c.length; i += n) {
            int row = 0;
            for (int k = i; k < Math.min(c.length, i + n); k++) {
                row = Math.max(row, h(wanted(c[k], cell, FREE, true, false)));
            }
            for (int k = i; place && k < Math.min(c.length, i + n); k++) {
                place(c[k], (k - i) * (cell + spacing), y, cell, row);
            }
            y += row + spacing;
        }
        return y - spacing;
    }

    @Override
    long natural(int w, int h, boolean fixedW, boolean fixedH) {
        View[] c = shown();
        if (w >= FREE / 2) {
            // Largeur libre : une seule ligne.
            int total = 0;
            for (View v : c) {
                total += Math.max(itemWidth, w(wanted(v, w, FREE, false, false))) + spacing;
            }
            w = Math.max(0, total - spacing);
        }
        return size(w, run(w, false));
    }

    @Override
    void arrange(int w, int h) {
        run(w, true);
    }
}
