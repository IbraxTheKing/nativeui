package ax.ibr.nativeui;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotEquals;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.assertThrows;

import android.content.ClipData;
import android.content.Intent;
import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;
import android.view.DragEvent;
import android.view.View;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.Shadows;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;

/** Fichiers partagés, glissés et déposés. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE, qualifiers = "w390dp-h844dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class FichiersTest {
    private static final String AUTORITE = "essai.nativeui.files";

    static native String recus();

    private Essai e;

    /** Comme le ferait le manifeste de l'application. */
    private static void declarer() {
        ProviderInfo p = new ProviderInfo();
        p.name = SharedFiles.class.getName();
        p.packageName = RuntimeEnvironment.getApplication().getPackageName();
        p.authority = AUTORITE;
        p.grantUriPermissions = true;
        Shadows.shadowOf(RuntimeEnvironment.getApplication().getPackageManager()).addOrUpdateProvider(p);
        Robolectric.buildContentProvider(SharedFiles.class).create(p);
    }

    @Before
    public void ouvrir() {
        declarer();
        org.robolectric.shadows.ShadowMimeTypeMap types = Shadows.shadowOf(android.webkit.MimeTypeMap.getSingleton());
        String[][] connus = {{"pdf", "application/pdf"}, {"png", "image/png"}, {"jpg", "image/jpeg"}, {"txt", "text/plain"}};
        for (String[] t : connus) {
            types.addExtensionMimeTypeMapping(t[0], t[1]);
        }
        e = new Essai();
        recus();
    }

    private File fichier(String nom, String contenu) throws Exception {
        File f = new File(e.activity.getFilesDir(), nom);
        f.getParentFile().mkdirs();
        Files.write(f.toPath(), contenu.getBytes(StandardCharsets.UTF_8));
        return f;
    }

    private String lire(Uri u) throws Exception {
        try (InputStream in = e.activity.getContentResolver().openInputStream(u)) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
    }

    private Intent partager(String texte, File... fichiers) throws Exception {
        JSONArray paths = new JSONArray();
        for (File f : fichiers) {
            paths.put(f.getPath());
        }
        e.host().services.call("share", new JSONArray().put("Titre").put(texte).put(paths));
        Intent choix = Shadows.shadowOf(e.activity).getNextStartedActivity();
        assertEquals(Intent.ACTION_CHOOSER, choix.getAction());
        assertNotEquals("le droit de lecture suit le choix", 0, choix.getFlags() & Intent.FLAG_GRANT_READ_URI_PERMISSION);
        return choix.getParcelableExtra(Intent.EXTRA_INTENT);
    }

    @Test
    public void partagerUnFichier() throws Exception {
        Intent i = partager("bonjour", fichier("liste.pdf", "contenu"));
        assertEquals(Intent.ACTION_SEND, i.getAction());
        assertEquals("application/pdf", i.getType());
        assertEquals("bonjour", i.getStringExtra(Intent.EXTRA_TEXT));
        Uri u = i.getParcelableExtra(Intent.EXTRA_STREAM);
        assertEquals("contenu", lire(u));
        assertEquals("application/pdf", e.activity.getContentResolver().getType(u));
        try (Cursor c = e.activity.getContentResolver().query(u, null, null, null, null)) {
            assertTrue(c.moveToFirst());
            assertEquals("liste.pdf", c.getString(c.getColumnIndexOrThrow(OpenableColumns.DISPLAY_NAME)));
            assertEquals(7, c.getLong(c.getColumnIndexOrThrow(OpenableColumns.SIZE)));
        }
    }

    @Test
    public void partagerPlusieursFichiers() throws Exception {
        Intent i = partager("", fichier("a.png", "a"), fichier("b.jpg", "b"));
        assertEquals(Intent.ACTION_SEND_MULTIPLE, i.getAction());
        assertEquals("image/*", i.getType());
        List<Uri> uris = i.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
        assertEquals(2, uris.size());
        assertEquals("b", lire(uris.get(1)));
        assertFalse(i.hasExtra(Intent.EXTRA_TEXT));
    }

    /** Rien d'autre que les fichiers donnés, et seulement en lecture. */
    @Test
    public void rienDAutre() throws Exception {
        File secret = fichier("secret.txt", "secret");
        Uri u = partager("", fichier("a.txt", "a")).getParcelableExtra(Intent.EXTRA_STREAM);
        SharedFiles p = Robolectric.buildContentProvider(SharedFiles.class).create(AUTORITE).get();
        assertThrows(FileNotFoundException.class, () -> p.openFile(u, "rw"));
        for (String chemin : new String[] {"", "/" + java.util.UUID.randomUUID(), "/..%2Ffiles%2Fsecret.txt/x", secret.getPath()}) {
            Uri autre = Uri.parse("content://" + AUTORITE + chemin);
            assertThrows(chemin, FileNotFoundException.class, () -> p.openFile(autre, "r"));
        }
        assertThrows(Services.Refused.class, () -> partager("", new File(secret.getParentFile(), "absent")));
        assertThrows("un dossier", Services.Refused.class, () -> partager("", secret.getParentFile()));
    }

    // ── Dépôt ───────────────────────────────────────────────────────────

    private boolean envoyer(View v, int action, float y, Object local, ClipData clip) {
        return v.dispatchDragEvent(DragEvent.obtain(action, 10, y, 0, 0, 0, local, clip == null ? null : clip.getDescription(), clip, null, null, false));
    }

    private boolean deposer(View v, float y, Object local, String... uris) {
        ClipData clip = null;
        for (String u : uris) {
            ClipData.Item i = new ClipData.Item(Uri.parse(u));
            if (clip == null) {
                clip = new ClipData("", new String[] {"text/plain"}, i);
            } else {
                clip.addItem(i);
            }
        }
        assertTrue(envoyer(v, DragEvent.ACTION_DRAG_STARTED, y, local, clip));
        envoyer(v, DragEvent.ACTION_DRAG_ENTERED, y, local, clip);
        boolean pris = envoyer(v, DragEvent.ACTION_DROP, y, local, clip);
        envoyer(v, DragEvent.ACTION_DRAG_ENDED, y, local, clip);
        return pris;
    }

    /** Laisse finir la copie, faite sur un autre thread. */
    private String recusApres() throws Exception {
        for (int i = 0; i < 40; i++) {
            Thread.sleep(10);
            e.attendre(10);
        }
        return recus();
    }

    @Test
    public void deposer() throws Exception {
        Uri u = Uri.parse("content://autre.application/7");
        Shadows.shadowOf(e.activity.getContentResolver()).registerInputStream(u, new ByteArrayInputStream("salut".getBytes()));
        View canevas = e.host().node(2).view, liste = e.host().node(3).view;
        assertTrue(deposer(canevas, 10, null, u.toString()));
        assertEquals("2 None fichier=salut", recusApres());

        View deuxieme = ((android.widget.ListView) liste).getChildAt(1);
        Shadows.shadowOf(e.activity.getContentResolver()).registerInputStream(u, new ByteArrayInputStream("salut".getBytes()));
        assertTrue(deposer(liste, deuxieme.getTop() + 5, null, u.toString()));
        assertEquals("3 Some(1) fichier=salut", recusApres());
        assertFalse("sans fichier", deposer(canevas, 10, null));
    }

    /** Une autre application ne nous fait pas lire nos propres fichiers. */
    @Test
    public void deposerNosFichiers() throws Exception {
        File secret = fichier("secret.txt", "secret");
        View canevas = e.host().node(2).view;
        Uri notre = SharedFiles.publish(e.activity, AUTORITE, secret);
        deposer(canevas, 10, null, "file://" + secret.getPath(), notre.toString(), "content://0@" + AUTORITE + notre.getPath());
        assertEquals("", recusApres());
        // Glissé d'un autre widget de l'application : permis.
        deposer(e.host().node(3).view, 199, "ici", notre.toString());
        assertTrue(recusApres().endsWith("secret.txt=secret"));
    }

    // ── Glisser ─────────────────────────────────────────────────────────

    @Test
    public void emporter() throws Exception {
        List<File> note = new ArrayList<>();
        note.add(fichier("note a lire.txt", "bonjour"));
        ClipData clip = e.host().services.clip("", note, AUTORITE);
        assertEquals("text/plain", clip.getDescription().getMimeType(0));
        assertEquals("bonjour", lire(clip.getItemAt(0).getUri()));
        assertNotNull(clip.getItemAt(0).getUri().getLastPathSegment());
        // Ici, aucun système ne prend le glissement : le menu le remplace.
        e.host().node(2).longPress(10, 10, null, e.host().node(2).view);
        assertEquals("menu 2", recusApres());
    }
}
