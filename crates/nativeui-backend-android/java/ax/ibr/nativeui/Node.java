package ax.ibr.nativeui;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.text.Editable;
import android.text.InputType;
import android.text.Spannable;
import android.text.SpannableStringBuilder;
import android.text.TextWatcher;
import android.text.method.LinkMovementMethod;
import android.text.method.PasswordTransformationMethod;
import android.text.style.BackgroundColorSpan;
import android.text.style.StrikethroughSpan;
import android.text.style.StyleSpan;
import android.text.style.TypefaceSpan;
import android.text.style.URLSpan;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.inputmethod.EditorInfo;
import android.widget.AdapterView;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.CompoundButton;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.ProgressBar;
import android.widget.SeekBar;
import android.widget.Spinner;
import android.widget.Switch;
import android.widget.TextView;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Un widget : ses propriétés, ses enfants et sa vue. Les propriétés sont
 * gardées pour pouvoir reconstruire la vue quand le thème, la taille des
 * polices ou la densité change ; ce que fait l'utilisateur les met à jour.
 */
final class Node {
    final Host host;
    final long id;
    final String kind;
    final boolean horizontal;
    final List<Node> children = new ArrayList<>();
    Node parent;
    View view;
    /** Vue qui reçoit la saisie, quand ce n'est pas {@link #view}. */
    private View inner;
    private Pane.Lp lp;
    /** Contenu d'une fenêtre, d'un dialogue ou d'une bulle. */
    WindowView window;
    Popup popup;

    private final Map<String, Object> props = new LinkedHashMap<>();
    private final Map<String, byte[]> blobs = new LinkedHashMap<>();
    /** Classes natives : « fab », « medium », « headline », « shape-… », « group-… ». */
    private final Set<String> classes = new HashSet<>();
    /** Modification venue de l'application : ne pas la renvoyer. */
    private boolean quiet;
    private Theme theme;

    Node(Host host, long id, String kind, boolean horizontal) {
        this.host = host;
        this.id = id;
        this.kind = kind;
        this.horizontal = horizontal;
        build();
    }

    // ── Événements ──────────────────────────────────────────────────────

    void emit(String name, Object... args) {
        host.emit(name, id, args);
    }

    /** L'utilisateur a changé une valeur : la garder et la signaler. */
    private void changed(String prop, Object value, String event, Object... args) {
        if (!quiet) {
            props.put(prop, value);
            emit(event, args);
        }
    }

    /** Un canevas et une liste le demandent toujours à l'application. */
    boolean hasContextMenu() {
        return view instanceof CanvasView || view instanceof Rows || props.get("ContextMenu") instanceof JSONObject;
    }

    /** Appui long : emporter les fichiers du widget, sinon son menu. */
    void longPress(float x, float y, Integer row, View shadow) {
        if (!(drag != null && drag.carries() && drag.begin(x, y, row, shadow)) && hasContextMenu()) {
            contextMenu(x, y, row);
        }
    }

    private Drag drag;

    private Drag drag() {
        if (drag == null) {
            drag = new Drag(this, view, theme);
        }
        return drag;
    }

    boolean acceptDrops(boolean on) {
        if (on || drag != null) {
            drag().accepts = on;
        }
        return true;
    }

    /** Faux si le manifeste ne déclare pas {@link SharedFiles}. */
    boolean dragFiles(JSONArray files) {
        if (files.length() > 0 || drag != null) {
            drag().setFiles(files);
            longPressable();
        }
        return files.length() == 0 || SharedFiles.authority(theme.context) != null;
    }

    private void longPressable() {
        // Ces vues reconnaissent déjà l'appui long.
        if (view instanceof CanvasView || view instanceof Rows) {
            return;
        }
        boolean on = props.get("ContextMenu") instanceof JSONObject || drag != null && drag.carries();
        view.setOnLongClickListener(on ? w -> {
            longPress(w.getWidth() / 2f, w.getHeight() / 2f, null, w);
            return true;
        } : null);
        view.setLongClickable(on);
    }

    void contextMenu(float x, float y, Integer row) {
        Object menu = props.get("ContextMenu");
        if (menu instanceof JSONObject) {
            Popup.menu(this, view, (JSONObject) menu, x, y);
        } else {
            emit("ContextMenuRequested", row, theme.dp(x), theme.dp(y));
        }
    }

    /** Contacts bruts, si l'application les a demandés. */
    boolean touches(View v, MotionEvent e) {
        if (!Boolean.TRUE.equals(props.get("ReportTouch"))) {
            return false;
        }
        int action = e.getActionMasked();
        switch (action) {
            case MotionEvent.ACTION_DOWN:
                v.requestFocus();
                // Le geste appartient au widget, pas au défilement autour.
                v.getParent().requestDisallowInterceptTouchEvent(true);
                touch(e, 0, e.getActionIndex());
                break;
            case MotionEvent.ACTION_POINTER_DOWN: touch(e, 0, e.getActionIndex()); break;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_POINTER_UP: touch(e, 2, e.getActionIndex()); break;
            case MotionEvent.ACTION_MOVE:
            case MotionEvent.ACTION_CANCEL:
                for (int i = 0; i < e.getPointerCount(); i++) {
                    touch(e, action == MotionEvent.ACTION_MOVE ? 1 : 3, i);
                }
                break;
            default:
        }
        return true;
    }

    private void touch(MotionEvent e, int phase, int index) {
        emit("Touch", e.getPointerId(index), phase, theme.dp(e.getX(index)), theme.dp(e.getY(index)), e.getEventTime());
    }

    // ── Création ────────────────────────────────────────────────────────

    private void build() {
        theme = host.theme;
        Context c = theme.context;
        inner = null;
        drag = null;
        // Configurer un champ (`setSingleLine`) fait croire à une saisie, qui
        // effacerait la valeur gardée.
        quiet = true;
        view = create(c);
        quiet = false;
        lp = new Pane.Lp();
        lp.node = this;
        view.setTag(this);
        view.setLayoutParams(lp);
        // Étiquettes (`labelFor`) et restauration de la sélection.
        if (view.getId() == View.NO_ID) {
            view.setId(View.generateViewId());
        }
        if (view instanceof CanvasView) {
            host.later(() -> {
                if (host.alive(this)) {
                    ((CanvasView) view).start();
                }
            });
        }
        if (kind.equals("Card")) {
            background();
        }
        lpDefaults();
        if (classes.contains("headline")) {
            Theme.style((TextView) view, "LargeTitle");
            view.setAccessibilityHeading(true);
        }
    }

    private void lpDefaults() {
        switch (kind) {
            case "Badge": lp.align("Start", "Center"); break;
            case "Segmented": lp.align("Center", "Center"); break;
            case "Switch":
            case "ProgressBar":
            case "Spinner":
            case "ComboBox": lp.valign = "Center"; break;
            default:
        }
        switch (kind) {
            case "ProgressBar":
            case "Slider":
            case "LineEdit":
            case "PasswordField":
            case "SearchField": lp.minWidth = theme.px(120); break;
            case "TextEdit": lp.minHeight = theme.px(96); break;
            default:
        }
    }

