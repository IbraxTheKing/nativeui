package ax.ibr.nativeui;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.text.InputType;
import android.view.GestureDetector;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.widget.OverScroller;
import java.util.HashSet;
import java.util.Set;

/**
 * Surface dessinée par l'application.
 *
 * <p>Au doigt, un toucher devient un clic, un glissement un défilement (avec
 * élan) et un appui long un menu contextuel. Une souris garde ses événements
 * bruts. Un widget qui demande les contacts ({@code ReportTouch}) reçoit
 * ceux-ci à la place.
 */
final class CanvasView extends View implements DrawOps.Fonts {
    private final Node node;
    private final Theme theme;
    private final Paint font = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.SUBPIXEL_TEXT_FLAG);
    private final OverScroller scroller;
    private final GestureDetector gestures;
    private final Set<String> captured = new HashSet<>();
    private Typeface regular = Typeface.MONOSPACE;
    private float ascent;
    private DrawOps ops;
    private int lastFling;
    private long lastTap;
    private int taps;
    /** Un rectangle de curseur a été donné : c'est un éditeur de texte. */
    private float[] caret;

    CanvasView(Context c, Node node, Theme theme) {
        super(c);
        this.node = node;
        this.theme = theme;
        scroller = new OverScroller(c);
        gestures = new GestureDetector(c, new Gestures());
        setFocusable(true);
        setFocusableInTouchMode(true);
        setDefaultFocusHighlightEnabled(false);
        setFont("", 14);
    }

    /** Une surface n'a pas de taille à elle : celle demandée par l'application, ou celle donnée. */
    @Override
    protected void onMeasure(int ws, int hs) {
        setMeasuredDimension(own(ws, getSuggestedMinimumWidth()), own(hs, getSuggestedMinimumHeight()));
    }

    private static int own(int spec, int minimum) {
        return MeasureSpec.getMode(spec) == MeasureSpec.EXACTLY ? MeasureSpec.getSize(spec) : minimum;
    }

    void setOps(DrawOps ops) {
        this.ops = ops;
        invalidate();
    }

    void setFont(String family, double size) {
        regular = family.isEmpty() ? Typeface.MONOSPACE : family.equals("ui") ? Typeface.DEFAULT : Typeface.create(family, Typeface.NORMAL);
        // Famille inconnue : Android rend la police par défaut, pas une erreur.
        if (!family.isEmpty() && !family.equals("ui") && regular.equals(Typeface.DEFAULT)) {
            regular = Typeface.MONOSPACE;
        }
        font.setTypeface(regular);
        font.setTextSize((float) size);
        Paint.FontMetrics m = font.getFontMetrics();
        ascent = -m.ascent;
        metrics = new double[] {font.measureText("0"), m.descent - m.ascent + m.leading, ascent};
        if (started) {
            node.emit("CanvasMetrics", metrics[0], metrics[1], metrics[2]);
        }
        invalidate();
    }

    private double[] metrics;
    private boolean started;

    /** Une fois le widget créé : dimensions de la police et apparence. */
    void start() {
        started = true;
        node.emit("CanvasMetrics", metrics[0], metrics[1], metrics[2]);
        node.emit("CanvasAppearance", theme.dark, theme.accent);
        if (getWidth() > 0) {
            node.emit("CanvasResized", theme.dp(getWidth()), theme.dp(getHeight()));
        }
    }

    void setCaptured(Set<String> shortcuts) {
        captured.clear();
        captured.addAll(shortcuts);
    }

    void setCaret(float[] rect) {
        boolean first = caret == null;
        caret = rect;
        if (first && isFocused()) {
            input().restartInput(this);
        }
    }

    private InputMethodManager input() {
        return getContext().getSystemService(InputMethodManager.class);
    }

    @Override
    public Paint text(boolean bold, boolean italic) {
        font.setTypeface(bold || italic ? Typeface.create(regular, (bold ? Typeface.BOLD : 0) | (italic ? Typeface.ITALIC : 0)) : regular);
        return font;
    }

    @Override
    public float ascent() {
        return ascent;
    }

    @Override
    protected void onDraw(Canvas c) {
        if (ops != null) {
            c.scale(theme.density, theme.density);
            ops.draw(c, this);
        }
    }

    @Override
    protected void onSizeChanged(int w, int h, int oldw, int oldh) {
        super.onSizeChanged(w, h, oldw, oldh);
        // Après la mise en page : l'application redessine en réponse.
        post(() -> node.emit("CanvasResized", theme.dp(getWidth()), theme.dp(getHeight())));
    }

    // ── Pointeur ────────────────────────────────────────────────────────

    private void pointer(String phase, MotionEvent e, int button, int clicks) {
        node.emit("Pointer", phase, theme.dp(e.getX()), theme.dp(e.getY()), button, clicks, Keys.modifiers(e.getMetaState()));
    }

    private static int button(int state) {
        return (state & MotionEvent.BUTTON_SECONDARY) != 0 ? 3 : (state & MotionEvent.BUTTON_TERTIARY) != 0 ? 2 : state != 0 ? 1 : 0;
    }

    private int pressed;

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        if (node.touches(this, e)) {
            return true;
        }
        boolean used = pointed(e);
        // `on_click` : appui, onde et clic d'une vue ordinaire, en plus du pointeur.
        if (hasOnClickListeners() && pressed != 3) {
            super.onTouchEvent(e);
        }
        return used;
    }

    /** Dessin cliquable : une tuile. Le premier contact clique au lieu de prendre le focus. */
    void setTile(boolean on) {
        setFocusableInTouchMode(!on);
    }

    private boolean pointed(MotionEvent e) {
        if (!e.isFromSource(InputDevice.SOURCE_MOUSE)) {
            return gestures.onTouchEvent(e) || true;
        }
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                requestFocus();
                pressed = Math.max(1, button(e.getButtonState()));
                if (pressed == 3) {
                    node.contextMenu(e.getX(), e.getY(), null);
                } else {
                    pointer("Down", e, pressed, count(e));
                }
                return true;
            case MotionEvent.ACTION_MOVE: pointer("Move", e, pressed, 0); return true;
            case MotionEvent.ACTION_UP: pointer("Up", e, pressed, 0); return true;
            case MotionEvent.ACTION_CANCEL: pointer("Cancel", e, pressed, 0); return true;
            default: return true;
        }
    }

    @Override
    public boolean onHoverEvent(MotionEvent e) {
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_HOVER_ENTER: pointer("Enter", e, 0, 0); break;
            case MotionEvent.ACTION_HOVER_MOVE: pointer("Move", e, 0, 0); break;
            case MotionEvent.ACTION_HOVER_EXIT: pointer("Leave", e, 0, 0); break;
            default:
        }
        return true;
    }

    @Override
    public boolean onGenericMotionEvent(MotionEvent e) {
        if (e.getActionMasked() == MotionEvent.ACTION_SCROLL) {
            node.emit("Scroll", 48.0 * e.getAxisValue(MotionEvent.AXIS_HSCROLL), -48.0 * e.getAxisValue(MotionEvent.AXIS_VSCROLL));
            return true;
        }
        return super.onGenericMotionEvent(e);
    }

    private int count(MotionEvent e) {
        taps = e.getEventTime() - lastTap < android.view.ViewConfiguration.getDoubleTapTimeout() ? taps + 1 : 1;
        lastTap = e.getEventTime();
        return Math.min(taps, 3);
    }

    private final class Gestures extends GestureDetector.SimpleOnGestureListener {
        @Override
        public boolean onDown(MotionEvent e) {
            scroller.forceFinished(true);
            return true;
        }

        @Override
        public boolean onSingleTapUp(MotionEvent e) {
            requestFocus();
            pointer("Down", e, 1, count(e));
            pointer("Up", e, 1, 0);
            if (caret != null) {
                input().showSoftInput(CanvasView.this, 0);
            }
            return true;
        }

        @Override
        public boolean onScroll(MotionEvent first, MotionEvent e, float dx, float dy) {
            getParent().requestDisallowInterceptTouchEvent(true);
            node.emit("Scroll", theme.dp(dx), theme.dp(dy));
            return true;
        }

        @Override
        public boolean onFling(MotionEvent first, MotionEvent e, float vx, float vy) {
            lastFling = 0;
            scroller.fling(0, 0, 0, Math.round(-vy), 0, 0, Integer.MIN_VALUE, Integer.MAX_VALUE);
            postInvalidateOnAnimation();
            return true;
        }

        @Override
        public void onLongPress(MotionEvent e) {
            performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS);
            node.longPress(e.getX(), e.getY(), null, CanvasView.this);
        }
    }

    @Override
    public void computeScroll() {
        if (scroller.computeScrollOffset()) {
            int y = scroller.getCurrY();
            if (y != lastFling) {
                node.emit("Scroll", 0.0, theme.dp(y - lastFling));
                lastFling = y;
            }
            postInvalidateOnAnimation();
        }
    }

    // ── Clavier ─────────────────────────────────────────────────────────

    @Override
    protected void onFocusChanged(boolean focused, int direction, android.graphics.Rect previous) {
        super.onFocusChanged(focused, direction, previous);
        // Jamais pendant la construction par `super`.
        if (node != null) {
            node.emit("FocusChanged", focused);
        }
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent e) {
        String name = Keys.name(e);
        int m = Keys.modifiers(e.getMetaState());
        boolean command = (m & 5) != 0;
        if (code == KeyEvent.KEYCODE_BACK || name == null) {
            return super.onKeyDown(code, e);
        }
        if (command && !captured.contains(Keys.shortcut(e))) {
            return super.onKeyDown(code, e);
        }
        int typed = e.getUnicodeChar();
        if (!command && typed >= 32 && (typed & android.view.KeyCharacterMap.COMBINING_ACCENT) == 0 && (name.length() == 1 || name.equals("Space"))) {
            node.emit("TextInput", new String(Character.toChars(typed)));
        } else {
            node.emit("KeyPressed", name, m);
        }
        return true;
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return caret != null;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo info) {
        if (caret == null) {
            return null;
        }
        info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
        info.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN;
        return new Composition();
    }

    /**
     * Composition d'une méthode de saisie. Le texte appartient à
     * l'application : rien n'est gardé ici hors du texte provisoire.
     */
    private final class Composition extends BaseInputConnection {
        private String composing = "";

        Composition() {
            super(CanvasView.this, false);
        }

        private void preedit(String text, int cursor) {
            if (!text.isEmpty() || !composing.isEmpty()) {
                composing = text;
                node.emit("TextPreedit", text, text.codePointCount(0, Math.max(0, Math.min(cursor, text.length()))));
            }
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            // `cursor` > 0 : depuis la fin du texte ; sinon depuis son début.
            preedit(text.toString(), cursor > 0 ? text.length() + cursor - 1 : cursor);
            return true;
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            preedit("", 0);
            // Le clavier virtuel valide « Entrée » comme un texte.
            String[] lines = text.toString().split("\n", -1);
            for (int i = 0; i < lines.length; i++) {
                if (i > 0) {
                    node.emit("KeyPressed", "Enter", 0);
                }
                if (!lines[i].isEmpty()) {
                    node.emit("TextInput", lines[i]);
                }
            }
            return true;
        }

        @Override
        public boolean finishComposingText() {
            String text = composing;
            preedit("", 0);
            if (!text.isEmpty()) {
                node.emit("TextInput", text);
            }
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            for (int i = 0; i < before; i++) {
                node.emit("KeyPressed", "Backspace", 0);
            }
            for (int i = 0; i < after; i++) {
                node.emit("KeyPressed", "Delete", 0);
            }
            return true;
        }
    }
}
