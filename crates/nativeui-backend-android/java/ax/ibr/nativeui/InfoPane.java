package ax.ibr.nativeui;

import android.content.Context;
import android.graphics.Color;
import android.view.View;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.TextView;
import org.json.JSONArray;

/** Bandeau de message. */
final class InfoPane extends BoxPane implements Node.NodeView {
    private final Theme theme;
    private final ImageView icon;
    private final TextView title, text;
    private final Button action;
    private final View close;
    private String actionId = "";

    InfoPane(Context c, Node node, Theme theme) {
        super(c, true);
        this.theme = theme;
        spacing = theme.px(12);
        setPadding(theme.px(16), theme.px(8), theme.px(8), theme.px(8));
        icon = new ImageView(c);
        addView(icon, new Lp().align("Center", "Center"));
        BoxPane texts = new BoxPane(c, false);
        title = new TextView(c);
        Theme.style(title, "Strong");
        text = new TextView(c);
        Theme.style(text, "Body");
        for (TextView t : new TextView[] {title, text}) {
            t.setTextColor(theme.text);
            t.setVisibility(GONE);
            texts.addView(t, new Lp());
        }
        Lp p = new Lp().expand(true, false).align("Fill", "Center").margins(0, theme.px(6));
        addView(texts, p);
        action = new Button(c, null, 0, 0);
        action.setAllCaps(false);
        action.setTextColor(theme.accent);
        action.setBackground(theme.ripple(theme.shape(Color.TRANSPARENT, 20), 20));
        action.setPadding(theme.px(12), 0, theme.px(12), 0);
        action.setMinHeight(theme.px(48));
        action.setGravity(android.view.Gravity.CENTER);
        action.setVisibility(GONE);
        action.setOnClickListener(v -> node.emit("DialogResponse", actionId));
        addView(action, new Lp().align("Center", "Center"));
        close = WindowView.iconButton(theme, "close", 16, theme.dim, WindowView.label(c, "Fermer", "Close"), v -> node.emit("CloseRequested"));
        close.setVisibility(GONE);
        addView(close, new Lp().align("Center", "Center"));
        tone("Accent");
    }

    private void tone(String tone) {
        boolean plain = tone.equals("Success") || tone.equals("Warning");
        int color = tone.equals("Error") ? theme.onErrorContainer : plain ? theme.tone(tone, theme.accent) : theme.onSecondaryContainer;
        String name = tone.equals("Success") ? "success" : tone.equals("Warning") ? "warning" : tone.equals("Error") ? "error" : "info";
        icon.setImageDrawable(IconDrawable.of(theme, name, 24, color));
        setBackground(theme.shape(tone.equals("Error") ? theme.errorContainer : plain ? Theme.alpha(color, 32) : theme.secondaryContainer, 12));
        title.setTextColor(plain ? theme.text : color);
        text.setTextColor(plain ? theme.text : color);
    }

    private static void show(TextView t, String s) {
        t.setText(s);
        t.setVisibility(s.isEmpty() ? GONE : VISIBLE);
    }

    @Override
    public boolean set(String prop, Object v) {
        switch (prop) {
            case "Title": show(title, (String) v); return true;
            case "Text":
            case "Subtitle": show(text, (String) v); return true;
            case "Tone": tone((String) v); return true;
            case "Closable": close.setVisibility((Boolean) v ? VISIBLE : GONE); return true;
            case "InfoAction":
                if (v != null) {
                    actionId = ((JSONArray) v).optString(0);
                    action.setText(((JSONArray) v).optString(1));
                }
                action.setVisibility(v == null ? GONE : VISIBLE);
                return true;
            default: return false;
        }
    }
}
