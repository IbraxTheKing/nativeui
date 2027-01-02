package ax.ibr.nativeui;

import android.app.Activity;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Handler;
import android.os.Looper;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.widget.EditText;
import android.widget.PopupMenu;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Une application NativeUI dans son activité : applique les mutations reçues
 * de Rust et lui renvoie les événements. Tout se passe sur le thread UI, sauf
 * {@link #wake}.
 */
public final class Host {
    final Activity activity;
    final LayerPane root;
    final Services services;
    Theme theme;
    /** Dernier menu ouvert (tests). */
    PopupMenu lastMenu;
    BackCallback back;

    private final Handler handler = new Handler(Looper.getMainLooper());
    /** Dans l'ordre de création. */
    private final Map<Long, Node> nodes = new LinkedHashMap<>();
    private final Map<Long, Runnable> timers = new HashMap<>();
    /** Fenêtres montrées, la plus récente à la fin. */
    private final List<Node> windows = new ArrayList<>();
    private Insets safe = Insets.NONE;
    private int keyboard;
    private String scheme = "System";
    private Integer accent;
    private String look = "";
    private boolean running;

    /** Dernier élément touché : la page qu'il ouvre en sort. */
    private Motion.Origin origin;
    /** Grands titres posés dans les pages : la barre du haut ne les répète pas. */
    final java.util.Set<Node> headlines = new java.util.HashSet<>();

    Host(Activity activity) {
        this.activity = activity;
        Theme.expressive = false;
        theme = new Theme(activity, scheme, null);
        look = look();
        services = new Services(this);
        root = new LayerPane(activity);
        root.setOnApplyWindowInsetsListener((v, i) -> {
            safe = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            keyboard = i.getInsets(WindowInsets.Type.ime()).bottom;
            for (Node w : windows) {
                w.window.setInsets(safe, keyboard);
            }
            return WindowInsets.CONSUMED;
        });
        root.getViewTreeObserver().addOnGlobalFocusChangeListener((old, now) -> focusMoved(now));
        systemBars();
    }

    // ── Focus clavier ───────────────────────────────────────────────────

    private View focused;
    private boolean focusAsked;
    private final Map<Long, Long> lastFocus = new HashMap<>();

    /** Relu au tour suivant : Android passe par « aucun » entre deux vues. */
    void focusMoved(View now) {
        focused = now;
        if (focusAsked) {
            return;
        }
        focusAsked = true;
        handler.post(() -> {
            focusAsked = false;
            Node top = top();
            if (top == null) {
                return;
            }
            Node found = null;
            View v = focused != null && focused.isFocused() ? focused : root.findFocus();
            while (v != null && found == null) {
                if (v.getTag() instanceof Node && alive((Node) v.getTag())) {
                    found = (Node) v.getTag();
                }
                v = v.getParent() instanceof View ? (View) v.getParent() : null;
            }
            Long id = found == null || found == top ? null : found.id;
            if (!java.util.Objects.equals(lastFocus.put(top.id, id), id)) {
                top.emit("KeyboardFocus", id);
            }
        });
    }

    /** Vue de l'application dans un emplacement {@code Native}. */
    public void embed(long id, View v) {
        nodes.get(id).embed(v);
    }

    /** Appelée par {@code nativeui_jni} quand l'activité est prête. */
    public void main() {
        ((NativeUiActivity) activity).main();
    }

    void start() {
        running = true;
        Native.start(this);
    }

    void destroy() {
        if (!running) {
            return;
        }
        Native.stop();
        running = false;
        for (Node n : nodes.values()) {
            if (n.popup != null) {
                n.popup.dismissQuietly();
            }
        }
        services.destroy();
        handler.removeCallbacksAndMessages(null);
        timers.clear();
    }

    // ── Vers Rust ───────────────────────────────────────────────────────

    void emit(String name, long id, Object... args) {
        if (!running) {
            return;
        }
        JSONArray a = Node.array(name, id);
        for (Object o : args) {
            a.put(o == null ? JSONObject.NULL : o);
        }
        Native.event(a.toString());
    }

    void reply(long token, Object value) {
        if (running) {
            // `[valeur]` : un tableau JSON contient n'importe quelle valeur.
            String s = Node.array(value).toString();
            Native.reply(token, s.substring(1, s.length() - 1));
        }
    }

    void later(Runnable r) {
        handler.post(r);
    }

    /** Appelée par {@code Dispatcher::invoke}, depuis n'importe quel thread. */
    public void wake() {
        handler.post(() -> {
            if (running) {
                Native.drain();
            }
        });
    }

    // ── Mutations ───────────────────────────────────────────────────────

    Node node(long id) {
        return nodes.get(id);
    }

    boolean alive(Node n) {
        return running && nodes.get(n.id) == n;
    }

    /** Faux si la propriété n'existe pas pour ce type de widget. */
    public boolean apply(String json, byte[] blob) throws JSONException {
        JSONArray m = new JSONArray(json);
        long id = m.getLong(1);
        Node n = nodes.get(id);
        switch (m.getString(0)) {
            case "create": nodes.put(id, new Node(this, id, m.getString(2), m.getBoolean(3))); break;
            case "set": return n == null || n.set(m.getString(2), m.get(3), blob);
            case "insert": {
                Node child = nodes.get(m.getLong(2));
                if (n != null && child != null) {
                    n.insert(child, m.getInt(3));
                }
                break;
            }
            case "remove": {
                Node child = nodes.get(m.getLong(2));
                if (n != null && child != null) {
                    n.remove(child);
                }
                break;
            }
            case "destroy":
                if (n != null) {
                    close(n);
                    n.destroy();
                    headlines.remove(n);
                    nodes.remove(id);
                }
                break;
            case "present":
                if (n != null) {
                    present(n);
                }
                break;
            case "close":
                if (n != null) {
                    close(n);
                }
                break;
            default: throw new IllegalArgumentException(json);
        }
        return true;
    }

    private void present(Node n) {
        if (n.popup != null) {
            n.popup.present();
        } else if (n.window != null) {
            windows.remove(n);
            windows.add(n);
            root.removeView(n.view);
            root.addView(n.view);
            n.window.setInsets(safe, keyboard);
            showTop();
        }
    }

    private void close(Node n) {
        if (n.popup != null) {
            n.popup.dismissQuietly();
        } else if (windows.remove(n)) {
            root.removeView(n.view);
            showTop();
        }
    }

    /** Une fenêtre recouverte sort de la mise en page et de l'accessibilité. */
    private void showTop() {
        for (int i = 0; i < windows.size(); i++) {
            windows.get(i).view.setVisibility(i == windows.size() - 1 ? View.VISIBLE : View.GONE);
        }
        updateBack();
    }

    private Node top() {
        return windows.isEmpty() ? null : windows.get(windows.size() - 1);
    }

    // ── Activité ────────────────────────────────────────────────────────

    boolean handleBack() {
        Node top = top();
        if (top == null) {
            return false;
        }
        if (top.window.handleBack()) {
            return true;
        }
        if (windows.size() > 1) {
            top.emit("CloseRequested");
            return true;
        }
        return false;
    }

    void updateBack() {
        Node top = top();
        if (back != null) {
            back.set(top != null && (windows.size() > 1 || top.window.wantsBack()));
        }
    }

    void focusChanged(boolean focused) {
        Node top = top();
        if (top != null) {
            top.emit("WindowActivated", focused);
        }
    }

    boolean shortcut(KeyEvent e) {
        Node top = top();
        String s = Keys.shortcut(e);
        return top != null && s != null && top.window.shortcut(s);
    }

    /** Ce qui oblige à reconstruire les vues. */
    private String look() {
        Configuration c = activity.getResources().getConfiguration();
        return Theme.expressive + " " + theme.dark + " " + theme.accent + " " + c.densityDpi + " " + c.fontScale + " " + c.getLocales() + " " + c.getLayoutDirection();
    }

    void configurationChanged() {
        restyle();
    }

    private void restyle() {
        theme = new Theme(activity, scheme, accent);
        String now = look();
        if (!now.equals(look)) {
            look = now;
            rebuild();
            systemBars();
            JSONArray a = appearance();
            emit("Appearance", 0, a.opt(0), a.opt(1), a.opt(2), a.opt(3));
        }
    }

    void setExpressive() {
        if (!Theme.expressive) {
            Theme.expressive = true;
            restyle();
        }
    }

    void touched(Motion.Origin o) {
        origin = o;
    }

    /** L'élément touché à l'instant, s'il est dans la page donnée. */
    Motion.Origin origin(Node page) {
        Motion.Origin o = origin;
        origin = null;
        if (o == null || android.os.SystemClock.uptimeMillis() - o.time > 1000) {
            return null;
        }
        for (Node n = o.node; n != null; n = n.parent) {
            if (n == page) {
                return o;
            }
        }
        return null;
    }

    void setScheme(String scheme) {
        this.scheme = scheme;
        restyle();
    }

    void setAccent(Integer accent) {
        this.accent = accent;
        restyle();
    }

    JSONArray appearance() {
        return Node.array(theme.dark, theme.accent, theme.reducedMotion, theme.highContrast);
    }

    private void rebuild() {
        View focus = root.findFocus();
        Node focused = focus != null && focus.getTag() instanceof Node ? (Node) focus.getTag() : null;
        int cursor = focus instanceof EditText ? ((EditText) focus).getSelectionEnd() : -1;
        List<Node> popups = new ArrayList<>();
        for (Node n : nodes.values()) {
            if (n.popup != null && n.popup.shown()) {
                popups.add(n);
            }
        }
        root.removeAllViews();
        List<Node> all = new ArrayList<>(nodes.values());
        for (Node n : all) {
            n.recreate();
        }
        for (Node n : all) {
            n.reattach();
        }
        for (Node w : new ArrayList<>(windows)) {
            present(w);
        }
        for (Node p : popups) {
            later(() -> {
                if (alive(p)) {
                    p.popup.present();
                }
            });
        }
        if (focused != null) {
            focused.view.requestFocus();
            if (cursor >= 0) {
                ((EditText) focused.view).setSelection(cursor);
            }
        }
    }

    private void systemBars() {
        activity.getWindow().getDecorView().setBackgroundColor(theme.background);
        activity.getWindow().setStatusBarColor(0);
        activity.getWindow().setNavigationBarColor(0);
        // La barre de navigation de l'application se prolonge dessous : pas de voile gris.
        activity.getWindow().setNavigationBarContrastEnforced(false);
        WindowInsetsController c = activity.getWindow().getInsetsController();
        if (c != null) {
            int light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            c.setSystemBarsAppearance(theme.dark ? 0 : light, light);
        }
    }

    // ── Minuteurs ───────────────────────────────────────────────────────

    void startTimer(long token, long interval) {
        Runnable r = new Runnable() {
            @Override
            public void run() {
                if (running && timers.get(token) == this) {
                    if (Native.timer(token)) {
                        handler.postDelayed(this, interval);
                    } else {
                        timers.remove(token);
                    }
                }
            }
        };
        timers.put(token, r);
        handler.postDelayed(r, interval);
    }

    void stopTimer(long token) {
        Runnable r = timers.remove(token);
        if (r != null) {
            handler.removeCallbacks(r);
        }
    }

    // ── Services et extensions natives ──────────────────────────────────

    /** Réponse : {@code [valeur]} ou {@code {"error": "…"}}. */
    public String call(String json) throws JSONException {
        JSONArray a = new JSONArray(json);
        try {
            return Node.array(services.call(a.getString(0), a.isNull(1) ? null : a.get(1))).toString();
        } catch (Services.Refused e) {
            return new JSONObject().put("error", e.getMessage()).toString();
        }
    }

    public Activity activity() {
        return activity;
    }

    public View view(long id) {
        Node n = nodes.get(id);
        return n == null ? null : n.view;
    }
}
