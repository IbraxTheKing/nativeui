package ax.ibr.nativeui;

import android.content.Context;
import android.graphics.Color;
import android.view.Gravity;
import android.view.View;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.HorizontalScrollView;
import android.widget.TextView;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Onglets de documents : une bande défilante au-dessus des pages. */
final class TabsPane extends BoxPane implements Node.NodeView {
    final LayerPane pages;
    private final Node node;
    private final Theme theme;
    private final BoxPane strip;
    private final HorizontalScrollView bar;
    private JSONArray tabs = new JSONArray();
    private int current;

    TabsPane(Context c, Node node, Theme theme) {
        super(c, false);
        this.node = node;
        this.theme = theme;
        strip = new BoxPane(c, true);
        bar = new HorizontalScrollView(c);
        bar.setHorizontalScrollBarEnabled(false);
        bar.addView(strip, new HorizontalScrollView.LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT));
        addView(bar, new Lp());
        View line = new View(c);
        line.setBackgroundColor(theme.divider);
        Lp p = new Lp();
        p.minHeight = Math.max(1, theme.px(1));
        addView(line, p);
        pages = new LayerPane(c);
        addView(pages, new Lp().expand(true, true));
    }

    @Override
    public boolean set(String prop, Object v) {
        switch (prop) {
            case "Tabs": tabs = (JSONArray) v; break;
            case "CurrentPage": current = ((Number) v).intValue(); break;
            default: return false;
        }
        refresh();
        return true;
    }

    void refresh() {
        for (int i = 0; i < pages.getChildCount(); i++) {
            pages.getChildAt(i).setVisibility(i == current ? VISIBLE : GONE);
        }
        strip.removeAllViews();
        for (int i = 0; i < Math.min(tabs.length(), pages.getChildCount()); i++) {
            strip.addView(tab(i, tabs.optJSONObject(i)), new Lp());
        }
    }

    private View tab(int i, JSONObject t) {
        boolean on = i == current;
        int color = on ? theme.accent : theme.dim;
        BoxPane tab = new BoxPane(getContext(), true);
        tab.spacing = theme.px(6);
        tab.setPadding(theme.px(14), 0, theme.px(6), 0);
        TextView title = new TextView(getContext());
        title.setText(t.optBoolean("modified") ? "• " + t.optString("title") : t.optString("title"));
        title.setTextColor(color);
        Theme.style(title, "Strong");
        title.setSingleLine(true);
        title.setGravity(Gravity.CENTER_VERTICAL);
        title.setMinHeight(theme.px(48));
        if (!t.isNull("icon")) {
            title.setCompoundDrawablesRelative(IconDrawable.of(theme, t.optString("icon"), 16, color), null, null, null);
            title.setCompoundDrawablePadding(theme.px(6));
        }
        tab.addView(title, new Lp());
        if (t.optBoolean("closable")) {
            tab.addView(WindowView.iconButton(theme, "close", 14, theme.dim, WindowView.label(getContext(), "Fermer", "Close"), v -> node.emit("TabCloseRequested", i)), new Lp().align("Center", "Center"));
        } else {
            tab.setPadding(theme.px(14), 0, theme.px(14), 0);
        }
        tab.setBackground(theme.ripple(theme.shape(on ? Theme.alpha(theme.accent, 28) : Color.TRANSPARENT, 0), 0));
        tab.setContentDescription(t.optString("title"));
        tab.setAccessibilityDelegate(new AccessibilityDelegate() {
            @Override
            public void onInitializeAccessibilityNodeInfo(View v, AccessibilityNodeInfo info) {
                super.onInitializeAccessibilityNodeInfo(v, info);
                info.setSelected(on);
            }
        });
        tab.setOnClickListener(v -> {
            if (current != i) {
                current = i;
                refresh();
                node.pageChanged(i);
            }
        });
        return tab;
    }
}
