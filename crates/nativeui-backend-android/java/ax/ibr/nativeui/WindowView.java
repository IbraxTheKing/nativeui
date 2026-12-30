package ax.ibr.nativeui;

import android.content.Context;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.Surface;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.ImageButton;
import android.widget.ImageView;
import android.widget.ScrollView;
import android.widget.TextView;
import java.util.HashMap;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Fenêtre NativeUI : tout l'écran, avec une barre de titre quand il y a de
 * quoi la remplir, et la navigation dans un volet : permanent à partir de
 * 840 dp, ouvert à la demande sinon.
 */
final class WindowView extends LayerPane {
    private static final int WIDE = 840;

    final LayerPane content;
    final Node node;
    private final Theme theme;
    private final BoxPane bar, side, drawer;
    private final BoxPane row;
    private final View scrim;
    private final TextView title, subtitle;
    private final EditText search;
    private String windowTitle = "", pageTitle = "", sidebarTitle = "", selected = "";
    private JSONArray items = new JSONArray(), footer = new JSONArray(), actions = new JSONArray(), menus = new JSONArray();
    private boolean searchable, searching, sidebar = true, wide, drawerOpen;
    /** Absent tant que l'application n'a rien demandé : retour du système. */
    private Boolean back;
    private Insets safe = Insets.NONE;
    private int keyboard;
    private String reported = "", reportedSize = "";
    private final Map<String, String> shortcuts = new HashMap<>(), menuShortcuts = new HashMap<>();

