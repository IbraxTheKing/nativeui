package ax.ibr.nativeui;

import android.content.Context;
import android.view.View;

/** Enfants superposés, chacun dans toute la place : contenu unique, pile, superposition. */
class LayerPane extends Pane {
    LayerPane(Context c) {
        super(c);
    }

    @Override
    long natural(int w, int h, boolean fixedW, boolean fixedH) {
        int mw = 0, mh = 0;
        for (View v : shown()) {
            long s = wanted(v, w, h, fixedW, fixedH);
            mw = Math.max(mw, w(s));
            mh = Math.max(mh, h(s));
        }
        return size(mw, mh);
    }

    @Override
    void arrange(int w, int h) {
        for (View v : shown()) {
            place(v, 0, 0, w, h);
        }
    }

    /** Remplace le contenu unique. */
    final void setOnly(View v) {
        removeAllViews();
        if (v != null) {
            addView(v);
        }
    }
}
