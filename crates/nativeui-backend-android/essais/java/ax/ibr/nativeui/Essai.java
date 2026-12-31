package ax.ibr.nativeui;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Insets;
import android.os.SystemClock;
import android.util.DisplayMetrics;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.TextView;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.time.Duration;
import java.util.function.Predicate;
import org.robolectric.Robolectric;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.android.controller.ActivityController;
import org.robolectric.shadows.ShadowLooper;

/** L'activité NativeUI, pilotée comme le ferait une personne. */
final class Essai {
    public static final class Activite extends NativeUiActivity {
        @Override
        protected void loadLibrary() {
            System.load(System.getProperty("nativeui.library"));
        }
    }

    /** Celle d'un autre langage, dans {@code nativeui.activite}, ou celle de NativeUI. */
    static Class<? extends NativeUiActivity> activite() {
        String nom = System.getProperty("nativeui.activite");
        try {
            return nom == null ? Activite.class : Class.forName(nom).asSubclass(NativeUiActivity.class);
        } catch (ClassNotFoundException e) {
            throw new AssertionError(e);
        }
    }

    final ActivityController<? extends NativeUiActivity> controller;
    final NativeUiActivity activity;

    Essai() {
        this(Activite.class);
    }

    Essai(Class<? extends NativeUiActivity> classe) {
        controller = Robolectric.buildActivity(classe);
        activity = controller.setup().get();
        attendre(100);
    }

    /** Avance l'horloge et la boucle d'Android. */
    void attendre(long ms) {
        ShadowLooper.shadowMainLooper().idleFor(Duration.ofMillis(ms));
    }

    Host host() {
        return activity.host();
    }

    /** Barres du système et clavier, en pixels. */
    void bords(int haut, int bas, int clavier) {
        WindowInsets i = new WindowInsets.Builder()
                .setInsets(WindowInsets.Type.statusBars(), Insets.of(0, haut, 0, 0))
                .setInsets(WindowInsets.Type.navigationBars(), Insets.of(0, 0, 0, bas))
                .setInsets(WindowInsets.Type.ime(), Insets.of(0, 0, 0, clavier))
                .build();
        host().root.dispatchApplyWindowInsets(i);
        attendre(50);
    }

    // ── Chercher ────────────────────────────────────────────────────────

    /** Première vue visible qui convient. */
    static View chercher(View v, Predicate<View> p) {
        if (v.getVisibility() != View.VISIBLE) {
            return null;
        }
        if (p.test(v)) {
            return v;
        }
        if (v instanceof ViewGroup) {
            ViewGroup g = (ViewGroup) v;
            for (int i = 0; i < g.getChildCount(); i++) {
                View r = chercher(g.getChildAt(i), p);
                if (r != null) {
                    return r;
                }
            }
        }
        return null;
    }

    <T extends View> T vue(Class<T> type, Predicate<T> p) {
        return type.cast(chercher(host().root, v -> type.isInstance(v) && p.test(type.cast(v))));
    }

    TextView texte(String s) {
        return vue(TextView.class, t -> t.getText().toString().equals(s));
    }

    // ── Agir ────────────────────────────────────────────────────────────

    /** Un vrai toucher : l'événement traverse toute la hiérarchie. */
    void toucher(View v) {
        if (v == null) {
            throw new AssertionError("vue absente\n" + arbre());
        }
        int[] at = new int[2];
        v.getLocationInWindow(at);
        toucher(at[0] + v.getWidth() / 2f, at[1] + v.getHeight() / 2f);
    }

    void toucher(float x, float y) {
        glisser(x, y, x, y);
    }

    void glisser(float x0, float y0, float x1, float y1) {
        long t = SystemClock.uptimeMillis();
        envoyer(t, MotionEvent.ACTION_DOWN, x0, y0);
        if (x0 != x1 || y0 != y1) {
            for (int i = 1; i <= 10; i++) {
                attendre(16);
                envoyer(t, MotionEvent.ACTION_MOVE, x0 + (x1 - x0) * i / 10, y0 + (y1 - y0) * i / 10);
            }
        }
        attendre(16);
        envoyer(t, MotionEvent.ACTION_UP, x1, y1);
        attendre(500);
    }

