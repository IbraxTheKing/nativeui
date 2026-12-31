package ax.ibr.nativeui;

import static org.junit.Assert.assertNotNull;

import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;

/** Le programme C qui se vérifie lui-même (crates/nativeui-ffi/tests/c/mobile.c). */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE, qualifiers = "w390dp-h844dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class InterfaceCTest {
    @Test
    public void conforme() {
        for (int tour = 1; tour <= 2; tour++) {
            Essai e = new Essai(Essai.activite());
            String attendu = "Conforme, lancement " + tour;
            for (int i = 0; i < 100 && e.texte(attendu) == null; i++) {
                e.attendre(50);
            }
            assertNotNull(attendu + "\n" + e.arbre(), e.texte(attendu));
            e.controller.pause().stop().destroy();
        }
    }
}
