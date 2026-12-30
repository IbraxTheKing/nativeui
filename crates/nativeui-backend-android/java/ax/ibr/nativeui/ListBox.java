package ax.ibr.nativeui;

import android.content.Context;
import org.json.JSONArray;

/** Liste d'éléments sélectionnables. */
final class ListBox extends Rows implements Node.NodeView {
    /** Chaque élément : {@code [titre, sous-titre, icône, retrait, teinte]}. */
    private JSONArray items = new JSONArray();
    private int selected = -1;

    ListBox(Context c, Node node, Theme theme) {
        super(c, node, theme);
    }

    void setItems(JSONArray items) {
        this.items = items;
        adapter.notifyDataSetChanged();
    }

    @Override
    int count() {
        return items == null ? 0 : items.length();
    }

    @Override
    void bind(int i, Row r) {
        JSONArray it = items.optJSONArray(i);
        r.title.setText(it.optString(0));
        Row.show(r.subtitle, it.isNull(1) ? null : it.optString(1));
        Row.show(r.badge, null);
        r.icon(it.isNull(2) ? null : it.optString(2), it.isNull(4) ? theme.dim : it.optInt(4), compact ? 18 : 24);
        r.indent(it.optInt(3));
        r.selected(i == selected);
    }

    /** Toucher la ligne déjà choisie la rouvre : signalé aussi. */
    @Override
    void clicked(int i) {
        selected = i;
        adapter.notifyDataSetChanged();
        node.selectionChanged(i);
    }

    @Override
    public boolean set(String prop, Object v) {
        switch (prop) {
            case "ListItems": setItems((JSONArray) v); return true;
            case "SelectedIndex": {
                int next = v == null ? -1 : ((Number) v).intValue();
                boolean moved = next != selected;
                selected = next;
                adapter.notifyDataSetChanged();
                if (moved && next >= 0 && isLaidOut() && (next < getFirstVisiblePosition() || next > getLastVisiblePosition())) {
                    setSelection(next);
                }
                return true;
            }
            case "Compact":
                compact = (Boolean) v;
                setAdapter(adapter);
                return true;
            case "Wrap": return !(Boolean) v;
            case "AcceptDrops": return node.acceptDrops((Boolean) v);
            case "DragFiles": return node.dragFiles((JSONArray) v);
            default: return false;
        }
    }
}
