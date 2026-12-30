package ax.ibr.nativeui;

import android.app.DatePickerDialog;
import android.content.Context;
import android.view.Gravity;
import android.widget.Button;
import java.util.Calendar;
import org.json.JSONArray;

/** Date affichée dans un bouton, choisie dans le calendrier du système. */
final class DateButton extends Button implements Node.NodeView {
    private JSONArray date;

    DateButton(Context c, Node node, Theme theme) {
        super(c, null, 0, 0);
        setAllCaps(false);
        setTextColor(theme.enabled(theme.text));
        Theme.style(this, "Body");
        setTextSize(16);
        setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
        setMinHeight(theme.px(56));
        setPadding(theme.px(16), 0, theme.px(16), 0);
        setBackground(theme.ripple(theme.outlined(android.graphics.Color.TRANSPARENT, 4, theme.outline, 1), 4));
        setCompoundDrawablesRelative(IconDrawable.of(theme, "calendar", 24, theme.dim), null, null, null);
        setCompoundDrawablePadding(theme.px(10));
        setText("—");
        setOnClickListener(v -> {
            Calendar now = Calendar.getInstance();
            int y = date == null ? now.get(Calendar.YEAR) : date.optInt(0);
            int m = date == null ? now.get(Calendar.MONTH) : date.optInt(1) - 1;
            int d = date == null ? now.get(Calendar.DAY_OF_MONTH) : date.optInt(2);
            new DatePickerDialog(getContext(), (p, year, month, day) -> {
                set("Date", Node.array(year, month + 1, day));
                node.dateChanged(year, month + 1, day);
            }, y, m, d).show();
        });
    }

    @Override
    public boolean set(String prop, Object v) {
        if (!prop.equals("Date")) {
            return false;
        }
        date = (JSONArray) v;
        setText(date == null ? "—" : Node.date(date.optInt(0), date.optInt(1), date.optInt(2)));
        return true;
    }
}
