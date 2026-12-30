package ax.ibr.nativeui;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.List;
import java.util.Locale;
import java.util.UUID;

/**
 * Donne à une autre application les fichiers que l'utilisateur partage ou
 * fait glisser, et seulement eux, en lecture. À déclarer dans le manifeste :
 *
 * <pre>{@code
 * <provider
 *     android:name="ax.ibr.nativeui.SharedFiles"
 *     android:authorities="${applicationId}.nativeui.files"
 *     android:exported="false"
 *     android:grantUriPermissions="true" />
 * }</pre>
 *
 * Chaque adresse est tirée au hasard. Le chemin qu'elle désigne est noté dans
 * le cache : l'autre application peut lire après la fin du processus.
 */
public final class SharedFiles extends ContentProvider {
    private static final long KEPT_MS = 7L * 24 * 3600 * 1000;

    /** Autorité déclarée par l'application, ou {@code null}. */
    static String authority(Context c) {
        try {
            PackageInfo p = c.getPackageManager().getPackageInfo(c.getPackageName(), PackageManager.GET_PROVIDERS);
            if (p.providers != null) {
                for (ProviderInfo i : p.providers) {
                    if (SharedFiles.class.getName().equals(i.name) && i.authority != null) {
                        return i.authority.split(";")[0];
                    }
                }
            }
        } catch (PackageManager.NameNotFoundException e) {
            throw new IllegalStateException(e);
        }
        return null;
    }

    private static File entries(Context c) {
        return new File(c.getCacheDir(), "nativeui-shared");
    }

    /** Adresse à donner à l'autre application, avec un droit de lecture. */
    static Uri publish(Context c, String authority, File file) throws IOException {
        if (!file.isFile() || !file.canRead()) {
            throw new IOException("fichier absent, illisible, ou dossier : " + file);
        }
        File dir = entries(c);
        if (!dir.isDirectory() && !dir.mkdirs()) {
            throw new IOException("cache inaccessible");
        }
        File[] old = dir.listFiles();
        for (File f : old == null ? new File[0] : old) {
            if (f.lastModified() < System.currentTimeMillis() - KEPT_MS) {
                f.delete();
            }
        }
        String token = UUID.randomUUID().toString();
        Files.write(new File(dir, token).toPath(), file.getCanonicalPath().getBytes(StandardCharsets.UTF_8));
        return new Uri.Builder().scheme("content").authority(authority).appendPath(token).appendPath(file.getName()).build();
    }

    static String type(String name) {
        String ext = name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        String t = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
        return t == null ? "application/octet-stream" : t;
    }

    private File file(Uri uri) throws FileNotFoundException {
        List<String> path = uri.getPathSegments();
        try {
            // Relu comme UUID : jamais un chemin.
            String token = UUID.fromString(path.get(0)).toString();
            byte[] target = Files.readAllBytes(new File(entries(getContext()), token).toPath());
            return new File(new String(target, StandardCharsets.UTF_8));
        } catch (IOException | IllegalArgumentException | IndexOutOfBoundsException e) {
            throw new FileNotFoundException("adresse inconnue ou périmée");
        }
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public String getType(Uri uri) {
        try {
            return type(file(uri).getName());
        } catch (FileNotFoundException e) {
            return null;
        }
    }

    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] args, String order) {
        File f;
        try {
            f = file(uri);
        } catch (FileNotFoundException e) {
            return null;
        }
        MatrixCursor c = new MatrixCursor(columns != null ? columns : new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE}, 1);
        MatrixCursor.RowBuilder row = c.newRow();
        for (String name : c.getColumnNames()) {
            row.add(name.equals(OpenableColumns.DISPLAY_NAME) ? f.getName() : name.equals(OpenableColumns.SIZE) ? (Object) f.length() : null);
        }
        return c;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!mode.equals("r")) {
            throw new FileNotFoundException("lecture seule");
        }
        return ParcelFileDescriptor.open(file(uri), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public Uri insert(Uri uri, ContentValues v) {
        throw new UnsupportedOperationException("lecture seule");
    }

    @Override
    public int delete(Uri uri, String where, String[] args) {
        throw new UnsupportedOperationException("lecture seule");
    }

    @Override
    public int update(Uri uri, ContentValues v, String where, String[] args) {
        throw new UnsupportedOperationException("lecture seule");
    }
}
