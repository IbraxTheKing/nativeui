package ax.ibr.nativeui;

import android.app.Dialog;
import android.content.Context;
import android.graphics.Color;
import android.graphics.drawable.ColorDrawable;
import android.util.DisplayMetrics;
import android.view.Menu;
import android.view.MenuItem;
import android.view.SubMenu;
import android.view.View;
import android.view.Window;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.PopupMenu;
import android.widget.PopupWindow;
import android.widget.TextView;
import org.json.JSONArray;
import org.json.JSONObject;

/** Dialogue à contenu libre, bulle ancrée, et menus. */
final class Popup {
    /** Racine, donnée à la fenêtre d'Android. */
    private final LayerPane root;
    final BoxPane content;
    final LayerPane holder;
    private final Node node;
    private final Theme theme;
    private final TextView title;
    private final BoxPane buttons;
    private Long owner;
    private int width;
    private Dialog dialog;
    private PopupWindow bubble;

    Popup(Node node, Theme theme) {
        this.node = node;
        this.theme = theme;
        Context c = theme.context;
        boolean dialog = node.kind.equals("Dialog");
        content = new BoxPane(c, false);
        content.setPadding(theme.px(dialog ? 24 : 12), theme.px(dialog ? 24 : 12), theme.px(dialog ? 24 : 12), theme.px(dialog ? 20 : 12));
        title = new TextView(c);
        title.setTextColor(theme.text);
        Theme.style(title, dialog ? "Numeric" : "Heading");
        title.setFontFeatureSettings(null);
        title.setVisibility(View.GONE);
        title.setAccessibilityHeading(true);
        Pane.Lp t = new Pane.Lp();
        t.bottom = theme.px(16);
        content.addView(title, t);
        holder = new LayerPane(c);
        content.addView(holder, new Pane.Lp().expand(true, true));
        buttons = new BoxPane(c, true);
        buttons.spacing = theme.px(8);
        buttons.setVisibility(View.GONE);
        Pane.Lp b = new Pane.Lp().align("End", "End");
        b.top = theme.px(24);
        content.addView(buttons, b);
        root = new LayerPane(c);
        root.setBackground(theme.shape(dialog ? theme.high : theme.container, dialog ? 28 : 12));
        root.setClipToOutline(true);
        // Une fenêtre d'Android à part : son focus se suit à part.
        root.getViewTreeObserver().addOnGlobalFocusChangeListener((old, now) -> node.host.focusMoved(now));
    }

    boolean set(String prop, Object v) {
        switch (prop) {
            case "Title":
                title.setText((String) v);
                title.setVisibility(v.equals("") ? View.GONE : View.VISIBLE);
                return true;
            case "Owner": owner = ((Number) v).longValue(); return true;
            case "ContentButtons": setButtons((JSONArray) v); return true;
            case "DefaultSize": width = theme.px(((JSONArray) v).optDouble(0)); return true;
            default: return false;
        }
    }

    private void setButtons(JSONArray list) {
        buttons.removeAllViews();
        buttons.setVisibility(list.length() > 0 ? View.VISIBLE : View.GONE);
        // Convention Android : l'action principale en dernier.
        for (int pass = 0; pass < 3; pass++) {
            for (int i = 0; i < list.length(); i++) {
                JSONObject o = list.optJSONObject(i);
                String role = o.optString("role");
                if ((role.equals("Cancel") ? 0 : role.equals("Default") ? 2 : 1) != pass) {
                    continue;
                }
                Button b = button(theme, o.optString("label"), role);
                b.setEnabled(o.optBoolean("enabled"));
                b.setOnClickListener(v -> node.emit("DialogResponse", o.optString("id")));
                buttons.addView(b, new Pane.Lp());
            }
        }
    }

    static Button button(Theme theme, String label, String role) {
        Button b = new Button(theme.context, null, 0, 0);
        b.setText(label);
        b.setAllCaps(false);
        Theme.style(b, "Strong");
        b.setGravity(android.view.Gravity.CENTER);
        b.setMinHeight(theme.px(48));
        // Un dialogue de Material n'a que des boutons de texte.
        b.setTextColor(theme.label(role.equals("Destructive") ? theme.error : theme.accent));
        b.setBackground(new android.graphics.drawable.InsetDrawable(theme.ripple(theme.shape(Color.TRANSPARENT, 20), 20), 0, theme.px(4), 0, theme.px(4)));
        b.setPadding(theme.px(12), 0, theme.px(12), 0);
        return b;
    }

    // ── Affichage ───────────────────────────────────────────────────────

