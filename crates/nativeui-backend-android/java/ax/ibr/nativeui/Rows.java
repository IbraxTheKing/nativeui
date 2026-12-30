package ax.ibr.nativeui;

import android.content.Context;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.ImageView;
import android.widget.ListView;
import android.widget.TextView;

/** Liste native à lignes recyclées, commune aux listes et aux arborescences. */
abstract class Rows extends ListView {
    final Node node;
    final Theme theme;
    boolean compact;
    private float touchX, touchY;
    final BaseAdapter adapter = new BaseAdapter() {
        @Override
        public int getCount() {
            return count();
        }

        @Override
        public Object getItem(int i) {
            return i;
        }

        @Override
        public long getItemId(int i) {
            return i;
        }

        @Override
        public View getView(int i, View old, ViewGroup parent) {
            Row r = old instanceof Row ? (Row) old : new Row(getContext(), theme);
            r.setPadding(theme.px(16), theme.px(compact ? 2 : 8), theme.px(24), theme.px(compact ? 2 : 8));
            bind(i, r);
            // Liste de Material : 56 dp sur une ligne, 72 sur deux.
            r.setMinimumHeight(theme.px(compact ? 36 : r.subtitle.getVisibility() == VISIBLE ? 72 : 56));
            if (Theme.expressive && !compact) {
                r.grouped(i == 0, i == count() - 1);
            }
            return r;
        }
    };

    Rows(Context c, Node node, Theme theme) {
        super(c);
        this.node = node;
        this.theme = theme;
        setDivider(null);
        if (Theme.expressive) {
            // Lignes groupées : un vide entre elles, pas un trait.
            setDividerHeight(theme.px(3));
        }
        Theme.fade(this);
        setSelector(new android.graphics.drawable.ColorDrawable(0));
        setCacheColorHint(0);
        setAdapter(adapter);
        ScrollBox.ownScrolling(this);
        setOnItemClickListener((l, v, i, id) -> clicked(i));
        setOnItemLongClickListener((l, v, i, id) -> {
            node.longPress(touchX, touchY, i, v);
            return true;
        });
    }

    /** Material 3 Expressive : le contenu s'efface avant la barre flottante. */
    @Override
    protected float getTopFadingEdgeStrength() {
        return 0;
    }

    abstract int count();

    abstract void bind(int i, Row r);

    abstract void clicked(int i);

    @Override
    public boolean dispatchTouchEvent(MotionEvent e) {
        touchX = e.getX();
        touchY = e.getY();
        return super.dispatchTouchEvent(e);
    }

    /** Dans une zone défilante, une liste montre toutes ses lignes. */
    @Override
    protected void onMeasure(int ws, int hs) {
        if (MeasureSpec.getMode(hs) == MeasureSpec.UNSPECIFIED) {
            hs = MeasureSpec.makeMeasureSpec(Integer.MAX_VALUE >> 2, MeasureSpec.AT_MOST);
        }
        super.onMeasure(ws, hs);
    }

    /** Ligne : chevron, icône, titre et sous-titre, pastille. */
    static final class Row extends BoxPane {
        final ImageView chevron, icon;
        final TextView title, subtitle, badge;
        private final Theme theme;

        Row(Context c, Theme theme) {
            super(c, true);
            this.theme = theme;
            spacing = theme.px(16);
            chevron = new ImageView(c);
            chevron.setVisibility(GONE);
            icon = new ImageView(c);
            BoxPane texts = new BoxPane(c, false);
            title = text(c, 16, theme.text);
            subtitle = text(c, 14, theme.dim);
            texts.addView(title, new Lp());
            texts.addView(subtitle, new Lp());
            badge = text(c, 12, theme.text);
            badge.setPadding(theme.px(8), theme.px(2), theme.px(8), theme.px(2));
            addView(chevron, new Lp().align("Center", "Center"));
            addView(icon, new Lp().align("Center", "Center"));
            addView(texts, new Lp().expand(true, false).align("Fill", "Center"));
            addView(badge, new Lp().align("Center", "Center"));
            setLayoutParams(new android.widget.AbsListView.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
        }

        private TextView text(Context c, float size, int color) {
            TextView t = new TextView(c);
            t.setTextSize(size);
            t.setTextColor(theme.enabled(color));
            t.setSingleLine(true);
            t.setEllipsize(android.text.TextUtils.TruncateAt.END);
            return t;
        }

        static void show(TextView t, String s) {
            t.setText(s);
            t.setVisibility(s == null || s.isEmpty() ? GONE : VISIBLE);
        }

        void icon(String name, int color, double size) {
            icon.setVisibility(name == null ? GONE : VISIBLE);
            icon.setImageDrawable(name == null ? null : IconDrawable.of(theme, name, size, color));
        }

        void selected(boolean on) {
            setBackground(theme.ripple(theme.shape(on ? theme.secondaryContainer : 0, 0), 0));
            setActivated(on);
        }

        void grouped(boolean first, boolean last) {
            boolean on = isActivated();
            float[] radii = on ? theme.radii(24) : theme.grouped(first, last);
            int fill = on ? theme.secondaryContainer : theme.container;
            setBackground(theme.ripple(new Shape(theme, fill, radii, theme.px(12)), radii, theme.px(12), theme.text));
        }

        void indent(int level) {
            setPaddingRelative(theme.px(16 + 20 * level), getPaddingTop(), getPaddingEnd(), getPaddingBottom());
        }
    }
}
