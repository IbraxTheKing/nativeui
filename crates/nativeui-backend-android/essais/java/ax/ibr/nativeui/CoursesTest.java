package ax.ibr.nativeui;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;

import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.TextView;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;

/**
 * L'exemple « Courses » en Java, Kotlin et C++ (examples/android). Une exécution par langage :
 * lancer.sh donne l'activité, dans {@code nativeui.activite}, et la bibliothèque.
 */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE, qualifiers = "w390dp-h844dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class CoursesTest {
    private static final String LANGAGE = System.getProperty("nativeui.langage");

    private Essai lancer() {
        return new Essai(Essai.activite());
    }

    private static void ajouter(Essai e, String texte) {
        EditText champ = e.vue(EditText.class, v -> true);
        e.toucher(champ);
        champ.onCreateInputConnection(new EditorInfo()).commitText(texte, 1);
        e.attendre(50);
        e.toucher(e.texte("Ajouter"));
        // Kotlin passe par un autre thread.
        for (int i = 0; i < 100 && e.texte(texte) == null; i++) {
            try {
                Thread.sleep(10);
            } catch (InterruptedException x) {
                throw new AssertionError(x);
            }
            e.attendre(10);
        }
    }

    /** L'exemple « Courses », puis le même dans une seconde activité du même processus. */
    @Test
    public void courses() throws Exception {
        for (int tour = 0; tour < 2; tour++) {
            Essai e = lancer();
            e.bords(80, 48, 0);
            assertNotNull("tour " + tour + "\n" + e.arbre(), e.texte("Rien à acheter"));
            ajouter(e, "Pain");
            assertNotNull(e.arbre(), e.texte("1 article"));
            ajouter(e, "Tomates");
            assertNotNull(e.arbre(), e.texte("2 articles"));
            assertEquals("", e.vue(EditText.class, v -> true).getText().toString());
            e.capture("Courses-" + LANGAGE);
            e.controller.pause().stop();
            // Android crée souvent la nouvelle activité avant de détruire l'ancienne.
            Essai suivante = lancer();
            assertNotNull(suivante.arbre(), suivante.texte("Rien à acheter"));
            e.controller.destroy();
            ajouter(suivante, "Sel");
            assertNotNull("l'ancienne n'arrête pas la nouvelle\n" + suivante.arbre(), suivante.texte("1 article"));
            suivante.controller.pause().stop().destroy();
        }
    }

    /** Le contenu évite les barres du système et le clavier, sans rien demander. */
    @Test
    public void placeLibre() {
        Essai e = lancer();
        e.bords(80, 48, 0);
        TextView titre = e.texte("Rien à acheter");
        int[] at = new int[2];
        titre.getLocationInWindow(at);
        assertTrue("titre sous la barre d'état : " + at[1], at[1] >= 80);
        android.widget.ListView liste = e.vue(android.widget.ListView.class, v -> true);
        int fond = bas(liste);
        assertTrue("liste sous la barre du bas : " + fond, fond <= e.host().root.getHeight() - 48);
        e.bords(80, 48, 900);
        assertTrue("liste sous le clavier : " + bas(liste), bas(liste) <= e.host().root.getHeight() - 900);
        e.controller.pause().stop().destroy();
    }

    private static int bas(View v) {
        int[] at = new int[2];
        v.getLocationInWindow(at);
        return at[1] + v.getHeight();
    }
}