    void present() {
        if (node.kind.equals("Dialog")) {
            if (dialog != null) {
                return;
            }
            attachRoot();
            dialog = new Dialog(theme.context);
            dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
            dialog.setContentView(root);
            dialog.setCanceledOnTouchOutside(false);
            // `Close` viendra de la couche métier, qui décide.
            dialog.setOnKeyListener((d, code, e) -> {
                if (code == android.view.KeyEvent.KEYCODE_BACK) {
                    if (e.getAction() == android.view.KeyEvent.ACTION_UP) {
                        node.emit("CloseRequested");
                    }
                    return true;
                }
                return false;
            });
            Window w = dialog.getWindow();
            w.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
            DisplayMetrics m = theme.context.getResources().getDisplayMetrics();
            int minimum = Pane.lp(content).minWidth;
            int wanted = width > 0 ? width : minimum > 0 ? minimum : theme.px(400);
            dialog.show();
            w.setLayout(Math.min(wanted, m.widthPixels - theme.px(32)), FrameLayout.LayoutParams.WRAP_CONTENT);
            w.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
            return;
        }
        Node anchor = owner == null ? null : node.host.node(owner);
        if (bubble != null || anchor == null || !anchor.view.isAttachedToWindow()) {
            return;
        }
        attachRoot();
        bubble = new PopupWindow(root, FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT, true);
        bubble.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
        bubble.setElevation(theme.px(6));
        PopupWindow shown = bubble;
        bubble.setOnDismissListener(() -> {
            if (bubble == shown) {
                bubble = null;
                node.emit("CloseRequested");
            }
        });
        bubble.showAsDropDown(anchor.view, 0, theme.px(4));
    }

    private void attachRoot() {
        if (content.getParent() == null) {
            root.addView(content);
        }
    }

    void dismissQuietly() {
        if (dialog != null) {
            dialog.dismiss();
            dialog = null;
        }
        if (bubble != null) {
            PopupWindow b = bubble;
            bubble = null;
            b.dismiss();
        }
    }

    boolean shown() {
        return dialog != null || bubble != null;
    }

    // ── Menus ───────────────────────────────────────────────────────────

    /** Menu natif au point donné de {@code at}, ou sous lui si {@code x < 0}. */
    static void menu(Node node, View at, JSONObject menu, float x, float y) {
        if (!at.isAttachedToWindow()) {
            return;
        }
        View anchor = at;
        if (x >= 0) {
            // `PopupMenu` ne s'ancre qu'à une vue : en poser une, d'un pixel.
            int[] p = new int[2], r = new int[2];
            at.getLocationInWindow(p);
            LayerPane root = node.host.root;
            root.getLocationInWindow(r);
            anchor = new View(at.getContext());
            Pane.Lp lp = new Pane.Lp().align("Start", "Start");
            lp.left = Math.round(p[0] - r[0] + x);
            lp.top = Math.round(p[1] - r[1] + y);
            lp.minWidth = lp.minHeight = 1;
            root.addView(anchor, lp);
        }
        PopupMenu popup = new PopupMenu(node.host.theme.context, anchor);
        fill(node, popup.getMenu(), menu.optJSONArray("entries"));
        popup.setForceShowIcon(true);
        View temporary = anchor;
        popup.setOnDismissListener(m -> {
            if (temporary != at) {
                node.host.root.removeView(temporary);
            }
        });
        node.host.lastMenu = popup;
        if (temporary == at) {
            popup.show();
        } else {
            // L'ancre doit être en place avant l'ouverture.
            node.host.later(() -> {
                if (temporary.isAttachedToWindow()) {
                    popup.show();
                }
            });
        }
    }

    private static void fill(Node node, Menu menu, JSONArray entries) {
        int group = 0;
        menu.setGroupDividerEnabled(true);
        for (int i = 0; i < entries.length(); i++) {
            JSONObject o = entries.optJSONObject(i);
            if (o == null) {
                group++;
                continue;
            }
            if (o.has("entries")) {
                SubMenu sub = menu.addSubMenu(group, Menu.NONE, Menu.NONE, o.optString("title"));
                fill(node, sub, o.optJSONArray("entries"));
                continue;
            }
            MenuItem item = menu.add(group, Menu.NONE, Menu.NONE, o.optString("title"));
            item.setEnabled(o.optBoolean("enabled", true));
            if (!o.isNull("icon")) {
                item.setIcon(IconDrawable.of(node.host.theme, o.optString("icon"), 20, node.host.theme.dim));
            }
            if (!o.isNull("checked")) {
                item.setCheckable(true);
                item.setChecked(o.optBoolean("checked"));
            }
            item.setOnMenuItemClickListener(m -> {
                node.emit("ActionTriggered", o.optString("id"));
                return true;
            });
        }
    }
}
