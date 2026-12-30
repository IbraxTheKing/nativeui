package ax.ibr.nativeui;

import android.content.Context;
import android.util.LongSparseArray;
import android.view.View;
import android.view.ViewGroup;

/**
 * Conteneur de NativeUI. Reprend les règles des autres backends : un enfant
 * a une taille naturelle, une marge, un alignement, et peut réclamer la place
 * libre ({@code HExpand}/{@code VExpand}) ; un conteneur la réclame si l'un de
 * ses enfants visibles la réclame.
 *
 * <p>La mesure ne calcule que des tailles, gardées en cache par couple de
 * contraintes ; la répartition finale est faite dans {@link #arrange}. Sans
 * cela, chaque niveau d'imbrication doublerait le nombre de mesures.
 */
abstract class Pane extends ViewGroup {
    /** « Autant que tu veux » (contenu d'une zone défilante). */
    static final int FREE = 1 << 28;

    static final class Lp extends ViewGroup.LayoutParams {
        Node node;
        Boolean hexpand, vexpand;
        String halign = "Fill", valign = "Fill";
        int top, right, bottom, left;
        int minWidth, minHeight;
        int maxWidth;
        /** Ligne, colonne, nombre de lignes, nombre de colonnes. */
        int[] cell = {0, 0, 1, 1};

        Lp() {
            super(WRAP_CONTENT, WRAP_CONTENT);
        }

        Lp expand(boolean horizontal, boolean vertical) {
            hexpand = horizontal;
            vexpand = vertical;
            return this;
        }

        Lp margins(int horizontal, int vertical) {
            left = right = horizontal;
            top = bottom = vertical;
            return this;
        }

        Lp align(String horizontal, String vertical) {
            halign = horizontal;
            valign = vertical;
            return this;
        }
    }

    private LongSparseArray<Long> cache = new LongSparseArray<>();

    Pane(Context c) {
        super(c);
    }

    // ── Taille naturelle et répartition, par type de conteneur ──────────

    /**
     * Taille du contenu (sans les marges intérieures) dans la place donnée.
     * {@code fixedW} : la largeur est imposée, pas seulement un maximum.
     */
    abstract long natural(int w, int h, boolean fixedW, boolean fixedH);

    /** Place les enfants dans {@code w × h}, à partir des marges intérieures. */
    abstract void arrange(int w, int h);

    static long size(int w, int h) {
        return ((long) w << 32) | (h & 0xffffffffL);
    }

    static int w(long size) {
        return (int) (size >> 32);
    }

    static int h(long size) {
        return (int) size;
    }

    @Override
    public void requestLayout() {
        // Appelée par le constructeur de View, avant celui-ci.
        if (cache != null) {
            cache.clear();
        }
        super.requestLayout();
    }

    @Override
    protected final void onMeasure(int ws, int hs) {
        long key = ((long) ws << 32) | (hs & 0xffffffffL);
        Long known = cache.get(key);
        if (known == null) {
            int px = getPaddingLeft() + getPaddingRight(), py = getPaddingTop() + getPaddingBottom();
            boolean fw = MeasureSpec.getMode(ws) == MeasureSpec.EXACTLY, fh = MeasureSpec.getMode(hs) == MeasureSpec.EXACTLY;
            int aw = available(ws), ah = available(hs);
            long n = natural(Math.max(0, aw - px), Math.max(0, ah - py), fw, fh);
            int w = Math.max(w(n) + px, getSuggestedMinimumWidth()), h = Math.max(h(n) + py, getSuggestedMinimumHeight());
            known = size(fw ? aw : Math.min(w, aw), fh ? ah : Math.min(h, ah));
            cache.put(key, known);
        }
        setMeasuredDimension(w(known), h(known));
    }

    private static int available(int spec) {
        return MeasureSpec.getMode(spec) == MeasureSpec.UNSPECIFIED ? FREE : MeasureSpec.getSize(spec);
    }

    @Override
    protected final void onLayout(boolean changed, int l, int t, int r, int b) {
        arrange(r - l - getPaddingLeft() - getPaddingRight(), b - t - getPaddingTop() - getPaddingBottom());
    }

    // ── Aides ───────────────────────────────────────────────────────────

    static Lp lp(View v) {
        return (Lp) v.getLayoutParams();
    }

    /** Enfants à placer. Une page masquée d'une pile n'en fait pas partie. */
    final View[] shown() {
        int n = 0;
        for (int i = 0; i < getChildCount(); i++) {
            if (getChildAt(i).getVisibility() != GONE) {
                n++;
            }
        }
        View[] out = new View[n];
        for (int i = 0, k = 0; i < getChildCount(); i++) {
            View c = getChildAt(i);
            if (c.getVisibility() != GONE) {
                out[k++] = c;
            }
        }
        return out;
    }