    WindowView(Node node, Theme theme) {
        super(theme.context);
        this.node = node;
        this.theme = theme;
        Context c = theme.context;
        setBackgroundColor(theme.background);
        // Une fenêtre couvre la précédente : elle garde les touchers.
        setClickable(true);
        // Cliquable rend focusable : une touche physique griserait tout l'écran.
        setFocusable(false);

        bar = new BoxPane(c, true);
        BoxPane titles = new BoxPane(c, false);
        title = new TextView(c);
        title.setTextColor(theme.text);
        Theme.style(title, "Title");
        title.setSingleLine(true);
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        title.setAccessibilityHeading(true);
        subtitle = new TextView(c);
        subtitle.setTextColor(theme.dim);
        Theme.style(subtitle, "Caption");
        subtitle.setSingleLine(true);
        titles.addView(title, new Lp());
        titles.addView(subtitle, new Lp());
        this.titles = titles;
        titles.setLayoutParams(new Lp().expand(true, false).align("Fill", "Center").margins(theme.px(12), 0));

        search = new EditText(c, null, 0, 0);
        search.setFocusable(true);
        search.setFocusableInTouchMode(true);
        search.setTextColor(theme.text);
        search.setHintTextColor(theme.dim);
        search.setTextSize(16);
        search.setSingleLine(true);
        search.setPadding(theme.px(16), theme.px(8), theme.px(16), theme.px(8));
        search.setBackground(theme.shape(theme.high, 24));
        search.setGravity(Gravity.CENTER_VERTICAL);
        search.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        search.addTextChangedListener(new android.text.TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int a, int b, int d) {}

            @Override
            public void onTextChanged(CharSequence s, int a, int b, int d) {}

            @Override
            public void afterTextChanged(android.text.Editable s) {
                node.emit("SearchChanged", s.toString());
            }
        });
        search.setLayoutParams(new Lp().expand(true, false).align("Fill", "Center").margins(theme.px(8), 0));

        content = new LayerPane(c) {
            @Override
            void arrange(int w, int h) {
                super.arrange(w, h);
                // Une seule fois par mise en page, et jamais pendant.
                removeCallbacks(report);
                post(report);
                post(WindowView.this::headline);
            }
        };
        content.setLayoutParams(new Lp().expand(true, true));
        side = new BoxPane(c, false);
        side.setBackgroundColor(theme.surface);
        Lp sideLp = new Lp().expand(false, true);
        sideLp.minWidth = theme.px(280);
        sideLp.maxWidth = theme.px(280);
        row = new BoxPane(c, true);
        row.addView(side, sideLp);
        row.addView(content);
        BoxPane column = new BoxPane(c, false);
        column.addView(bar, new Lp());
        column.addView(row, new Lp().expand(true, true));
        addView(column, new Lp());

        scrim = new View(c);
        scrim.setBackgroundColor(0x52000000);
        scrim.setVisibility(GONE);
        scrim.setOnClickListener(v -> openDrawer(false));
        scrim.setContentDescription(label(c, "Fermer", "Close"));
        addView(scrim, new Lp());
        drawer = new BoxPane(c, false);
        GradientDrawable sheet = theme.shape(theme.surface, 0);
        float round = theme.px(16);
        // Le côté qui s'ouvre est arrondi.
        boolean rtl = c.getResources().getConfiguration().getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        sheet.setCornerRadii(rtl ? new float[] {round, round, 0, 0, 0, 0, round, round} : new float[] {0, 0, round, round, round, round, 0, 0});
        drawer.setBackground(sheet);
        drawer.setClickable(true);
        drawer.setFocusable(false);
        drawer.setVisibility(GONE);
        Lp d = new Lp().align("Start", "Fill");
        d.minWidth = d.maxWidth = theme.px(300);
        addView(drawer, d);
        refresh();
    }

    private final View titles;

    static WindowView of(View v) {
        for (android.view.ViewParent p = v.getParent(); p != null; p = p.getParent()) {
            if (p instanceof WindowView) {
                return (WindowView) p;
            }
        }
        return null;
    }

    private boolean headlined;

    /** Un grand titre visible dans la page efface celui de la barre du haut. */
    void headline() {
        boolean seen = false;
        android.graphics.Rect r = new android.graphics.Rect();
        for (Node n : node.host.headlines) {
            seen |= n.view.isShown() && of(n.view) == this && n.view.getLocalVisibleRect(r) && r.height() > n.view.getHeight() / 3;
        }
        if (seen != headlined) {
            headlined = seen;
            titles.animate().alpha(seen ? 0 : 1).setDuration(theme.reducedMotion ? 0 : Motion.FAST);
            titles.setImportantForAccessibility(seen ? IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS : IMPORTANT_FOR_ACCESSIBILITY_AUTO);
        }
    }
    private final Runnable report = this::reportMetrics;

    static ImageButton iconButton(Theme theme, String icon, double size, int color, CharSequence label, OnClickListener click) {
        ImageButton b = new ImageButton(theme.context, null, 0);
        b.setImageDrawable(IconDrawable.of(theme, icon, size, color));
        b.setScaleType(ImageView.ScaleType.CENTER);
        b.setMinimumWidth(theme.px(48));
        b.setMinimumHeight(theme.px(48));
        b.setBackground(theme.ripple(null, 24));
        b.setContentDescription(label);
        b.setTooltipText(label);
        b.setFocusable(true);
        b.setOnClickListener(click);
        return b;
    }

    // ── Propriétés ──────────────────────────────────────────────────────

    boolean set(String prop, Object v) throws JSONException {
        switch (prop) {
            case "Title": windowTitle = (String) v; break;
            case "PageTitle": pageTitle = (String) v; break;
            case "Subtitle":
                subtitle.setText((String) v);
                break;
            case "SidebarTitle": sidebarTitle = (String) v; break;
            case "Navigation":
                items = ((JSONArray) v).getJSONArray(0);
                footer = ((JSONArray) v).getJSONArray(1);
                break;
            case "SelectedNavigation": selected = (String) v; break;
            case "SidebarVisible": sidebar((Boolean) v); return true;
            case "ToolbarActions": actions = (JSONArray) v; break;
            case "MenuBar":
                menus = (JSONArray) v;
                menuShortcuts.clear();
                collect(menus);
                break;
            case "WindowShortcuts":
                shortcuts.clear();
                for (int i = 0; i < ((JSONArray) v).length(); i++) {
                    JSONArray s = ((JSONArray) v).getJSONArray(i);
                    shortcuts.put(s.getString(1), s.getString(0));
                }
                return true;
            case "Search":
                searchable = v != null;
                searching &= searchable;
                search.setHint(v == null ? "" : (String) v);
                break;
            case "BackEnabled":
                back = (Boolean) v;
                node.host.updateBack();
                break;
            case "Toast":
                snackbar(((JSONArray) v).getString(0));
                return true;
            // L'écran décide de la taille d'une fenêtre mobile.
            case "DefaultSize":
            case "Compact": return true;
            case "AcceptDrops": return node.acceptDrops((Boolean) v);
            case "DragFiles": return ((JSONArray) v).length() == 0;
            default: return false;
        }
        refresh();
        return true;
    }

    private void collect(JSONArray list) {
        for (int i = 0; i < list.length(); i++) {
            JSONObject o = list.optJSONObject(i);
            if (o == null) {
                continue;
            }
            if (o.has("entries")) {
                collect(o.optJSONArray("entries"));
            } else if (!o.isNull("shortcut") && o.optBoolean("enabled")) {
                menuShortcuts.put(o.optString("shortcut"), o.optString("id"));
            }
        }
    }

    boolean shortcut(String keys) {
        String id = shortcuts.containsKey(keys) ? shortcuts.get(keys) : menuShortcuts.get(keys);
        if (id != null) {
            node.emit("ActionTriggered", id);
        }
        return id != null;
    }

    boolean setBackgroundTint(Number color) {
        setBackgroundColor(color == null ? theme.background : color.intValue());
        return true;
    }

    void setContentMargins(int top, int right, int bottom, int left) {
        content.setPadding(left, top, right, bottom);
    }

    // ── Barre et navigation ─────────────────────────────────────────────

    private boolean hasNavigation() {
        return items.length() + footer.length() > 0;
    }

    private boolean permanent() {
        return hasNavigation() && wide && sidebar;
    }

    private boolean barVisible() {
        return searchable || !heading().isEmpty() || subtitle.length() > 0 || actions.length() > 0 || menus.length() > 0 || hasNavigation() || Boolean.TRUE.equals(back);
    }

    private String heading() {
        return pageTitle.isEmpty() ? windowTitle : pageTitle;
    }

    private void refresh() {
        title.setText(heading());
        titles.setVisibility(searching ? GONE : VISIBLE);
        subtitle.setVisibility(subtitle.length() > 0 ? VISIBLE : GONE);
        bar.setVisibility(barVisible() ? VISIBLE : GONE);
        bar.removeAllViews();
        Context c = getContext();
        if (searching) {
            add(iconButton(theme, "back", 24, theme.text, label(c, "Fermer", "Close"), v -> search(false)));
            bar.addView(search);
        } else {
            if (Boolean.TRUE.equals(back)) {
                add(iconButton(theme, "back", 24, theme.text, label(getContext(), "Retour", "Back"), v -> node.emit("BackRequested")));
            } else if (hasNavigation()) {
                add(iconButton(theme, "menu", 24, theme.text, "Menu", v -> toggleSidebar()));
            }
            bar.addView(titles);
            if (searchable) {
                add(iconButton(theme, "search", 24, theme.text, c.getString(android.R.string.search_go), v -> search(true)));
            }
            JSONArray more = new JSONArray();
            int shown = 0;
            for (int i = 0; i < actions.length(); i++) {
                JSONObject a = actions.optJSONObject(i);
                if (a.optBoolean("primary") && !a.isNull("icon") && shown < 3) {
                    ImageButton b = iconButton(theme, a.optString("icon"), 24, theme.text, a.optString("title"), v -> node.emit("ActionTriggered", a.optString("id")));
                    b.setEnabled(a.optBoolean("enabled"));
                    add(b);
                    shown++;
                } else {
                    more.put(a);
                }
            }
            for (int i = 0; i < menus.length(); i++) {
                more.put(menus.opt(i));
            }
            if (more.length() > 0) {
                JSONObject menu = new JSONObject();
                try {
                    menu.put("entries", more);
                } catch (JSONException e) {
                    throw new IllegalStateException(e);
                }
                add(iconButton(theme, "more", 24, theme.text, label(getContext(), "Plus d'options", "More options"), v -> Popup.menu(node, v, menu, -1, -1)));
            }
        }
        boolean fixed = permanent();
        side.setVisibility(fixed ? VISIBLE : GONE);
        fill(fixed ? side : drawer);
        (fixed ? drawer : side).removeAllViews();
        if (fixed || !hasNavigation()) {
            openDrawer(false);
        }
        applyInsets();
    }

    /** Cette bibliothèque n'a pas de ressources traduites. */
    static String label(Context c, String french, String english) {
        return c.getResources().getConfiguration().getLocales().get(0).getLanguage().equals("fr") ? french : english;
    }

    private void add(View v) {
        Lp p = new Lp().align("Center", "Center");
        if (Theme.expressive) {
            // Boutons tonals, détachés du titre.
            float[] round = theme.radii(24);
            v.setBackground(theme.ripple(new Shape(theme, theme.high, round, theme.px(12)), round, theme.px(12), theme.text));
            p.margins(theme.px(4), 0);
        }
        bar.addView(v, p);
    }

    private void search(boolean on) {
        searching = on;
        refresh();
        InputMethodManager input = getContext().getSystemService(InputMethodManager.class);
        if (on) {
            search.requestFocus();
            input.showSoftInput(search, 0);
        } else {
            input.hideSoftInputFromWindow(getWindowToken(), 0);
            search.setText("");
        }
        node.host.updateBack();
    }

    private void fill(BoxPane panel) {
        panel.removeAllViews();
        if (!hasNavigation()) {
            return;
        }
        Context c = getContext();
        if (!sidebarTitle.isEmpty()) {
            TextView t = new TextView(c);
            t.setText(sidebarTitle);
            t.setTextColor(theme.text);
            Theme.style(t, "Heading");
            panel.addView(t, new Lp().margins(theme.px(28), theme.px(16)));
        }
        BoxPane list = new BoxPane(c, false);
        list.spacing = theme.px(4);
        list.setPadding(theme.px(12), theme.px(8), theme.px(12), theme.px(8));
        for (int i = 0; i < items.length(); i++) {
            list.addView(entry(items.optJSONObject(i)), new Lp());
        }
        ScrollBox scroll = new ScrollBox(c);
        scroll.slot.addView(list, new Lp());
        panel.addView(scroll, new Lp().expand(true, true));
        for (int i = 0; i < footer.length(); i++) {
            panel.addView(entry(footer.optJSONObject(i)), new Lp().margins(theme.px(12), theme.px(2)));
        }
    }

    private View entry(JSONObject o) {
        boolean on = o.optString("id").equals(selected);
        int color = on ? theme.onSecondaryContainer : theme.dim;
        Rows.Row r = new Rows.Row(getContext(), theme);
        r.setMinimumHeight(theme.px(56));
        r.setPadding(theme.px(16), theme.px(4), theme.px(16), theme.px(4));
        r.title.setText(o.optString("title"));
        r.title.setTextColor(color);
        Theme.style(r.title, "Strong");
        Rows.Row.show(r.subtitle, o.isNull("subtitle") ? null : o.optString("subtitle"));
        Rows.Row.show(r.badge, o.isNull("badge") ? null : o.optString("badge"));
        Node.badge(theme, r.badge, "Accent");
        r.icon(o.isNull("icon") ? null : o.optString("icon"), o.isNull("tint") ? color : o.optInt("tint"), 24);
        if (!o.isNull("avatar")) {
            TextView a = new TextView(getContext());
            a.setText(o.optString("avatar"));
            a.setTextColor(theme.onAccent);
            a.setGravity(Gravity.CENTER);
            Theme.style(a, "Caption");
            GradientDrawable circle = theme.shape(theme.accent, 16);
            a.setBackground(circle);
            Lp p = new Lp().align("Center", "Center");
            p.minWidth = p.minHeight = theme.px(32);
            r.addView(a, 0, p);
            r.icon(null, 0, 0);
        }
        r.setBackground(theme.ripple(theme.shape(on ? theme.secondaryContainer : Color.TRANSPARENT, 28), 28));
        r.setLayoutParams(new Lp());
        r.setOnClickListener(v -> {
            if (!o.isNull("menu")) {
                Popup.menu(node, v, o.optJSONObject("menu"), -1, -1);
                return;
            }
            selected = o.optString("id");
            node.remember("SelectedNavigation", selected);
            openDrawer(false);
            refresh();
            node.emit("NavigationSelected", selected);
        });
        return r;
    }

    private void toggleSidebar() {
        if (wide) {
            sidebar = !sidebar;
            node.remember("SidebarVisible", sidebar);
            refresh();
            node.emit("SidebarToggled", sidebar);
        } else {
            openDrawer(!drawerOpen);
        }
    }

    private void sidebar(boolean on) {
        sidebar = on;
        // Au démarrage, « visible » vaut pour un grand écran : le volet d'un
        // téléphone ne s'ouvre que si l'application le demande ensuite.
        if (!wide && isLaidOut()) {
            openDrawer(on);
        }
        refresh();
    }

    private void openDrawer(boolean on) {
        if (on == drawerOpen) {
            return;
        }
        drawerOpen = on;
        drawer.animate().cancel();
        scrim.animate().cancel();
        drawer.setVisibility(on ? VISIBLE : GONE);
        scrim.setVisibility(on ? VISIBLE : GONE);
        if (on && !theme.reducedMotion) {
            int side = getLayoutDirection() == LAYOUT_DIRECTION_RTL ? 1 : -1;
            drawer.setTranslationX(side * theme.px(300));
            drawer.animate().translationX(0).setDuration(Motion.MEDIUM).setInterpolator(Motion.EMPHASIZED);
            scrim.setAlpha(0);
            scrim.animate().alpha(1).setDuration(220);
        } else {
            drawer.setTranslationX(0);
            scrim.setAlpha(1);
        }
        node.host.updateBack();
        node.emit("SidebarToggled", on);
    }

    // ── Message bref ────────────────────────────────────────────────────

    private TextView message;
    /** Barre de navigation affichée, retrouvée à chaque mise en page. */
    private View tabs;

    /** « Snackbar » : en bas, au-dessus de la barre de navigation. */
    private void snackbar(String text) {
        if (message != null) {
            removeView(message);
        }
        TextView t = new TextView(getContext());
        Theme.style(t, "Body");
        t.setText(text);
        t.setTextColor(theme.onInverse);
        t.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
        t.setMinHeight(theme.px(48));
        t.setPadding(theme.px(16), theme.px(14), theme.px(16), theme.px(14));
        t.setBackground(theme.shape(theme.inverse, 4));
        t.setElevation(theme.px(6));
        t.setAccessibilityLiveRegion(ACCESSIBILITY_LIVE_REGION_POLITE);
        t.setOnClickListener(v -> dismiss(t));
        Lp p = new Lp().align("Center", "End");
        p.minWidth = Math.min(getWidth() - safe.left - safe.right - theme.px(32), theme.px(600));
        p.maxWidth = p.minWidth;
        p.bottom = theme.px(16) + Math.max(keyboard, safe.bottom + (tabs == null ? 0 : tabs.getHeight() + (Theme.expressive ? theme.px(16) : 0)));
        message = t;
        addView(t, p);
        if (!theme.reducedMotion) {
            t.setAlpha(0);
            t.setTranslationY(theme.px(16));
            t.animate().alpha(1).translationY(0).setDuration(Motion.FAST).setInterpolator(Motion.ENTER);
        }
        // Le temps de lire, plus long si l'utilisateur l'a demandé.
        android.view.accessibility.AccessibilityManager a = getContext().getSystemService(android.view.accessibility.AccessibilityManager.class);
        t.postDelayed(() -> dismiss(t), a.getRecommendedTimeoutMillis(4000 + 40 * text.length(), android.view.accessibility.AccessibilityManager.FLAG_CONTENT_TEXT));
    }

    private void dismiss(TextView t) {
        if (message == t) {
            message = null;
        }
        if (t.getParent() == this) {
            removeView(t);
        }
    }

    /** La barre de navigation affichée, s'il y en a une. */
    private static View bottomBar(View v) {
        if (v.getVisibility() != VISIBLE) {
            return null;
        }
        if (v.getTag() instanceof Node && ((Node) v.getTag()).isNavigationBar()) {
            return v;
        }
        if (v instanceof android.view.ViewGroup) {
            for (int i = ((android.view.ViewGroup) v).getChildCount() - 1; i >= 0; i--) {
                View found = bottomBar(((android.view.ViewGroup) v).getChildAt(i));
                if (found != null) {
                    return found;
                }
            }
        }
        return null;
    }

    // ── Retour ──────────────────────────────────────────────────────────

    boolean wantsBack() {
        return drawerOpen || searching || back != null;
    }

    boolean handleBack() {
        if (drawerOpen) {
            openDrawer(false);
        } else if (searching) {
            search(false);
        } else if (back != null) {
            node.emit("BackRequested");
        } else {
            return false;
        }
        return true;
    }

    // ── Place disponible ────────────────────────────────────────────────

    void setInsets(Insets safe, int keyboard) {
        this.safe = safe;
        this.keyboard = keyboard;
        applyInsets();
        // Même sans changement de taille, le contenu doit être prévenu.
        content.requestLayout();
    }

    private void applyInsets() {
        // Barre du haut : 64 dp sous la barre d'état.
        int edge = theme.px(Theme.expressive ? 12 : 4);
        bar.setPadding(safe.left + edge, safe.top + theme.px(8), safe.right + edge, theme.px(8));
        bar.setMinimumHeight(safe.top + theme.px(64));
        int top = barVisible() ? 0 : safe.top;
        side.setPadding(safe.left, top, 0, safe.bottom);
        drawer.setPadding(safe.left, safe.top, 0, safe.bottom);
    }

    @Override
    protected void onSizeChanged(int w, int h, int oldw, int oldh) {
        super.onSizeChanged(w, h, oldw, oldh);
        boolean now = theme.dp(w) >= WIDE;
        if (now != wide) {
            wide = now;
            post(this::refresh);
        }
    }

    private int orientation() {
        int r = getDisplay() == null ? Surface.ROTATION_0 : getDisplay().getRotation();
        if (getWidth() > getHeight()) {
            return r == Surface.ROTATION_270 ? 3 : 1;
        }
        return r == Surface.ROTATION_180 ? 2 : 0;
    }

    /** La barre de navigation descend jusqu'au bord, sous celle du système. */
    @Override
    protected void dispatchDraw(android.graphics.Canvas c) {
        if (tabs != null && tabs.isShown() && !Theme.expressive) {
            int[] at = new int[2], here = new int[2];
            tabs.getLocationInWindow(at);
            getLocationInWindow(here);
            under.setColor(theme.container);
            c.drawRect(0, at[1] - here[1] + tabs.getHeight(), getWidth(), getHeight(), under);
        }
        super.dispatchDraw(c);
    }

    private final android.graphics.Paint under = new android.graphics.Paint();

    private void reportMetrics() {
        View bar = bottomBar(content);
        if (bar != tabs) {
            tabs = bar;
            invalidate();
        }
        if (content.getWidth() == 0 || content.getHeight() == 0) {
            return;
        }
        double w = theme.dp(content.getWidth()), h = theme.dp(content.getHeight());
        String size = w + "x" + h;
        if (!size.equals(reportedSize)) {
            reportedSize = size;
            node.emit("Resized", w, h);
        }
        // Seulement ce qui recouvre le contenu : la barre et le volet
        // permanent absorbent leur bord.
        Object[] m = {
            w, h, orientation(), barVisible() ? 0.0 : theme.dp(safe.top), theme.dp(safe.right), theme.dp(safe.bottom),
            permanent() ? 0.0 : theme.dp(safe.left), theme.dp(keyboard),
        };
        String key = java.util.Arrays.toString(m);
        if (!key.equals(reported)) {
            reported = key;
            node.emit("ScreenChanged", m);
            if (keyboard > 0) {
                // L'application vient de réduire son contenu : garder le
                // champ actif visible une fois la nouvelle mise en page faite.
                postDelayed(this::revealFocus, 50);
            }
        }
    }

    private void revealFocus() {
        View f = content.findFocus();
        if (f != null) {
            f.requestRectangleOnScreen(new android.graphics.Rect(0, 0, f.getWidth(), Math.min(f.getHeight(), theme.px(120))), false);
        }
    }
}