    void toucherDeuxFois(float x, float y) {
        for (int i = 0; i < 2; i++) {
            long t = SystemClock.uptimeMillis();
            envoyer(t, MotionEvent.ACTION_DOWN, x, y);
            attendre(30);
            envoyer(t, MotionEvent.ACTION_UP, x, y);
            attendre(80);
        }
        attendre(500);
    }

    /** Deux doigts, de l'écart {@code d0} à l'écart {@code d1}. */
    void pincer(float x, float y, float d0, float d1) {
        long t = SystemClock.uptimeMillis();
        envoyer(t, MotionEvent.ACTION_DOWN, x - d0 / 2, y);
        deux(t, MotionEvent.ACTION_POINTER_DOWN | 1 << MotionEvent.ACTION_POINTER_INDEX_SHIFT, x, y, d0);
        for (int i = 1; i <= 20; i++) {
            attendre(16);
            deux(t, MotionEvent.ACTION_MOVE, x, y, d0 + (d1 - d0) * i / 20);
        }
        attendre(16);
        deux(t, MotionEvent.ACTION_POINTER_UP | 1 << MotionEvent.ACTION_POINTER_INDEX_SHIFT, x, y, d1);
        envoyer(t, MotionEvent.ACTION_UP, x - d1 / 2, y);
        attendre(500);
    }

    private void deux(long t, int action, float x, float y, float d) {
        MotionEvent.PointerProperties[] ids = new MotionEvent.PointerProperties[2];
        MotionEvent.PointerCoords[] at = new MotionEvent.PointerCoords[2];
        for (int i = 0; i < 2; i++) {
            ids[i] = new MotionEvent.PointerProperties();
            ids[i].id = i;
            ids[i].toolType = MotionEvent.TOOL_TYPE_FINGER;
            at[i] = new MotionEvent.PointerCoords();
            at[i].x = x + (i == 0 ? -d : d) / 2;
            at[i].y = y;
            at[i].pressure = 1;
            at[i].size = 1;
        }
        MotionEvent e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), action, 2, ids, at, 0, 0, 1, 1, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0);
        activity.getWindow().getDecorView().dispatchTouchEvent(e);
        e.recycle();
    }

    /** Nouvelle taille d'écran, comme une rotation. */
    void tailler(String qualifiers) {
        RuntimeEnvironment.setQualifiers(qualifiers);
        controller.configurationChange();
        // Robolectric ne redimensionne pas la fenêtre lui-même.
        DisplayMetrics d = activity.getResources().getDisplayMetrics();
        WindowManager.LayoutParams p = activity.getWindow().getAttributes();
        p.width = d.widthPixels;
        p.height = d.heightPixels;
        activity.getWindowManager().updateViewLayout(activity.getWindow().getDecorView(), p);
        attendre(300);
    }

    private void envoyer(long t, int action, float x, float y) {
        MotionEvent e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), action, x, y, 0);
        activity.getWindow().getDecorView().dispatchTouchEvent(e);
        e.recycle();
    }

    // ── Regarder ────────────────────────────────────────────────────────

    void capture(String nom) throws IOException {
        View v = activity.getWindow().getDecorView();
        Bitmap b = Bitmap.createBitmap(v.getWidth(), v.getHeight(), Bitmap.Config.ARGB_8888);
        v.draw(new Canvas(b));
        try (FileOutputStream o = new FileOutputStream(new File(System.getProperty("nativeui.captures"), nom + ".png"))) {
            b.compress(Bitmap.CompressFormat.PNG, 100, o);
        }
    }

    /** Les vues visibles, pour le message d'un test qui échoue. */
    String arbre() {
        StringBuilder s = new StringBuilder();
        arbre(activity.getWindow().getDecorView(), "", s);
        return s.toString();
    }

    private static void arbre(View v, String marge, StringBuilder s) {
        if (v.getVisibility() != View.VISIBLE) {
            return;
        }
        s.append(marge).append(v.getClass().getSimpleName()).append(' ').append(v.getLeft()).append(',').append(v.getTop())
                .append(' ').append(v.getWidth()).append('x').append(v.getHeight());
        if (v instanceof TextView) {
            s.append(" « ").append(((TextView) v).getText()).append(" »");
        }
        s.append('\n');
        if (v instanceof ViewGroup) {
            for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) {
                arbre(((ViewGroup) v).getChildAt(i), marge + "  ", s);
            }
        }
    }
}
