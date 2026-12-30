package ax.ibr.nativeui;

import android.content.Context;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import java.util.Locale;
import org.json.JSONArray;

/** Champ numérique : saisie au clavier et deux grands boutons. */
final class NumberPane extends BoxPane implements Node.NodeView {
    interface Changed {
        void changed(double value);
    }

    private final EditText field;
    private final Changed changed;
    private double min = 0, max = 100, step = 1, value;
    private int digits;

    NumberPane(Context c, Theme theme, Changed changed) {
        super(c, true);
        this.changed = changed;
        setBackground(theme.outlined(android.graphics.Color.TRANSPARENT, 4, theme.outline, 1));
        field = new EditText(c, null, 0, 0);
        field.setFocusable(true);
        field.setFocusableInTouchMode(true);
        field.setTextColor(theme.enabled(theme.text));
        field.setTextSize(16);
        field.setGravity(Gravity.CENTER);
        field.setSingleLine(true);
        field.setRawInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL | InputType.TYPE_NUMBER_FLAG_SIGNED);
        field.setImeOptions(EditorInfo.IME_ACTION_DONE);
        // Valider à la fin de la saisie : « 1 » est un début légitime de « 12 »
        // même si le minimum est 5.
        field.setOnFocusChangeListener((v, focused) -> {
            if (!focused) {
                typed();
            }
        });
        field.setOnEditorActionListener((v, action, key) -> {
            typed();
            return false;
        });
        addView(button(theme, "−", -1), new Lp());
        Lp p = new Lp().expand(true, false);
        p.minWidth = theme.px(56);
        addView(field, p);
        addView(button(theme, "+", 1), new Lp());
        show();
    }

    private View button(Theme theme, String sign, int direction) {
        android.widget.Button b = new android.widget.Button(getContext(), null, 0, 0);
        b.setText(sign);
        b.setTextSize(20);
        b.setTextColor(theme.enabled(theme.accent));
        b.setGravity(Gravity.CENTER);
        b.setMinWidth(theme.px(48));
        b.setMinHeight(theme.px(56));
        b.setBackground(theme.ripple(null, 12));
        b.setOnClickListener(v -> to(value + direction * step));
        return b;
    }

    private void typed() {
        try {
            to(Double.parseDouble(field.getText().toString().trim().replace(',', '.')));
        } catch (NumberFormatException e) {
            show();
        }
    }

    private void to(double v) {
        v = Math.max(min, Math.min(max, v));
        boolean differs = Math.abs(v - value) > 1e-9;
        value = v;
        show();
        if (differs) {
            changed.changed(value);
        }
    }

    private void show() {
        String s = String.format(Locale.getDefault(), "%." + digits + "f", value);
        if (!field.getText().toString().equals(s)) {
            field.setText(s);
        }
    }

    @Override
    public boolean set(String prop, Object v) {
        switch (prop) {
            case "Value": value = Math.max(min, Math.min(max, ((Number) v).doubleValue())); break;
            case "Digits": digits = ((Number) v).intValue(); break;
            case "Range":
                min = ((JSONArray) v).optDouble(0);
                max = ((JSONArray) v).optDouble(1);
                step = ((JSONArray) v).optDouble(2) > 0 ? ((JSONArray) v).optDouble(2) : 1;
                value = Math.max(min, Math.min(max, value));
                break;
            default: return false;
        }
        show();
        return true;
    }
}
