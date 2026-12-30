package ax.ibr.nativeui;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import android.app.Activity;
import android.app.Application;
import android.content.pm.PackageInfo;
import android.graphics.Rect;
import android.text.InputType;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.ProgressBar;
import android.widget.SeekBar;
import android.widget.TextView;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.Shadows;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;
import org.robolectric.shadows.ShadowActivity;

/** L'application de démonstration (demos/carnet), de bout en bout. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE, qualifiers = "w390dp-h844dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class CarnetTest {
    private final Essai e = new Essai();

    @Test
    public void onglets() throws Exception {
        e.bords(80, 48, 0);
        for (String o : new String[] {"Notes", "Dessin", "Contrôles", "Réglages"}) {
            e.toucher(onglet(o));
            e.capture(o);
        }
    }

    /** Une vraie saisie au clavier virtuel, par la connexion d'Android. */
    private void taper(EditText champ, String texte) {
        e.toucher(champ);
        assertTrue("le toucher donne le focus", champ.isFocused());
        champ.selectAll();
        InputConnection c = champ.onCreateInputConnection(new EditorInfo());
        c.commitText(texte, 1);
        e.attendre(50);
    }

    private EditText champ(String contenu) {
        EditText t = e.vue(EditText.class, x -> x.getText().toString().equals(contenu));
        assertNotNull(contenu + "\n" + e.arbre(), t);
        return t;
    }

    private void retour() {
        e.activity.onBackPressed();
        e.attendre(600);
    }

    @Test
    public void naviguerModifierEtRevenir() throws Exception {
        e.bords(80, 48, 0);
        e.toucher(e.texte("Courses"));
        e.capture("Note");
        assertNull("la liste est masquée", e.texte("Voyage à Lisbonne"));

        taper(champ("Courses"), "Marché");
        EditText contact = e.vue(EditText.class, x -> x.getHint() != null && x.getHint().length() > 0);
        assertEquals(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS, contact.getInputType() & (InputType.TYPE_MASK_CLASS | InputType.TYPE_MASK_VARIATION));

        // La touche « Suivant » passe au champ suivant.
        EditText titre = champ("Marché");
        assertEquals(EditorInfo.IME_ACTION_NEXT, titre.getImeOptions() & EditorInfo.IME_MASK_ACTION);
        titre.onEditorAction(EditorInfo.IME_ACTION_NEXT);
        e.attendre(50);
        assertTrue(contact.isFocused());

        e.toucher(e.texte("Enregistrer"));
        assertNotNull("la note est renommée\n" + e.arbre(), e.texte("Marché"));
        assertNull(e.texte("Courses"));

        // La même ligne se rouvre ; le retour du système revient à la liste.
        e.toucher(e.texte("Marché"));
        champ("Marché");
        retour();
        assertNotNull(e.arbre(), e.texte("Voyage à Lisbonne"));
        assertFalse(e.activity.isFinishing());

        // Au premier écran, le retour quitte l'application.
        retour();
        assertTrue("l'activité se ferme", e.activity.isFinishing());
    }

    /** Le clavier réduit la page, et le champ édité reste visible. */
    @Test
    public void clavier() throws Exception {
        e.bords(80, 48, 0);
        e.toucher(e.texte("Idées"));
        EditText texte = champ("Un carnet qui marche partout");
        e.toucher(texte);
        e.bords(80, 48, 900);
        e.attendre(500);
        e.capture("Clavier");
        Rect r = new Rect();
        assertTrue(texte.getGlobalVisibleRect(r));
        assertTrue("champ sous le clavier : " + r, r.bottom <= e.host().root.getHeight() - 900 && r.height() > 40);
    }

    @Test
    public void gestes() {
        e.bords(80, 48, 0);
        e.toucher(onglet("Dessin"));
        CanvasView c = e.vue(CanvasView.class, v -> true);
        int[] at = new int[2];
        c.getLocationInWindow(at);
        float x = at[0] + 200, y = at[1] + 200;
        e.glisser(x, y, x + 100, y + 60);
        assertNotNull(e.arbre(), e.texte("Position 50, 30 · taille 100 %"));
        e.pincer(at[0] + c.getWidth() / 2f, at[1] + c.getHeight() / 2f, 200, 400);
        TextView t = e.vue(TextView.class, v -> v.getText().toString().startsWith("Position"));
        int taille = Integer.parseInt(t.getText().toString().replaceAll(".*taille (\\d+) %", "$1"));
        assertTrue(t.getText().toString(), taille > 170 && taille <= 200);
        e.toucherDeuxFois(x, y);
        assertNotNull(t.getText().toString(), e.texte("Position 0, 0 · taille 100 %"));
    }

    @Test
    public void themeEtAutorisation() throws Exception {
        e.bords(80, 48, 0);
        e.toucher(onglet("Réglages"));
        EditText age = e.vue(EditText.class, v -> true);
        assertEquals(InputType.TYPE_CLASS_NUMBER, age.getInputType() & InputType.TYPE_MASK_CLASS);
        taper(age, "42");
        e.toucher(e.texte("Sombre"));
        e.capture("Sombre");
        assertTrue(e.host().theme.dark);
        EditText apres = champ("42");
        assertTrue("les vues sont reconstruites, pas leur contenu", apres != age);

        // Sans déclaration dans le manifeste, Android refuserait sans rien
        // demander : NativeUI l'explique.
        e.toucher(e.texte("Autoriser les notifications"));
        assertNotNull(e.arbre(), e.vue(TextView.class, t -> t.getText().toString().contains("POST_NOTIFICATIONS")));
        PackageInfo info = Shadows.shadowOf(e.activity.getPackageManager()).getInternalMutablePackageInfo(e.activity.getPackageName());
        info.requestedPermissions = new String[] {"android.permission.POST_NOTIFICATIONS"};

        e.toucher(e.texte("Autoriser les notifications"));
        ShadowActivity s = Shadows.shadowOf((Activity) e.activity);
        ShadowActivity.PermissionsRequest p = s.getLastRequestedPermission();
        assertNotNull("demande d'autorisation", p);
        assertEquals("android.permission.POST_NOTIFICATIONS", p.requestedPermissions[0]);
        Shadows.shadowOf((Application) RuntimeEnvironment.getApplication()).grantPermissions(p.requestedPermissions);
        e.activity.onRequestPermissionsResult(p.requestCode, p.requestedPermissions, new int[] {0});
        e.attendre(50);
        assertNotNull(e.arbre(), e.texte("Réponse : Granted"));
    }

    /** Un téléphone en paysage garde ses onglets en bas ; une tablette les met sur le côté. */
    @Test
    public void rotation() throws Exception {
        e.bords(80, 48, 0);
        e.toucher(e.texte("Courses"));
        taper(champ("Courses"), "Brouillon");
        e.tailler("w844dp-h390dp-land-xhdpi");
        e.bords(48, 48, 0);
        e.capture("Paysage");
        champ("Brouillon");
        View onglet = onglet("Réglages");
        int[] at = new int[2];
        onglet.getLocationInWindow(at);
        assertTrue("onglets en bas : " + at[1] + "\n" + e.arbre(), at[1] > 500 && at[1] < 780);
        e.tailler("w900dp-h700dp-land-xhdpi");
        e.bords(48, 48, 0);
        onglet = onglet("Réglages");
        onglet.getLocationInWindow(at);
        assertTrue("onglets sur le côté : " + at[0] + "\n" + e.arbre(), at[0] < 300);
    }

    @Test
    public void controles() throws Exception {
        e.bords(80, 48, 0);
        e.toucher(onglet("Contrôles"));
        SeekBar s = e.vue(SeekBar.class, v -> true);
        int[] at = new int[2];
        s.getLocationInWindow(at);
        e.toucher(at[0] + s.getWidth() / 2f, at[1] + s.getHeight() / 2f);
        ProgressBar p = e.vue(ProgressBar.class, v -> !(v instanceof SeekBar));
        assertEquals(5000, p.getProgress(), 200);
        CheckBox c = e.vue(CheckBox.class, v -> true);
        e.toucher(c);
        assertFalse(c.isChecked());
        e.toucher(e.texte("+"));
        champ("5");
        // Défiler jusqu'en bas.
        e.glisser(390, 1200, 390, 300);
        e.attendre(1500);
        e.capture("Bas");
        Rect r = new Rect();
        assertTrue(e.arbre(), e.texte("Une carte").getGlobalVisibleRect(r));
    }

    /** Android peut détruire l'activité et la recréer dans le même processus. */
    @Test
    public void relance() {
        e.toucher(e.texte("Courses"));
        e.controller.pause().stop().destroy();
        Essai deux = new Essai();
        assertNotNull(deux.arbre(), deux.texte("Courses"));
        deux.toucher(deux.texte("Courses"));
        assertNull(deux.texte("Voyage à Lisbonne"));
    }

    /** Dernier texte de ce nom : l'onglet, pas le titre de la page. */
    private View onglet(String nom) {
        TextView[] r = {null};
        Essai.chercher(e.host().root, v -> {
            if (v instanceof TextView && ((TextView) v).getText().toString().equals(nom)) {
                r[0] = (TextView) v;
            }
            return false;
        });
        assertNotNull(nom + "\n" + e.arbre(), r[0]);
        return r[0];
    }
}