    private View create(Context c) {
        switch (kind) {
            case "Window": {
                window = new WindowView(this, theme);
                return window;
            }
            case "Dialog":
            case "Popover": {
                popup = new Popup(this, theme);
                return popup.content;
            }
            case "Box":
            case "Card": return new BoxPane(c, horizontal);
            case "Grid": return new GridPane(c);
            case "Flow": return new FlowPane(c);
            case "Stack":
            case "Overlay":
            case "Spacer": return new LayerPane(c);
            case "ScrollArea": return new ScrollBox(c);
            case "Splitter":
                return new SplitPane(c, theme, horizontal, px -> changed("SplitPosition", (int) Math.round(theme.dp(px)), "SplitMoved", theme.dp(px)));
            case "TabView": return new TabsPane(c, this, theme);
            case "Expander": return new ExpanderPane(c, theme, open -> changed("Expanded", open, "Toggled", open));
            case "InfoBar": return new InfoPane(c, this, theme);
            case "Label": {
                TextView t = text(c);
                t.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
                t.setMaxLines(1);
                t.setEllipsize(android.text.TextUtils.TruncateAt.END);
                return t;
            }
            case "RichText": {
                TextView t = text(c);
                t.setLinkTextColor(theme.accent);
                t.setTextIsSelectable(true);
                t.setMovementMethod(LinkMovementMethod.getInstance());
                return t;
            }
            case "Badge": {
                TextView t = text(c);
                Theme.style(t, "Caption");
                t.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
                t.setPadding(theme.px(8), theme.px(2), theme.px(8), theme.px(2));
                t.setGravity(Gravity.CENTER);
                badge(theme, t, "Neutral");
                return t;
            }
            case "Button": {
                Button b = new Button(c, null, 0, 0);
                b.setAllCaps(false);
                b.setGravity(Gravity.CENTER);
                b.setSingleLine(true);
                b.setFocusable(true);
                b.setClickable(true);
                b.setCompoundDrawablePadding(0);
                button(b);
                b.setOnClickListener(v -> {
                    Object menu = props.get("ButtonMenu");
                    if (menu instanceof JSONObject) {
                        Popup.menu(this, v, (JSONObject) menu, -1, -1);
                    } else {
                        emit("Clicked");
                    }
                });
                return b;
            }
            case "LineEdit":
            case "PasswordField":
            case "SearchField": return field(c);
            case "TextEdit": {
                EditText e = edit(c);
                e.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
                e.setSingleLine(false);
                e.setGravity(Gravity.TOP | Gravity.START);
                ScrollBox.ownScrolling(e);
                return e;
            }
            case "Switch": {
                Switch s = new Switch(c);
                SwitchParts.dress(s, theme);
                s.setOnCheckedChangeListener(this::toggled);
                return s;
            }
            case "CheckBox": {
                CheckBox b = new CheckBox(c);
                b.setTextColor(theme.enabled(theme.text));
                b.setButtonTintList(theme.checkable(theme.accent, theme.dim));
                b.setOnCheckedChangeListener(this::toggled);
                return b;
            }
            case "ProgressBar": {
                ProgressBar p = new ProgressBar(c, null, android.R.attr.progressBarStyleHorizontal);
                p.setMax(10000);
                p.setProgressDrawable(theme.bar(4));
                p.setMinHeight(theme.px(4));
                p.setMaxHeight(theme.px(4));
                return p;
            }
            case "Spinner": {
                ProgressBar p = new ProgressBar(c, null, android.R.attr.progressBarStyleSmall);
                p.setIndeterminateTintList(ColorStateList.valueOf(theme.accent));
                return p;
            }
            case "Slider": {
                SeekBar s = new SeekBar(c);
                // Piste épaisse et poignée en trait : le curseur de Material 3.
                s.setProgressDrawable(theme.bar(16));
                s.setMinHeight(theme.px(16));
                s.setMaxHeight(theme.px(16));
                GradientDrawable handle = theme.shape(theme.accent, 2);
                handle.setSize(theme.px(4), theme.px(44));
                s.setThumb(handle);
                s.setSplitTrack(false);
                s.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
                    @Override
                    public void onProgressChanged(SeekBar bar, int progress, boolean user) {
                        if (user) {
                            double v = range[0] + progress * range[2];
                            changed("Value", Math.min(v, range[1]), "ValueChanged", Math.min(v, range[1]));
                        }
                    }

                    @Override
                    public void onStartTrackingTouch(SeekBar bar) {}

                    @Override
                    public void onStopTrackingTouch(SeekBar bar) {}
                });
                return s;
            }
            case "NumberField": return new NumberPane(c, theme, v -> changed("Value", v, "ValueChanged", v));
            case "Icon":
            case "Image": {
                ImageView i = new ImageView(c);
                i.setScaleType(kind.equals("Icon") ? ImageView.ScaleType.CENTER : ImageView.ScaleType.FIT_CENTER);
                i.setAdjustViewBounds(true);
                return i;
            }
            case "ComboBox": return combo(c);
            case "Segmented": {
                BoxPane p = new BoxPane(c, true);
                p.homogeneous = true;
                p.setBackground(theme.shape(Color.TRANSPARENT, 20));
                p.setForeground(theme.outlined(Color.TRANSPARENT, 20, theme.outline, 1));
                p.setClipToOutline(true);
                return p;
            }
            case "ItemList": return new ListBox(c, this, theme);
            case "Tree": return new TreeBox(c, this, theme);
            case "Separator": {
                // Une vue simple prend toute la place offerte : ici, son minimum.
                View v = new View(c) {
                    @Override
                    protected void onMeasure(int w, int h) {
                        setMeasuredDimension(resolveSize(getSuggestedMinimumWidth(), w), resolveSize(getSuggestedMinimumHeight(), h));
                    }
                };
                v.setBackgroundColor(theme.divider);
                v.setMinimumWidth(Math.max(1, theme.px(1)));
                v.setMinimumHeight(Math.max(1, theme.px(1)));
                return v;
            }
            case "DatePicker": return new DateButton(c, this, theme);
            case "Native": {
                LayerPane p = new LayerPane(c);
                if (embedded != null) {
                    embed(p, embedded);
                }
                return p;
            }
            case "Canvas": return new CanvasView(c, this, theme);
            default: throw new IllegalArgumentException("type de widget inconnu : " + kind);
        }
    }

    void dateChanged(int year, int month, int day) {
        changed("Date", array(year, month, day), "DateChanged", year, month, day);
    }

    void selectionChanged(Integer index) {
        changed("SelectedIndex", index, "SelectionChanged", index);
    }

    void pageChanged(int index) {
        changed("CurrentPage", index, "SelectionChanged", index);
    }

    void treeSelected(long item) {
        changed("SelectedItem", item, "TreeSelected", item);
    }

    void remember(String prop, Object value) {
        props.put(prop, value);
    }

    static JSONArray array(Object... values) {
        JSONArray a = new JSONArray();
        for (Object v : values) {
            a.put(v == null ? JSONObject.NULL : v);
        }
        return a;
    }

    private void toggled(CompoundButton b, boolean on) {
        changed("Checked", on, "Toggled", on);
    }

    private TextView text(Context c) {
        TextView t = new TextView(c);
        t.setTextColor(theme.enabled(theme.text));
        Theme.style(t, "Body");
        return t;
    }

    static void badge(Theme theme, TextView t, String tone) {
        int color, fill;
        switch (tone) {
            case "Error": color = theme.onErrorContainer; fill = theme.errorContainer; break;
            case "Success":
            case "Warning":
                color = theme.tone(tone, theme.text);
                fill = Theme.alpha(color, 36);
                break;
            case "Accent": color = theme.onPrimaryContainer; fill = theme.primaryContainer; break;
            default: color = theme.onSecondaryContainer; fill = theme.secondaryContainer; break;
        }
        t.setTextColor(color);
        t.setBackground(theme.shape(fill, 8));
    }

    private EditText edit(Context c) {
        EditText e = new EditText(c, null, 0, 0);
        e.setFocusable(true);
        e.setFocusableInTouchMode(true);
        e.setClickable(true);
        e.setTextColor(theme.enabled(theme.text));
        e.setHintTextColor(theme.dim);
        e.setHighlightColor(Theme.alpha(theme.accent, 80));
        e.setPadding(theme.px(16), theme.px(12), theme.px(16), theme.px(12));
        fieldBackground(e, false);
        Theme.style(e, "Body");
        e.setTextSize(16);
        e.setOnFocusChangeListener((v, focused) -> fieldBackground(e, focused));
        e.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                changed("Text", s.toString(), "TextChanged", s.toString());
            }
        });
        return e;
    }

    private void fieldBackground(EditText e, boolean focused) {
        if (Boolean.FALSE.equals(props.get("Framed"))) {
            e.setBackground(null);
            return;
        }
        // Recherche : une barre pleine et ronde. Ailleurs : un champ à contour.
        e.setBackground(kind.equals("SearchField")
                ? theme.shape(theme.high, 28)
                : theme.outlined(Color.TRANSPARENT, 4, focused ? theme.accent : theme.outline, focused ? 2 : 1));
    }

    private EditText field(Context c) {
        EditText e = edit(c);
        e.setSingleLine(true);
        e.setMinHeight(theme.px(56));
        e.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
        keyboard(e, "Text", "Default");
        if (kind.equals("SearchField")) {
            e.setCompoundDrawablesRelative(IconDrawable.of(theme, "search", 24, theme.dim), null, null, null);
            e.setCompoundDrawablePadding(theme.px(16));
        }
        e.setOnEditorActionListener((v, action, key) -> {
            // Une touche Entrée physique arrive deux fois (appui, relâchement).
            if (key == null || key.getAction() == android.view.KeyEvent.ACTION_DOWN) {
                emit("Activated");
            }
            // Faux : Android ferme alors le clavier (« OK », « Aller ») ou
            // passe au champ suivant, sauf si l'application vient de le faire.
            return key != null || action == EditorInfo.IME_ACTION_NEXT && !v.isFocused();
        });
        return e;
    }

    private void keyboard(EditText e, String input, String action) {
        int type;
        switch (input) {
            case "Number": type = InputType.TYPE_CLASS_NUMBER; break;
            case "Decimal": type = InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL | InputType.TYPE_NUMBER_FLAG_SIGNED; break;
            case "Phone": type = InputType.TYPE_CLASS_PHONE; break;
            case "Email": type = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS; break;
            case "Url": type = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI; break;
            default: type = InputType.TYPE_CLASS_TEXT; break;
        }
        boolean password = kind.equals("PasswordField");
        if (password) {
            type = type == InputType.TYPE_CLASS_NUMBER ? type | InputType.TYPE_NUMBER_VARIATION_PASSWORD : InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD;
        }
        // `setInputType` change la police et la transformation du texte.
        Typeface face = e.getTypeface();
        // Le type numérique d'Android refuse les autres caractères, alors que
        // `Prop::Keyboard` n'est qu'une indication : garder l'écouteur libre.
        e.setRawInputType(type);
        if (password) {
            e.setTransformationMethod(PasswordTransformationMethod.getInstance());
        }
        e.setTypeface(face);
        int ime;
        switch (action) {
            case "Done": ime = EditorInfo.IME_ACTION_DONE; break;
            case "Next": ime = EditorInfo.IME_ACTION_NEXT; break;
            case "Go": ime = EditorInfo.IME_ACTION_GO; break;
            case "Search": ime = EditorInfo.IME_ACTION_SEARCH; break;
            case "Send": ime = EditorInfo.IME_ACTION_SEND; break;
            default: ime = kind.equals("SearchField") ? EditorInfo.IME_ACTION_SEARCH : EditorInfo.IME_ACTION_UNSPECIFIED; break;
        }
        e.setImeOptions(ime | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
    }

    private Spinner combo(Context c) {
        Spinner s = new Spinner(c, Spinner.MODE_DROPDOWN);
        s.setMinimumHeight(theme.px(56));
        android.graphics.drawable.LayerDrawable box = new android.graphics.drawable.LayerDrawable(new Drawable[] {
            theme.outlined(Color.TRANSPARENT, 4, theme.outline, 1), IconDrawable.of(theme, "chevron-down", 20, theme.dim),
        });
        box.setLayerGravity(1, Gravity.END | Gravity.CENTER_VERTICAL);
        box.setLayerInsetEnd(1, theme.px(14));
        // La marge de l'icône ne vaut que pour elle.
        box.setPaddingMode(android.graphics.drawable.LayerDrawable.PADDING_MODE_STACK);
        s.setBackground(theme.ripple(box, 4));
        s.setPaddingRelative(theme.px(8), 0, theme.px(44), 0);
        s.setPopupBackgroundDrawable(theme.shape(theme.container, 4));
        s.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override
            public void onItemSelected(AdapterView<?> a, View v, int position, long row) {
                // Android prévient aussi des changements faits par le code,
                // et plus tard : comparer à la dernière valeur connue.
                if (!Integer.valueOf(position).equals(index("SelectedIndex"))) {
                    selectionChanged(position);
                }
            }

            @Override
            public void onNothingSelected(AdapterView<?> a) {}
        });
        return s;
    }

    // ── Propriétés ──────────────────────────────────────────────────────

    /** Actions ponctuelles : à ne pas rejouer en reconstruisant la vue. */
    private static boolean transientProp(String p) {
        return p.equals("Focus") || p.equals("PopupMenu") || p.equals("Toast") || p.equals("ScrollOffset") || p.equals("StackTransition");
    }

    boolean set(String prop, Object value, byte[] blob) throws JSONException {
        if (value == JSONObject.NULL) {
            value = null;
        }
        if (prop.equals("ListItemsSplice")) {
            JSONArray splice = (JSONArray) value;
            JSONArray items = splice((JSONArray) props.get("ListItems"), splice.getInt(0), splice.getInt(1), splice.getJSONArray(2));
            props.put("ListItems", items);
            Integer selected = index("SelectedIndex");
            if (view instanceof ListBox) {
                ((ListBox) view).setItems(items);
                return selected == null || apply("SelectedIndex", selected, null);
            }
            return false;
        }
        if (!transientProp(prop)) {
            // L'ordre compte à la reconstruction : la dernière demande gagne.
            props.remove(prop);
            props.put(prop, value);
            if (blob != null) {
                blobs.put(prop, blob);
            }
        }
        return apply(prop, value, blob);
    }

    private static JSONArray splice(JSONArray old, int index, int remove, JSONArray insert) throws JSONException {
        JSONArray out = new JSONArray();
        int n = old == null ? 0 : old.length();
        for (int i = 0; i < Math.min(index, n); i++) {
            out.put(old.get(i));
        }
        for (int i = 0; i < insert.length(); i++) {
            out.put(insert.get(i));
        }
        for (int i = index + remove; i < n; i++) {
            out.put(old.get(i));
        }
        return out;
    }

    private boolean apply(String prop, Object value, byte[] blob) throws JSONException {
        boolean before = quiet;
        quiet = true;
        try {
            return common(prop, value) || specific(prop, value, blob);
        } finally {
            quiet = before;
        }
    }

    Integer index(String prop) {
        Object v = props.get(prop);
        return v instanceof Number ? ((Number) v).intValue() : null;
    }

    private String str(String prop, String fallback) {
        Object v = props.get(prop);
        return v instanceof String ? (String) v : fallback;
    }

    private static int px(Theme theme, JSONArray a, int i) throws JSONException {
        return theme.px(a.getDouble(i));
    }

    private static double num(Object v) {
        return ((Number) v).doubleValue();
    }

    private int px(Object v) {
        return theme.px(num(v));
    }

    /** Propriétés qui ont le même sens pour tous les widgets. */
    private boolean common(String prop, Object v) throws JSONException {
        switch (prop) {
            case "Visible": {
                boolean on = (Boolean) v;
                if (parent != null && parent.kind.equals("Stack")) {
                    parent.showPage(false);
                } else {
                    view.setVisibility(on ? View.VISIBLE : View.GONE);
                }
                return true;
            }
            case "Enabled": enable(); return true;
            case "HExpand": lp.hexpand = (Boolean) v; view.requestLayout(); return true;
            case "VExpand": lp.vexpand = (Boolean) v; view.requestLayout(); return true;
            case "HAlign":
                lp.halign = (String) v;
                if (view instanceof TextView && !(view instanceof Button) && !(view instanceof EditText)) {
                    ((TextView) view).setGravity(Gravity.CENTER_VERTICAL | (v.equals("Center") ? Gravity.CENTER_HORIZONTAL : v.equals("End") ? Gravity.END : Gravity.START));
                }
                view.requestLayout();
                return true;
            case "VAlign": lp.valign = (String) v; view.requestLayout(); return true;
            case "Margins": {
                JSONArray m = (JSONArray) v;
                if (window != null) {
                    window.setContentMargins(px(theme, m, 0), px(theme, m, 1), px(theme, m, 2), px(theme, m, 3));
                    return true;
                }
                lp.top = px(theme, m, 0);
                lp.right = px(theme, m, 1);
                lp.bottom = px(theme, m, 2);
                lp.left = px(theme, m, 3);
                view.requestLayout();
                return true;
            }
            case "MinSize": {
                JSONArray s = (JSONArray) v;
                if (view instanceof FlowPane) {
                    ((FlowPane) view).itemWidth = Math.max(0, px(theme, s, 0));
                } else {
                    lp.minWidth = Math.max(0, px(theme, s, 0));
                    lp.minHeight = Math.max(0, px(theme, s, 1));
                }
                view.requestLayout();
                return true;
            }
            case "MaxWidth": lp.maxWidth = Math.max(0, px(v)); view.requestLayout(); return true;
            case "GridCell": {
                JSONArray c = (JSONArray) v;
                lp.cell = new int[] {Math.max(0, c.getInt(0)), Math.max(0, c.getInt(1)), Math.max(1, c.getInt(2)), Math.max(1, c.getInt(3))};
                view.requestLayout();
                return true;
            }
            case "Tooltip": view.setTooltipText(v.equals("") ? null : (String) v); return true;
            case "Opacity": view.setAlpha((float) Math.max(0, Math.min(1, num(v)))); return true;
            case "Translation": {
                JSONArray t = (JSONArray) v;
                view.setTranslationX((float) (t.getDouble(0) * theme.density));
                view.setTranslationY((float) (t.getDouble(1) * theme.density));
                return true;
            }
            case "Scale": {
                JSONArray s = (JSONArray) v;
                view.setScaleX((float) s.getDouble(0));
                view.setScaleY((float) s.getDouble(1));
                return true;
            }
            case "TransformOrigin": {
                float ox = (float) ((JSONArray) v).getDouble(0), oy = (float) ((JSONArray) v).getDouble(1);
                View w = view;
                w.addOnLayoutChangeListener((x, l, t, r, b, ol, ot, or, ob) -> pivot(w, ox, oy));
                pivot(w, ox, oy);
                return true;
            }
            case "ContextMenu":
                longPressable();
                return true;
            case "PopupMenu": {
                JSONArray p = (JSONArray) v;
                Popup.menu(this, view, p.getJSONObject(0), (float) (p.getDouble(1) * theme.density), (float) (p.getDouble(2) * theme.density));
                return true;
            }
            case "Clickable":
                if (!kind.equals("Button")) {
                    boolean on = (Boolean) v;
                    view.setOnClickListener(on ? w -> {
                        host.touched(new Motion.Origin(this, (float) (radius() * theme.density), fill()));
                        emit("Clicked");
                    } : null);
                    view.setClickable(on);
                    if (view instanceof CanvasView) {
                        ((CanvasView) view).setTile(on);
                    } else {
                        view.setFocusable(on);
                    }
                    if (on || view.getForeground() != null) {
                        foreground();
                    }
                    if (props.get("Background") != null || kind.equals("Card")) {
                        background();
                    }
                }
                return true;
            case "ReportTouch":
                if (!(view instanceof CanvasView)) {
                    view.setOnTouchListener((Boolean) v ? this::touches : null);
                }
                return true;
            case "Background":
            case "Border":
            case "CornerRadius":
            case "Tint":
                if (kind.equals("Window")) {
                    return prop.equals("Background") || prop.equals("Tint") ? window.setBackgroundTint((Number) v) : false;
                }
                background();
                return true;
            case "Focusable":
                if (view instanceof Pane && inner == null) {
                    return false;
                }
                (inner != null ? inner : view).setFocusable((Boolean) v);
                return true;
            case "Focus":
                host.later(() -> {
                    if (host.alive(this)) {
                        View f = inner != null ? inner : view;
                        f.requestFocus();
                        if (f.onCheckIsTextEditor()) {
                            f.getContext().getSystemService(android.view.inputmethod.InputMethodManager.class).showSoftInput(f, 0);
                        }
                    }
                });
                return true;
            // Aucun matériau n'est annoncé : seul `Solid` arrive ici.
            case "Material": return true;
            case "StyleClass": styleClass((String) v); return true;
            case "AccessibleName":
            case "AccessibleDescription":
            case "AccessibleRole":
            case "AccessibleState":
            case "AccessibleHidden":
            case "AccessibleLabelledBy": accessibility(); return true;
            case "Owner": return popup != null;
            default: return false;
        }
    }

    private static void pivot(View v, float ox, float oy) {
        v.setPivotX(v.getWidth() * ox);
        v.setPivotY(v.getHeight() * oy);
    }

    private double radius() {
        Object r = props.get("CornerRadius");
        return r != null ? num(r) : kind.equals("Card") ? Theme.expressive ? 28 : 12 : 8;
    }

    private void styleClass(String name) {
        classes.add(name);
        if (window != null) {
            if (name.equals("expressive")) {
                host.setExpressive();
            }
        } else if (kind.equals("Button")) {
            button((Button) view);
        } else if (name.equals("headline") && view instanceof TextView) {
            host.headlines.add(this);
            Theme.style((TextView) view, "LargeTitle");
            view.setAccessibilityHeading(true);
        } else if (name.startsWith("shape-") || name.startsWith("group-")) {
            background();
            if (view.isClickable()) {
                foreground();
            }
        }
    }

    /** Coins d'une boîte : un seul marqué (« shape-bl »), ou sa place dans un groupe. */
    private float[] radii() {
        double r = radius();
        if (classes.contains("group-first") || classes.contains("group-middle") || classes.contains("group-last")) {
            return theme.grouped(classes.contains("group-first"), classes.contains("group-last"));
        }
        return theme.radii(classes.contains("shape-tl") ? 8 : r, classes.contains("shape-tr") ? 8 : r, classes.contains("shape-br") ? 8 : r, classes.contains("shape-bl") ? 8 : r);
    }

    /** Les coins se resserrent sous le doigt : seulement ce qui se touche. */
    private float held() {
        return Theme.expressive && view.isClickable() ? theme.px(12) : -1;
    }

    /** Couleur d'un élément touché, d'où part la page qu'il ouvre. */
    private int fill() {
        for (Node n = this; n != null; n = n.parent) {
            Object c = n.props.get("Background") != null ? n.props.get("Background") : n.props.get("Tint");
            if (c != null) {
                return ((Number) c).intValue() | 0xFF000000;
            }
            if (n.kind.equals("Card")) {
                return Theme.expressive ? theme.container : theme.surface;
            }
        }
        return theme.background;
    }

    /** Onde et couche d'état d'un élément qui se touche. */
    private void foreground() {
        if (!view.isClickable()) {
            view.setForeground(null);
            return;
        }
        float[] r = kind.equals("Box") && role("Tab") ? theme.radii(Theme.expressive ? 24 : 16) : radii();
        view.setForeground(theme.ripple(null, r, held(), theme.text));
    }

    private void background() {
        if (kind.equals("Button") || view instanceof EditText || kind.equals("Badge")) {
            if (view instanceof Button) {
                button((Button) view);
            }
            return;
        }
        Object tint = props.get("Tint"), color = props.get("Background"), border = props.get("Border");
        Number fill = (Number) (color != null ? color : tint);
        GradientDrawable d = new Shape(theme, fill != null ? fill.intValue() : kind.equals("Card") ? Theme.expressive ? theme.container : theme.surface : Color.TRANSPARENT, radii(), held());
        // Carte « surélevée » : fond à peine teinté et ombre de niveau 1.
        view.setElevation(kind.equals("Card") && fill == null && border == null && !Theme.expressive ? theme.px(1) : 0);
        if (border instanceof JSONArray) {
            d.setStroke(theme.px(((JSONArray) border).optDouble(1)), ((JSONArray) border).optInt(0));
        }
        int l = view.getPaddingLeft(), t = view.getPaddingTop(), r = view.getPaddingRight(), b = view.getPaddingBottom();
        view.setBackground(d);
        view.setPadding(l, t, r, b);
        // Le contenu suit les coins arrondis (images, listes).
        view.setClipToOutline(props.get("CornerRadius") != null);
    }

    void enable() {
        boolean on = !Boolean.FALSE.equals(props.get("Enabled"));
        for (Node p = parent; p != null && on; p = p.parent) {
            on = !Boolean.FALSE.equals(p.props.get("Enabled"));
        }
        enableViews(view, on);
        for (Node c : children) {
            c.enable();
        }
    }

    /** Vues internes d'un widget composé ; les enfants ont leur propre état. */
    private void enableViews(View v, boolean on) {
        v.setEnabled(on);
        if (v instanceof ViewGroup && !(v instanceof AdapterView)) {
            ViewGroup g = (ViewGroup) v;
            for (int i = 0; i < g.getChildCount(); i++) {
                if (!(g.getChildAt(i).getTag() instanceof Node)) {
                    enableViews(g.getChildAt(i), on);
                }
            }
        }
    }

    // ── Accessibilité ───────────────────────────────────────────────────

    private void accessibility() {
        navigation();
        String name = str("AccessibleName", null), description = str("AccessibleDescription", null), role = str("AccessibleRole", "");
        JSONObject state = (JSONObject) props.get("AccessibleState");
        boolean hidden = Boolean.TRUE.equals(props.get("AccessibleHidden")) || role.equals("Presentation");
        view.setImportantForAccessibility(hidden ? View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS : name != null || !role.isEmpty() ? View.IMPORTANT_FOR_ACCESSIBILITY_YES : View.IMPORTANT_FOR_ACCESSIBILITY_AUTO);
        view.setAccessibilityHeading(role.startsWith("Heading"));
        Object labelledBy = props.get("AccessibleLabelledBy");
        if (labelledBy instanceof Number) {
            Node label = host.node(((Number) labelledBy).longValue());
            if (label != null) {
                label.view.setLabelFor(view.getId());
            }
        }
        view.setAccessibilityDelegate(new View.AccessibilityDelegate() {
            @Override
            public void onInitializeAccessibilityNodeInfo(View v, AccessibilityNodeInfo info) {
                super.onInitializeAccessibilityNodeInfo(v, info);
                if (name != null) {
                    // Un champ garde son texte lu ; son nom est son indication.
                    if (v instanceof EditText) {
                        info.setHintText(name);
                    } else {
                        info.setContentDescription(name);
                    }
                }
                if (description != null) {
                    info.setTooltipText(description);
                }
                String type = className(role);
                if (type != null) {
                    info.setClassName(type);
                }
                if (state != null) {
                    describe(info, state);
                }
            }
        });
    }

    private static void describe(AccessibilityNodeInfo info, JSONObject s) {
        if (!s.isNull("checked")) {
            info.setCheckable(true);
            info.setChecked(s.optBoolean("checked"));
        }
        if (!s.isNull("selected")) {
            info.setSelected(s.optBoolean("selected"));
        }
        if (!s.isNull("expanded")) {
            info.addAction(s.optBoolean("expanded") ? AccessibilityNodeInfo.AccessibilityAction.ACTION_COLLAPSE : AccessibilityNodeInfo.AccessibilityAction.ACTION_EXPAND);
        }
        info.setContentInvalid(s.optBoolean("invalid"));
        JSONArray text = s.optJSONArray("text");
        String said = text == null ? "" : text.optString(Locale.getDefault().getLanguage().equals("fr") ? 0 : 1);
        if (!said.isEmpty()) {
            // Remplace ce que le système dit d'une case : le redire avec.
            if (!s.isNull("checked")) {
                boolean fr = Locale.getDefault().getLanguage().equals("fr");
                String checked = s.optBoolean("checked") ? (fr ? "coché" : "checked") : (fr ? "non coché" : "not checked");
                said = checked + ", " + said;
            }
            info.setStateDescription(said);
        }
    }

    /** TalkBack déduit le rôle annoncé du nom de classe. */
    private static String className(String role) {
        switch (role) {
            case "Button":
            case "Link":
            case "MenuItem": return "android.widget.Button";
            case "CheckBox": return "android.widget.CheckBox";
            case "Switch": return "android.widget.Switch";
            case "RadioButton": return "android.widget.RadioButton";
            case "Image": return "android.widget.ImageView";
            case "List":
            case "Tree": return "android.widget.ListView";
            case "TabList": return "android.widget.TabWidget";
            case "TextInput":
            case "SearchInput":
            case "Document": return "android.widget.EditText";
            case "Slider": return "android.widget.SeekBar";
            case "ProgressBar": return "android.widget.ProgressBar";
            case "Dialog": return "android.app.Dialog";
            default: return null;
        }
    }

    // ── Propriétés propres à un type ────────────────────────────────────

    private double[] range = {0, 1, 0.01};

    private boolean specific(String prop, Object v, byte[] blob) throws JSONException {
        if (window != null) {
            return window.set(prop, v);
        }
        if (popup != null) {
            return popup.set(prop, v);
        }
        if (view instanceof NodeView) {
            return ((NodeView) view).set(prop, v);
        }
        switch (prop) {
            case "Spacing":
                if (view instanceof BoxPane) {
                    ((BoxPane) view).spacing = px(v);
                } else if (view instanceof GridPane) {
                    ((GridPane) view).rowSpacing = ((GridPane) view).columnSpacing = px(v);
                } else if (view instanceof FlowPane) {
                    ((FlowPane) view).spacing = px(v);
                } else {
                    return false;
                }
                view.requestLayout();
                return true;
            case "RowSpacing":
            case "ColumnSpacing":
                if (!(view instanceof GridPane)) {
                    return false;
                }
                if (prop.equals("RowSpacing")) {
                    ((GridPane) view).rowSpacing = px(v);
                } else {
                    ((GridPane) view).columnSpacing = px(v);
                }
                view.requestLayout();
                return true;
            case "Homogeneous":
                if (view instanceof BoxPane) {
                    ((BoxPane) view).homogeneous = (Boolean) v;
                } else if (view instanceof GridPane) {
                    ((GridPane) view).homogeneous = (Boolean) v;
                } else {
                    return view instanceof FlowPane && !(Boolean) v;
                }
                view.requestLayout();
                return true;
            case "Padding": {
                JSONArray p = (JSONArray) v;
                view.setPadding(px(theme, p, 3), px(theme, p, 0), px(theme, p, 1), px(theme, p, 2));
                return true;
            }
            case "AnimatedChildren": return view instanceof Pane;
            case "CurrentPage": showPage(true); return kind.equals("Stack");
            case "StackTransition": transition = (String) v; return kind.equals("Stack");
            case "SplitPosition":
            case "SplitKeep":
                if (!(view instanceof SplitPane)) {
                    return false;
                }
                if (prop.equals("SplitKeep")) {
                    ((SplitPane) view).keepEnd = v.equals("End");
                } else {
                    ((SplitPane) view).position = px(v);
                }
                view.requestLayout();
                return true;
            case "FollowEnd": return scroll(s -> s.followEnd = (Boolean) v);
            case "ReportViewport":
                return scroll(s -> s.report((Boolean) v ? (o, h) -> emit("ViewportChanged", theme.dp(o), theme.dp(h)) : null));
            case "ScrollOffset": return scroll(s -> s.scrollToOffset(px(v)));
            case "DrawOps":
            case "CanvasFont":
            case "CaretRect":
            case "CapturedShortcuts":
            case "Cursor": return view instanceof CanvasView && canvas((CanvasView) view, prop, v, blob);
            case "Text": return text((String) v);
            case "Placeholder":
                if (view instanceof EditText) {
                    ((EditText) view).setHint((String) v);
                    return true;
                }
                return false;
            case "Keyboard": {
                if (!(view instanceof EditText) || kind.equals("TextEdit")) {
                    return false;
                }
                JSONArray k = (JSONArray) v;
                keyboard((EditText) view, k.getString(0), k.getString(1));
                return true;
            }
            case "TextStyle":
                if (view instanceof TextView) {
                    Theme.style((TextView) view, (String) v);
                    return true;
                }
                return false;
            case "Tone":
            case "Foreground": return color();
            case "Elided":
                if (view instanceof TextView && !(view instanceof Button)) {
                    TextView t = (TextView) view;
                    boolean cut = (Boolean) v;
                    t.setMaxLines(cut ? 1 : Integer.MAX_VALUE);
                    t.setEllipsize(cut ? android.text.TextUtils.TruncateAt.END : null);
                    t.setMaxWidth(cut && lp.minWidth > 0 ? lp.minWidth : Integer.MAX_VALUE);
                    return true;
                }
                return false;
            case "Wrap":
                if (view instanceof TextView && !(view instanceof Button)) {
                    TextView t = (TextView) view;
                    boolean wrap = (Boolean) v;
                    if (kind.equals("TextEdit")) {
                        t.setHorizontallyScrolling(!wrap);
                    } else {
                        t.setMaxLines(wrap ? Integer.MAX_VALUE : 1);
                        t.setEllipsize(wrap ? null : android.text.TextUtils.TruncateAt.END);
                    }
                    return true;
                }
                return false;
            case "Framed":
                if (kind.equals("TextEdit")) {
                    fieldBackground((EditText) view, view.isFocused());
                    return true;
                }
                return false;
            case "Selectable":
                if (kind.equals("Label") || kind.equals("RichText")) {
                    ((TextView) view).setTextIsSelectable((Boolean) v);
                    if (kind.equals("RichText")) {
                        ((TextView) view).setMovementMethod(LinkMovementMethod.getInstance());
                    }
                    return true;
                }
                return false;
            case "Spans": ((TextView) view).setText(rich((JSONArray) v)); return kind.equals("RichText");
            case "Icon":
            case "IconSize":
                if (kind.equals("Icon")) {
                    icon();
                    return true;
                }
                if (kind.equals("Button")) {
                    button((Button) view);
                    return true;
                }
                return false;
            case "ButtonStyle":
            case "ButtonMenu":
            case "Compact":
                if (kind.equals("Button")) {
                    button((Button) view);
                    return true;
                }
                return false;
            case "Checked":
                if (view instanceof CompoundButton) {
                    ((CompoundButton) view).setChecked((Boolean) v);
                } else if (kind.equals("Spinner")) {
                    lpVisible((Boolean) v);
                } else if (kind.equals("Button")) {
                    button((Button) view);
                } else {
                    return false;
                }
                return true;
            case "Value": return value(num(v));
            case "Range": {
                JSONArray r = (JSONArray) v;
                range = new double[] {r.getDouble(0), r.getDouble(1), r.getDouble(2) > 0 ? r.getDouble(2) : (r.getDouble(1) - r.getDouble(0)) / 1000};
                if (view instanceof SeekBar) {
                    ((SeekBar) view).setMax((int) Math.max(1, Math.round((range[1] - range[0]) / range[2])));
                    Object old = props.get("Value");
                    return old == null || value(num(old));
                }
                return false;
            }
            case "ImageData":
                if (kind.equals("Image")) {
                    ((ImageView) view).setImageBitmap(v == null ? null : bitmap((JSONArray) v, blob != null ? blob : blobs.get(prop)));
                    return true;
                }
                return false;
            case "Items": return items((JSONArray) v);
            case "SelectedIndex": return select();
            case "AcceptDrops": return acceptDrops((Boolean) v);
            case "DragFiles": return dragFiles((JSONArray) v);
            default: return false;
        }
    }

    /** Vue composée qui traite elle-même ses propriétés. */
    interface NodeView {
        boolean set(String prop, Object value) throws JSONException;
    }

    private interface ScrollAction {
        void run(ScrollBox s);
    }

    private boolean scroll(ScrollAction a) {
        if (view instanceof ScrollBox) {
            a.run((ScrollBox) view);
            return true;
        }
        return false;
    }

    /** Un indicateur arrêté garde sa place, pour ne pas faire bouger le reste. */
    private void lpVisible(boolean on) {
        if (!Boolean.FALSE.equals(props.get("Visible"))) {
            view.setVisibility(on ? View.VISIBLE : View.INVISIBLE);
        }
    }

    private boolean canvas(CanvasView c, String prop, Object v, byte[] blob) throws JSONException {
        switch (prop) {
            case "DrawOps": c.setOps(DrawOps.decode(blob != null ? blob : blobs.get(prop))); return true;
            case "CanvasFont": c.setFont(((JSONArray) v).getString(0), ((JSONArray) v).getDouble(1)); return true;
            case "CaretRect": {
                JSONArray r = (JSONArray) v;
                c.setCaret(new float[] {(float) r.getDouble(0), (float) r.getDouble(1), (float) r.getDouble(2), (float) r.getDouble(3)});
                return true;
            }
            case "CapturedShortcuts": {
                Set<String> s = new HashSet<>();
                for (int i = 0; i < ((JSONArray) v).length(); i++) {
                    s.add(((JSONArray) v).getString(i));
                }
                c.setCaptured(s);
                return true;
            }
            default: {
                int type = v.equals("Text") ? android.view.PointerIcon.TYPE_TEXT : v.equals("Pointer") ? android.view.PointerIcon.TYPE_HAND : android.view.PointerIcon.TYPE_DEFAULT;
                c.setPointerIcon(android.view.PointerIcon.getSystemIcon(c.getContext(), type));
                return true;
            }
        }
    }

    private boolean text(String t) {
        if (view instanceof EditText) {
            EditText e = (EditText) view;
            // Remettre le même texte déplacerait le curseur et couperait la
            // composition en cours.
            if (!e.getText().toString().equals(t)) {
                e.setText(t);
                e.setSelection(e.length());
            }
            return true;
        }
        if (kind.equals("Button")) {
            ((Button) view).setText(t);
            button((Button) view);
            return true;
        }
        if (view instanceof Switch) {
            return false;
        }
        if (view instanceof TextView) {
            ((TextView) view).setText(t);
            return true;
        }
        return false;
    }

    private boolean color() {
        String tone = str("Tone", "Neutral");
        Object own = props.get("Foreground");
        if (kind.equals("Badge")) {
            badge(theme, (TextView) view, tone);
            if (own != null) {
                ((TextView) view).setTextColor(((Number) own).intValue());
            }
            return true;
        }
        if (kind.equals("Icon")) {
            icon();
            return true;
        }
        if (kind.equals("Button")) {
            button((Button) view);
            return true;
        }
        if (view instanceof TextView) {
            ((TextView) view).setTextColor(theme.enabled(own != null ? ((Number) own).intValue() : theme.tone(tone, theme.text)));
            return true;
        }
        return false;
    }

    // ── Barre et rail de navigation ─────────────────────────────────────

    private boolean role(String role) {
        return role.equals(props.get("AccessibleRole"));
    }

    boolean isNavigationBar() {
        return kind.equals("Box") && horizontal && role("TabList");
    }

    /** Dans un bouton de destination : c'est lui qui choisit les couleurs. */
    private boolean tabbed() {
        return parent != null && parent.role("Tab") && parent.kind.equals("Box");
    }

    /**
     * Une boîte de rôle « liste d'onglets » est la barre de navigation de
     * Material 3 (80 dp, en bas) ou son rail (sur le côté) ; ses « onglets »,
     * des destinations : icône dans une pastille, étiquette dessous.
     */
    private void navigation() {
        if (!kind.equals("Box")) {
            return;
        }
        if (role("TabList")) {
            if (horizontal && Theme.expressive) {
                // Barre courte et flottante : le titre n'est que sur la page affichée.
                view.setBackground(theme.shape(theme.high, 32));
                view.setPadding(theme.px(8), theme.px(8), theme.px(8), theme.px(8));
                view.setMinimumHeight(theme.px(64));
                ((BoxPane) view).homogeneous = false;
                ((BoxPane) view).spacing = theme.px(4);
                lp.margins(theme.px(16), 0);
                lp.top = 0;
                lp.bottom = theme.px(16);
            } else if (horizontal) {
                view.setBackgroundColor(theme.container);
                view.setMinimumHeight(theme.px(80));
            }
            return;
        }
        if (!role("Tab")) {
            return;
        }
        JSONObject state = (JSONObject) props.get("AccessibleState");
        boolean on = state != null && state.optBoolean("selected");
        if (Theme.expressive && parent != null) {
            pill(on);
            return;
        }
        for (Node n : children) {
            n.destination(on);
        }
    }

    /** Destination de Material 3 Expressive : une pastille, icône et titre côte à côte. */
    private void pill(boolean on) {
        boolean bar = parent.horizontal;
        if (view.isLaidOut() && !theme.reducedMotion && view.isShown()) {
            android.transition.TransitionSet t = new android.transition.TransitionSet()
                    .addTransition(new android.transition.ChangeBounds())
                    .addTransition(new android.transition.Fade(android.transition.Fade.IN));
            t.setOrdering(android.transition.TransitionSet.ORDERING_TOGETHER);
            t.setDuration(Motion.MEDIUM);
            t.setInterpolator(Motion.EMPHASIZED);
            android.transition.TransitionManager.beginDelayedTransition((ViewGroup) parent.view, t);
        }
        BoxPane p = (BoxPane) view;
        p.horizontal = true;
        p.centered = bar;
        p.spacing = theme.px(8);
        p.setPadding(theme.px(bar ? 8 : 20), 0, theme.px(bar ? 8 : 20), 0);
        lp.margins(0, 0);
        lp.minWidth = theme.px(bar ? 48 : 168);
        lp.minHeight = theme.px(bar ? 48 : 56);
        lp.hexpand = bar;
        p.setBackground(theme.shape(on ? theme.accent : Color.TRANSPARENT, bar ? 24 : 28));
        if (p.isClickable()) {
            foreground();
        }
        int color = on ? theme.onAccent : theme.dim;
        for (Node n : children) {
            if (n.kind.equals("Icon")) {
                String name = n.str("Icon", null);
                ((ImageView) n.view).setImageDrawable(name == null ? null : IconDrawable.of(theme, name, 24, color));
                // La pastille d'une destination ordinaire, posée avant que le parent soit connu.
                n.view.setBackground(null);
                n.view.setPadding(0, 0, 0, 0);
            } else if (n.view instanceof TextView) {
                TextView t = (TextView) n.view;
                Theme.style(t, "Strong");
                t.setTextColor(color);
                t.setVisibility(on || !bar ? View.VISIBLE : View.GONE);
            }
        }
        p.requestLayout();
    }

    private void destination(boolean on) {
        if (kind.equals("Icon")) {
            icon();
            ImageView i = (ImageView) view;
            String name = str("Icon", null);
            i.setImageDrawable(name == null ? null : IconDrawable.of(theme, name, 24, on ? theme.onSecondaryContainer : theme.dim));
            i.setBackground(theme.shape(on ? theme.secondaryContainer : Color.TRANSPARENT, 16));
            i.setPadding(theme.px(20), theme.px(4), theme.px(20), theme.px(4));
        } else if (view instanceof TextView) {
            Theme.style((TextView) view, "Caption");
            ((TextView) view).setTypeface(Typeface.create("sans-serif-medium", on ? Typeface.BOLD : Typeface.NORMAL));
            ((TextView) view).setTextColor(on ? theme.text : theme.dim);
            // Resserré : cinq titres longs tiennent sur un téléphone de 360 dp.
            ((TextView) view).setLetterSpacing(0);
        }
    }

    private void icon() {
        Object own = props.get("Foreground");
        String name = str("Icon", null);
        Integer size = index("IconSize");
        ((ImageView) view).setImageDrawable(name == null ? null : IconDrawable.of(theme, name, size == null ? 20 : size, own != null ? ((Number) own).intValue() : tabbed() ? theme.dim : theme.tone(str("Tone", "Neutral"), theme.text)));
    }

    private void button(Button b) {
        String style = str("ButtonStyle", "Standard"), icon = str("Icon", null);
        boolean checked = Boolean.TRUE.equals(props.get("Checked")), compact = Boolean.TRUE.equals(props.get("Compact"));
        boolean bare = b.length() == 0;
        boolean fab = classes.contains("fab"), medium = classes.contains("medium");
        int fill, text, stroke = 0;
        switch (style) {
            case "Accent": fill = theme.accent; text = theme.onAccent; break;
            case "Destructive": fill = theme.error; text = theme.onError; break;
            case "Flat": fill = Color.TRANSPARENT; text = bare ? theme.dim : theme.accent; break;
            case "Link": fill = Color.TRANSPARENT; text = theme.accent; break;
            case "Tonal": fill = theme.secondaryContainer; text = theme.onSecondaryContainer; break;
            default: fill = Color.TRANSPARENT; text = theme.accent; stroke = theme.outline; break;
        }
        if (checked && !style.equals("Accent")) {
            fill = theme.secondaryContainer;
            text = theme.onSecondaryContainer;
            stroke = 0;
        }
        if (fab) {
            fill = theme.primaryContainer;
            text = theme.onPrimaryContainer;
            stroke = 0;
        }
        if (props.get("Foreground") != null) {
            text = ((Number) props.get("Foreground")).intValue();
        } else if (props.get("Tone") != null) {
            text = theme.tone(str("Tone", "Neutral"), text);
        }
        Object own = props.get("Background") != null ? props.get("Background") : props.get("Tint");
        if (own != null) {
            fill = ((Number) own).intValue();
        }
        // Hauteurs de Material : 40 dp (32 serré, 56 flottant), dans une cible
        // tactile d'au moins 48.
        int visible = fab || medium ? 56 : compact ? 32 : 40, target = Math.max(visible, compact ? 40 : 48);
        double radius = props.get("CornerRadius") != null ? radius() : fab ? 16 : visible / 2.0;
        float[] radii = theme.radii(radius);
        float held = Theme.expressive ? theme.px(medium ? 14 : 10) : -1;
        GradientDrawable shape = new Shape(theme, fill, radii, held);
        shape.setColor(theme.filled(fill));
        if (stroke != 0) {
            shape.setStroke(theme.px(1), theme.filled(stroke));
        }
        if (props.get("Border") instanceof JSONArray) {
            shape.setStroke(theme.px(((JSONArray) props.get("Border")).optDouble(1)), ((JSONArray) props.get("Border")).optInt(0));
        }
        int inset = theme.px((target - visible) / 2.0);
        b.setBackground(new android.graphics.drawable.InsetDrawable(theme.ripple(shape, radii, held, text), bare ? inset : 0, inset, bare ? inset : 0, inset));
        b.setElevation(fab ? theme.px(3) : 0);
        b.setStateListAnimator(null);
        if (props.get("TextStyle") == null) {
            Theme.style(b, medium ? "Heading" : "Strong");
        }
        b.setTextColor(theme.label(text));
        Integer size = index("IconSize");
        Drawable i = icon == null ? null : IconDrawable.of(theme, icon, size == null ? bare ? 24 : 18 : size, text);
        Drawable arrow = props.get("ButtonMenu") instanceof JSONObject && !bare ? IconDrawable.of(theme, "chevron-down", 14, text) : null;
        b.setCompoundDrawablesRelative(i, null, arrow, null);
        b.setCompoundDrawablePadding(bare ? 0 : theme.px(8));
        b.setGravity(style.equals("Flat") && !bare ? Gravity.CENTER_VERTICAL | Gravity.START : Gravity.CENTER);
        int height = theme.px(target);
        boolean plain = style.equals("Flat") || style.equals("Link");
        int side = bare ? (height - theme.px(size == null ? 24 : size)) / 2 : theme.px(plain ? 12 : compact ? 16 : 24);
        // Une icône devant le texte rapproche celui-ci du bord.
        int start = !bare && icon != null && !plain && !compact ? theme.px(16) : side;
        b.setPaddingRelative(Math.max(0, start), 0, Math.max(0, side), 0);
        b.setMinHeight(height);
        b.setMinimumHeight(height);
        b.setMinWidth(bare ? height : 0);
        b.setMinimumWidth(bare ? height : 0);
    }

    private CharSequence rich(JSONArray spans) throws JSONException {
        SpannableStringBuilder s = new SpannableStringBuilder();
        for (int i = 0; i < spans.length(); i++) {
            JSONObject o = spans.getJSONObject(i);
            int at = s.length();
            s.append(o.getString("text"));
            int style = (o.getBoolean("bold") ? Typeface.BOLD : 0) | (o.getBoolean("italic") ? Typeface.ITALIC : 0);
            if (style != 0) {
                s.setSpan(new StyleSpan(style), at, s.length(), Spannable.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            if (o.getBoolean("code")) {
                s.setSpan(new TypefaceSpan("monospace"), at, s.length(), Spannable.SPAN_EXCLUSIVE_EXCLUSIVE);
                s.setSpan(new BackgroundColorSpan(Theme.alpha(theme.text, 24)), at, s.length(), Spannable.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            if (o.getBoolean("strike")) {
                s.setSpan(new StrikethroughSpan(), at, s.length(), Spannable.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            if (!o.isNull("link")) {
                String url = o.getString("link");
                s.setSpan(new URLSpan(url) {
                    @Override
                    public void onClick(View w) {
                        host.services.openUri(url);
                    }
                }, at, s.length(), Spannable.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
        }
        return s;
    }

    private boolean value(double v) {
        if (kind.equals("Slider")) {
            ((SeekBar) view).setProgress((int) Math.round((v - range[0]) / range[2]));
            return true;
        }
        if (kind.equals("ProgressBar")) {
            ((ProgressBar) view).setProgress((int) Math.round(Math.max(0, Math.min(1, v)) * 10000));
            return true;
        }
        return false;
    }

    private static Bitmap bitmap(JSONArray size, byte[] pixels) throws JSONException {
        int w = size.getInt(0), h = size.getInt(1);
        if (w <= 0 || h <= 0) {
            return null;
        }
        Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        b.copyPixelsFromBuffer(ByteBuffer.wrap(pixels));
        return b;
    }

    // ── Choix ───────────────────────────────────────────────────────────

    private boolean items(JSONArray a) throws JSONException {
        List<String> items = new ArrayList<>();
        for (int i = 0; i < a.length(); i++) {
            items.add(a.getString(i));
        }
        if (view instanceof Spinner) {
            ArrayAdapter<String> adapter = new ArrayAdapter<>(theme.context, android.R.layout.simple_spinner_item, items);
            adapter.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
            // Android choisit la première entrée de lui-même.
            if (index("SelectedIndex") == null && !items.isEmpty()) {
                props.put("SelectedIndex", 0);
            }
            ((Spinner) view).setAdapter(adapter);
            return select();
        }
        if (!kind.equals("Segmented")) {
            return false;
        }
        ViewGroup group = (ViewGroup) view;
        group.removeAllViews();
        for (int i = 0; i < items.size(); i++) {
            int at = i;
            TextView t = text(theme.context);
            t.setText(items.get(i));
            t.setGravity(Gravity.CENTER);
            t.setSingleLine(true);
            t.setPadding(theme.px(12), 0, theme.px(12), 0);
            t.setMinHeight(theme.px(40));
            Theme.style(t, "Strong");
            t.setClickable(true);
            t.setFocusable(true);
            t.setAccessibilityDelegate(new View.AccessibilityDelegate() {
                @Override
                public void onInitializeAccessibilityNodeInfo(View v, AccessibilityNodeInfo info) {
                    super.onInitializeAccessibilityNodeInfo(v, info);
                    info.setClassName("android.widget.RadioButton");
                    info.setCheckable(true);
                    info.setChecked(v.isSelected());
                }
            });
            t.setOnClickListener(v -> {
                if (!Integer.valueOf(at).equals(index("SelectedIndex"))) {
                    selectionChanged(at);
                    select();
                }
            });
            group.addView(t, new Pane.Lp());
        }
        return select();
    }

    private boolean select() {
        Integer i = index("SelectedIndex");
        if (view instanceof Spinner) {
            Spinner s = (Spinner) view;
            if (s.getAdapter() != null && i != null && i < s.getAdapter().getCount()) {
                s.setSelection(i, false);
            }
            return true;
        }
        if (!kind.equals("Segmented")) {
            return false;
        }
        ViewGroup g = (ViewGroup) view;
        if (Theme.expressive) {
            connected((BoxPane) view, i == null ? -1 : i);
            return true;
        }
        for (int k = 0; k < g.getChildCount(); k++) {
            TextView t = (TextView) g.getChildAt(k);
            boolean on = i != null && i == k;
            t.setSelected(on);
            int color = on ? theme.onSecondaryContainer : theme.text;
            t.setTextColor(theme.label(color));
            // Le choix se voit aussi sans la couleur.
            t.setCompoundDrawablesRelative(on ? IconDrawable.of(theme, "check", 18, color) : null, null, null, null);
            t.setCompoundDrawablePadding(on ? theme.px(8) : 0);
            android.graphics.drawable.LayerDrawable part = new android.graphics.drawable.LayerDrawable(new Drawable[] {
                theme.shape(on ? theme.secondaryContainer : Color.TRANSPARENT, 0), theme.shape(k == 0 ? Color.TRANSPARENT : theme.outline, 0),
            });
            part.setLayerGravity(1, Gravity.START | Gravity.FILL_VERTICAL);
            part.setLayerWidth(1, Math.max(1, theme.px(1)));
            t.setBackground(theme.ripple(part, 0));
        }
        return true;
    }

    /** Groupe de boutons liés de Material 3 Expressive : le choix devient une pastille. */
    private void connected(BoxPane g, int selected) {
        g.setForeground(null);
        g.setBackground(null);
        g.setClipToOutline(false);
        g.spacing = theme.px(2);
        int n = g.getChildCount();
        for (int k = 0; k < n; k++) {
            TextView t = (TextView) g.getChildAt(k);
            boolean on = k == selected;
            float[] r = theme.radii(on || k == 0 ? 20 : 8, on || k == n - 1 ? 20 : 8, on || k == n - 1 ? 20 : 8, on || k == 0 ? 20 : 8);
            int fill = on ? theme.accent : theme.high, color = on ? theme.onAccent : theme.dim;
            t.setSelected(on);
            t.setTextColor(theme.label(color));
            Object old = t.getTag();
            if (old instanceof Shape[]) {
                for (Shape s : (Shape[]) old) {
                    s.round(r);
                }
                ((Shape[]) old)[0].setColor(theme.filled(fill));
                continue;
            }
            Shape shape = new Shape(theme, fill, r, theme.px(6)), mask = new Shape(theme, Color.WHITE, r, theme.px(6));
            shape.setColor(theme.filled(fill));
            t.setTag(new Shape[] {shape, mask});
            t.setBackground(new android.graphics.drawable.RippleDrawable(ColorStateList.valueOf(Theme.alpha(theme.text, 26)), shape, mask));
        }
    }

    // ── Arbre ───────────────────────────────────────────────────────────

    private String transition = "Platform";

    void insert(Node child, int index) {
        index = Math.min(index, children.size());
        children.add(index, child);
        child.parent = this;
        attach(child, index);
        navigation();
        child.navigation();
        child.enable();
    }

    private void attach(Node child, int index) {
        View v = child.view;
        if (v.getParent() instanceof ViewGroup) {
            ((ViewGroup) v.getParent()).removeView(v);
        }
        if (view instanceof BoxPane && child.kind.equals("Separator")) {
            // Un trait s'étire en travers de la boîte, jamais dans son sens.
            boolean across = ((BoxPane) view).horizontal;
            child.lp.hexpand = child.props.containsKey("HExpand") ? child.lp.hexpand : (Boolean) false;
            child.lp.vexpand = child.props.containsKey("VExpand") ? child.lp.vexpand : (Boolean) false;
            child.lp.minWidth = across ? 1 : child.lp.minWidth;
        }
        if (window != null) {
            window.content.setOnly(v);
        } else if (popup != null) {
            popup.holder.setOnly(v);
        } else if (view instanceof ScrollBox) {
            ((ScrollBox) view).slot.setOnly(v);
        } else if (view instanceof ExpanderPane) {
            ((ExpanderPane) view).holder.setOnly(v);
        } else if (view instanceof TabsPane) {
            ((TabsPane) view).pages.addView(v, index);
            ((TabsPane) view).refresh();
        } else {
            boolean animate = Boolean.TRUE.equals(props.get("AnimatedChildren")) && view.isLaidOut() && !theme.reducedMotion;
            ((ViewGroup) view).addView(v, Math.min(index, ((ViewGroup) view).getChildCount()));
            if (animate) {
                v.setAlpha(0);
                Object o = child.props.get("Opacity");
                v.animate().alpha(o == null ? 1 : (float) num(o)).setDuration(200);
            }
            if (kind.equals("Stack")) {
                showPage(false);
            }
        }
    }

    void remove(Node child) {
        if (motion != null) {
            motion.end();
        }
        children.remove(child);
        child.parent = null;
        View v = child.view;
        child.settle();
        if (v.getParent() instanceof ViewGroup) {
            ((ViewGroup) v.getParent()).removeView(v);
        }
        if (view instanceof TabsPane) {
            ((TabsPane) view).refresh();
        } else if (kind.equals("Stack")) {
            showPage(false);
            v.setVisibility(Boolean.FALSE.equals(child.props.get("Visible")) ? View.GONE : View.VISIBLE);
        }
    }

    private Node shownPage;
    /** Passage en cours d'une page à l'autre. */
    private android.animation.Animator motion;
    /** Pour une page : l'élément dont elle est sortie, où elle rentrera. */
    private Motion.Origin origin;

    /** Une seule page est visible ; les autres gardent leur état. */
    private void showPage(boolean animate) {
        if (!kind.equals("Stack") || children.isEmpty()) {
            shownPage = null;
            return;
        }
        Integer i = index("CurrentPage");
        Node page = i == null || i >= children.size() ? (children.contains(shownPage) ? shownPage : children.get(0)) : children.get(i);
        // Un changement d'indice sans demande (insertion avant la page
        // affichée) ne change pas de page.
        if (!animate && children.contains(shownPage)) {
            page = shownPage;
        }
        Node old = shownPage;
        shownPage = page;
        if (motion != null) {
            motion.end();
        }
        for (Node c : children) {
            boolean on = c == page && !Boolean.FALSE.equals(c.props.get("Visible"));
            c.settle();
            c.view.setVisibility(on ? View.VISIBLE : View.GONE);
        }
        if (!animate || old == page || old == null || !view.isLaidOut() || transition.equals("None") || theme.reducedMotion) {
            return;
        }
        View v = page.view, before = old.view;
        boolean slide = transition.startsWith("Slide"), forward = transition.equals("SlideForward");
        Motion.Origin from = !slide ? null : forward ? host.origin(old) : old.origin;
        if (forward) {
            page.origin = from;
        }
        // Les deux pages sont visibles le temps du passage.
        if (before.getParent() == view) {
            before.setVisibility(View.VISIBLE);
        }
        Node shown = page;
        Runnable end = () -> {
            motion = null;
            Motion.reset(before);
            Motion.reset(v);
            old.settle();
            shown.settle();
            if (shownPage != old && before.getParent() == view) {
                before.setVisibility(View.GONE);
            }
            WindowView w = WindowView.of(view);
            if (w != null) {
                w.headline();
            }
        };
        if (from != null) {
            motion = Motion.container(theme, view, forward ? v : before, from, forward, end);
        } else if (slide) {
            motion = Motion.sharedAxis(theme, before, v, forward, end);
        } else {
            motion = Motion.fadeThrough(before, v, end);
        }
    }

    /** Annulée en cours de route, une transition laisserait la page à demi visible. */
    void settle() {
        view.animate().cancel();
        Object o = props.get("Opacity");
        view.setAlpha(o == null ? 1 : (float) num(o));
        view.setTranslationX(0);
    }

    // ── Reconstruction (thème, polices, densité) ────────────────────────

    /** Première passe : nouvelles vues avec leurs propriétés. */
    void recreate() {
        if (popup != null) {
            popup.dismissQuietly();
        }
        int scroll = view instanceof ScrollBox ? view.getScrollY() : 0;
        build();
        try {
            for (Map.Entry<String, Object> e : new ArrayList<>(props.entrySet())) {
                apply(e.getKey(), e.getValue(), blobs.get(e.getKey()));
            }
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
        if (scroll > 0) {
            ((ScrollBox) view).scrollToOffset(scroll);
        }
    }

    /** Seconde passe : l'arbre. */
    void reattach() {
        shownPage = null;
        for (int i = 0; i < children.size(); i++) {
            attach(children.get(i), i);
        }
        if (kind.equals("Stack") && index("CurrentPage") != null) {
            showPage(true);
        }
        navigation();
        enable();
    }

    /** Vue de l'application, gardée quand les nôtres sont recréées. */
    private View embedded;

    void embed(View v) {
        embedded = v;
        embed((LayerPane) view, v);
    }

    private static void embed(LayerPane place, View v) {
        if (v.getParent() instanceof ViewGroup) {
            ((ViewGroup) v.getParent()).removeView(v);
        }
        v.setLayoutParams(new Pane.Lp());
        place.setOnly(v);
    }

    void destroy() {
        if (embedded != null) {
            ((LayerPane) view).setOnly(null);
        }
        if (popup != null) {
            popup.dismissQuietly();
        }
        if (view.getParent() instanceof ViewGroup) {
            ((ViewGroup) view.getParent()).removeView(view);
        }
    }

    static String date(int year, int month, int day) {
        return java.text.DateFormat.getDateInstance(java.text.DateFormat.MEDIUM, Locale.getDefault()).format(new java.util.GregorianCalendar(year, month - 1, day).getTime());
    }
}
