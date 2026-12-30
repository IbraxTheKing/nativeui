package ax.ibr.nativeui;

import android.content.Context;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Arborescence : les lignes visibles, à plat, dans une liste recyclée. */
final class TreeBox extends Rows implements Node.NodeView {
    private static final class Line {
        final JSONObject item;
        final int level;
        final boolean parent;

        Line(JSONObject item, int level, boolean parent) {
            this.item = item;
            this.level = level;
            this.parent = parent;
        }
    }

    private JSONArray items = new JSONArray();
    private final List<Line> lines = new ArrayList<>();
    private long selected = -1;

    TreeBox(Context c, Node node, Theme theme) {
        super(c, node, theme);
    }

    private void rebuild() {
        Map<Long, List<JSONObject>> children = new HashMap<>();
        for (int i = 0; i < items.length(); i++) {
            JSONObject o = items.optJSONObject(i);
            children.computeIfAbsent(o.isNull("parent") ? -1L : o.optLong("parent"), k -> new ArrayList<>()).add(o);
        }
        lines.clear();
        add(children, -1L, 0);
        adapter.notifyDataSetChanged();
    }

    private void add(Map<Long, List<JSONObject>> children, long parent, int level) {
        for (JSONObject o : children.getOrDefault(parent, new ArrayList<>())) {
            long id = o.optLong("id");
            boolean has = children.containsKey(id);
            lines.add(new Line(o, level, has));
            if (has && o.optBoolean("expanded")) {
                add(children, id, level + 1);
            }
        }
    }

    @Override
    int count() {
        return lines == null ? 0 : lines.size();
    }

    @Override
    void bind(int i, Row r) {
        Line l = lines.get(i);
        JSONObject o = l.item;
        r.title.setText(o.optString("title"));
        Row.show(r.subtitle, o.isNull("subtitle") ? null : o.optString("subtitle"));
        r.icon(o.isNull("icon") ? null : o.optString("icon"), theme.dim, compact ? 18 : 24);
        JSONArray badge = o.optJSONArray("badge");
        Row.show(r.badge, badge == null ? null : badge.optString(0));
        if (badge != null) {
            Node.badge(theme, r.badge, badge.optString(1));
        }
        boolean open = o.optBoolean("expanded");
        r.chevron.setVisibility(l.parent ? VISIBLE : INVISIBLE);
        r.chevron.setImageDrawable(IconDrawable.of(theme, open ? "chevron-down" : "chevron-right", 18, theme.dim));
        int pad = theme.px(compact ? 9 : 15);
        r.chevron.setPadding(pad, pad, pad, pad);
        r.chevron.setContentDescription(o.optString("title"));
        r.chevron.setOnClickListener(l.parent ? v -> toggle(o) : null);
        r.chevron.setClickable(l.parent);
        r.indent(l.level);
        r.setPaddingRelative(theme.px(4 + 20 * l.level), r.getPaddingTop(), r.getPaddingEnd(), r.getPaddingBottom());
        r.selected(o.optLong("id") == selected);
    }

    private void toggle(JSONObject o) {
        boolean open = !o.optBoolean("expanded");
        try {
            o.put("expanded", open);
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
        rebuild();
        node.emit("TreeExpanded", o.optLong("id"), open);
    }

    /** Premier toucher : sélection ; toucher de l'élément choisi : ouverture. */
    @Override
    void clicked(int i) {
        long id = lines.get(i).item.optLong("id");
        if (id == selected) {
            node.emit("TreeActivated", id);
            return;
        }
        selected = id;
        adapter.notifyDataSetChanged();
        node.treeSelected(id);
    }

    @Override
    public boolean set(String prop, Object v) {
        switch (prop) {
            case "TreeItems":
                items = (JSONArray) v;
                rebuild();
                return true;
            case "SelectedItem":
                selected = v == null ? -1 : ((Number) v).longValue();
                adapter.notifyDataSetChanged();
                return true;
            case "Compact":
                compact = (Boolean) v;
                setAdapter(adapter);
                return true;
            default: return false;
        }
    }
}
