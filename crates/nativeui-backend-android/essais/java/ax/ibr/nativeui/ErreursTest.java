package ax.ibr.nativeui;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.util.ArrayList;
import java.util.List;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;

/** En Java : une application qui ne sait pas démarrer, ou dont un rappel échoue, s'arrête avec sa pile. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE, qualifiers = "w390dp-h844dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class ErreursTest {
    public static final class Fautive extends NativeUiActivity {
        static boolean auDepart;

        @Override
        protected void main() {
            Application app = new Application("ax.ibr.nativeui.fautive");
            if (auDepart) {
                app.close();
                throw new IllegalStateException("au départ");
            }
            Button b = new Button("Casser");
            b.onClicked(() -> {
                throw new IllegalStateException("dans un rappel");
            });
            Window w = new Window("Fautive");
            w.setChild(b);
            w.show();
            app.run();
            assertTrue(app.isRunning());
            app.close();
            assertTrue("fermer après run est sans effet", app.isRunning());
        }
    }

    @Test
    public void erreurs() {
        Fautive.auDepart = true;
        try {
            new Essai(Fautive.class);
            throw new AssertionError("l'exception de main() est perdue");
        } catch (IllegalStateException x) {
            assertEquals("au départ", x.getMessage());
        }
        Fautive.auDepart = false;
        Essai e = new Essai(Fautive.class);
        List<Throwable> recues = new ArrayList<>();
        Thread.UncaughtExceptionHandler avant = Thread.currentThread().getUncaughtExceptionHandler();
        Thread.currentThread().setUncaughtExceptionHandler((t, x) -> recues.add(x));
        try {
            e.toucher(e.texte("Casser"));
        } finally {
            Thread.currentThread().setUncaughtExceptionHandler(avant);
        }
        assertEquals(1, recues.size());
        assertEquals("dans un rappel", recues.get(0).getMessage());
        assertFalse(e.activity.isFinishing());
        e.controller.pause().stop().destroy();
        assertFalse(Application.isUiThread());
    }
}