    static boolean expands(View v, boolean horizontal) {
        Lp p = lp(v);
        Boolean own = horizontal ? p.hexpand : p.vexpand;
        if (own != null) {
            return own;
        }
        if (p.node != null && p.node.kind.equals("Spacer")) {
            return v.getParent() instanceof BoxPane && ((BoxPane) v.getParent()).horizontal == horizontal;
        }
        if (v instanceof ScrollBox) {
            v = ((ScrollBox) v).slot;
        }
        if (v instanceof Pane) {
            for (View c : ((Pane) v).shown()) {
                if (expands(c, horizontal)) {
                    return true;
                }
            }
        }
        return false;
    }

    private static int spec(int size, boolean exact) {
        return size >= FREE / 2 ? MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED) : MeasureSpec.makeMeasureSpec(size, exact ? MeasureSpec.EXACTLY : MeasureSpec.AT_MOST);
    }

    /** Taille voulue par un enfant, marges comprises. */
    static long wanted(View v, int w, int h, boolean fixedW, boolean fixedH) {
        Lp p = lp(v);
        int mx = p.left + p.right, my = p.top + p.bottom;
        int iw = Math.max(0, w - mx), ih = Math.max(0, h - my);
        if (p.maxWidth > 0) {
            iw = Math.min(iw, p.maxWidth);
        }
        boolean ew = fixedW && p.halign.equals("Fill"), eh = fixedH && p.valign.equals("Fill");
        v.measure(spec(iw, ew), spec(ih, eh));
        int mw = v.getMeasuredWidth(), mh = v.getMeasuredHeight();
        if (mw < p.minWidth && !ew) {
            // La hauteur d'un texte dépend de la largeur retenue.
            v.measure(spec(Math.min(p.minWidth, iw), true), spec(ih, eh));
            mw = Math.min(p.minWidth, iw);
            mh = v.getMeasuredHeight();
        }
        return size(mw + mx, Math.max(mh, Math.min(p.minHeight, ih)) + my);
    }

    /** Pose un enfant dans une case, selon ses marges et son alignement. */
    final void place(View v, int x, int y, int w, int h) {
        Lp p = lp(v);
        int cw = Math.max(0, w - p.left - p.right), ch = Math.max(0, h - p.top - p.bottom);
        boolean fillW = p.halign.equals("Fill"), fillH = p.valign.equals("Fill");
        int vw = cw, vh = ch;
        String halign = p.halign;
        if (p.maxWidth > 0 && cw > p.maxWidth) {
            vw = p.maxWidth;
            halign = fillW ? "Center" : halign;
        }
        if (!fillW || !fillH) {
            long n = wanted(v, w, h, fillW, fillH);
            if (!fillW) {
                vw = Math.min(vw, w(n) - p.left - p.right);
            }
            if (!fillH) {
                vh = Math.min(vh, h(n) - p.top - p.bottom);
            }
        }
        v.measure(MeasureSpec.makeMeasureSpec(vw, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(vh, MeasureSpec.EXACTLY));
        int left = p.left + offset(halign, cw - vw), top = y + p.top + offset(p.valign, ch - vh);
        // Écriture de droite à gauche : tout est inversé, marges comprises.
        left = getLayoutDirection() == LAYOUT_DIRECTION_RTL ? getWidth() - getPaddingRight() - x - left - vw : getPaddingLeft() + x + left;
        top += getPaddingTop();
        v.layout(left, top, left + vw, top + vh);
    }

    private static int offset(String align, int free) {
        return align.equals("Center") ? free / 2 : align.equals("End") ? free : 0;
    }

    /** Réduit les plus grands d'abord, jusqu'à tenir dans {@code room}. */
    static void shrink(int[] sizes, int room) {
        long sum = 0;
        int max = 0;
        for (int s : sizes) {
            sum += s;
            max = Math.max(max, s);
        }
        if (sum <= room) {
            return;
        }
        int lo = 0, hi = max;
        while (lo < hi) {
            int cap = (lo + hi + 1) / 2;
            long t = 0;
            for (int s : sizes) {
                t += Math.min(s, cap);
            }
            if (t <= room) {
                lo = cap;
            } else {
                hi = cap - 1;
            }
        }
        for (int i = 0; i < sizes.length; i++) {
            sizes[i] = Math.min(sizes[i], lo);
        }
    }

    /** Partage {@code extra} entre les éléments marqués. */
    static void share(int[] sizes, boolean[] expand, int extra) {
        int n = 0;
        for (boolean e : expand) {
            n += e ? 1 : 0;
        }
        for (int i = 0; i < sizes.length && extra > 0; i++) {
            if (expand[i]) {
                int part = extra / n--;
                sizes[i] += part;
                extra -= part;
            }
        }
    }

    static int sum(int[] v) {
        int s = 0;
        for (int x : v) {
            s += x;
        }
        return s;
    }

    @Override
    protected ViewGroup.LayoutParams generateDefaultLayoutParams() {
        return new Lp();
    }

    @Override
    protected boolean checkLayoutParams(ViewGroup.LayoutParams p) {
        return p instanceof Lp;
    }

    @Override
    protected ViewGroup.LayoutParams generateLayoutParams(ViewGroup.LayoutParams p) {
        return new Lp();
    }

    @Override
    public boolean shouldDelayChildPressedState() {
        return false;
    }
}
