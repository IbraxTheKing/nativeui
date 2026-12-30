package ax.ibr.nativeui;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;

import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;

/** La suite commune à tous les backends (crates/nativeui-conformance). */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE, qualifiers = "w390dp-h844dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class ConformiteTest {
    static native String rapport();

    @Test
    public void suite() {
        Essai e = new Essai();
        for (int i = 0; i < 2000 && rapport() == null; i++) {
            e.attendre(30);
        }
        String r = rapport();
        assertNotNull("la suite ne finit pas", r);
        System.out.println(r);
        assertFalse(r, r.startsWith("ÉCHEC"));
    }
}
