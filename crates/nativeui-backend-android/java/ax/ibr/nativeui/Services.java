package ax.ibr.nativeui;

import android.Manifest;
import android.app.ActivityManager;
import android.app.AlertDialog;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.net.Uri;
import android.os.Build;
import android.print.PrintManager;
import android.provider.OpenableColumns;
import android.view.DragAndDropPermissions;
import android.view.DragEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.InputMethodManager;
import android.webkit.MimeTypeMap;
import android.widget.Button;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.EditText;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Services du système demandés par Rust. */
final class Services {
    /** Le système a refusé ou échoué : devient {@code PlatformError::Failed}. */
    static final class Refused extends Exception {
        Refused(String message) {
            super(message);
        }
    }

    private static final String CHANNEL = "nativeui";

    private final Host host;
    /** Demandes parties vers une autre activité, par code. */
    private final Map<Integer, Long> files = new HashMap<>();
    private final Map<Integer, Object[]> permissions = new HashMap<>();
    private final List<AlertDialog> dialogs = new ArrayList<>();
    private int nextRequest = 1;
    private int nextNotification = 1;

    Services(Host host) {
        this.host = host;
    }

    void destroy() {
        for (AlertDialog d : new ArrayList<>(dialogs)) {
            d.setOnDismissListener(null);
            d.dismiss();
        }
    }

    Object call(String name, Object a) throws JSONException, Refused {
        JSONArray list = a instanceof JSONArray ? (JSONArray) a : null;
        switch (name) {
            case "info": return Node.array(Build.VERSION.SDK_INT, Build.VERSION.RELEASE);
            case "locale": return host.activity.getResources().getConfiguration().getLocales().get(0).toLanguageTag();
            case "appearance": return host.appearance();
            case "colorScheme": host.setScheme((String) a); return null;
            case "accentColor": host.setAccent(a == null ? null : ((Number) a).intValue()); return null;
            case "quit": host.activity.finish(); return null;
            case "startTimer": host.startTimer(list.getLong(0), list.getLong(1)); return null;
            case "stopTimer": host.stopTimer(((Number) a).longValue()); return null;
            case "setClipboard": clipboard().setPrimaryClip(ClipData.newPlainText("", (String) a)); return null;
            case "getClipboard": return clipboardText();
            case "bounds": return bounds(((Number) a).longValue());
            case "accessible": return accessible(((Number) a).longValue());
            case "openUri": if (!openUri((String) a)) throw new Refused("aucune application pour ouvrir " + a); return null;
            case "notify": notifyUser(list.getString(0), list.getString(1)); return null;
            case "print": print(list.getLong(0), list.getJSONArray(1)); return null;
            case "share": share(list.getString(0), list.getString(1), list.getJSONArray(2)); return null;
            case "system": return system();
            case "cacheDir": return host.activity.getCacheDir().getPath();
            case "announce": announce(list); return null;
            case "softKeyboard": softKeyboard(list.getBoolean(1)); return null;
            case "orientationLock": orientation((String) a); return null;
            case "grab": grab(list.getLong(0), list.getString(1)); return null;
            case "dialog": dialog(list.getLong(0), list.getJSONObject(1)); return null;
            case "openFiles": openFiles(list.getLong(0), list.getJSONArray(1)); return null;
            case "permission": permission(list.getLong(0), list.getString(1)); return null;
            default: throw new Refused("service inconnu : " + name);
        }
    }

    // ── Presse-papiers, liens, notifications ────────────────────────────

    private ClipboardManager clipboard() {
        return host.activity.getSystemService(ClipboardManager.class);
    }

    private String clipboardText() {
        ClipData d = clipboard().getPrimaryClip();
        CharSequence s = d == null || d.getItemCount() == 0 ? null : d.getItemAt(0).coerceToText(host.activity);
        return s == null ? null : s.toString();
    }

    boolean openUri(String uri) {
        try {
            host.activity.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(uri)));
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            return false;
        }
    }

    private void notifyUser(String title, String body) throws Refused {
        NotificationManager m = host.activity.getSystemService(NotificationManager.class);
        if (!m.areNotificationsEnabled()) {
            throw new Refused("notifications non autorisées : demander Permission::Notifications d'abord");
        }
        CharSequence app = host.activity.getApplicationInfo().loadLabel(host.activity.getPackageManager());
        m.createNotificationChannel(new NotificationChannel(CHANNEL, app, NotificationManager.IMPORTANCE_DEFAULT));
        int icon = host.activity.getApplicationInfo().icon;
        Intent open = new Intent(host.activity, host.activity.getClass()).setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
        m.notify(nextNotification++, new Notification.Builder(host.activity, CHANNEL)
                .setSmallIcon(icon != 0 ? icon : android.R.drawable.ic_dialog_info)
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(new Notification.BigTextStyle().bigText(body))
                .setContentIntent(PendingIntent.getActivity(host.activity, 0, open, PendingIntent.FLAG_IMMUTABLE))
                .setAutoCancel(true)
                .build());
    }

    @SuppressWarnings("deprecation")
    private void announce(JSONArray a) throws JSONException {
        Node n = a.isNull(0) ? null : host.node(a.getLong(0));
        View v = n != null ? n.view : host.root;
        v.announceForAccessibility(a.getString(1));
    }

    // ── Impression, partage, appareil ───────────────────────────────────

    /** Les fichiers, chacun à une adresse que l'autre application peut lire. */
    ClipData clip(String label, List<File> files, String authority) throws IOException {
        ClipData clip = null;
        java.util.Set<String> types = new java.util.LinkedHashSet<>();
        List<ClipData.Item> items = new ArrayList<>();
        for (File f : files) {
            items.add(new ClipData.Item(SharedFiles.publish(host.activity, authority, f)));
            types.add(SharedFiles.type(f.getName()));
        }
        for (ClipData.Item i : items) {
            if (clip == null) {
                clip = new ClipData(label, types.toArray(new String[0]), i);
            } else {
                clip.addItem(i);
            }
        }
        return clip;
    }

    /** Type commun : « image/png », « image/* » ou « *\/* ». */
    private static String common(ClipDescription d) {
        String all = d.getMimeType(0);
        for (int i = 1; i < d.getMimeTypeCount(); i++) {
            String family = all.substring(0, all.indexOf('/') + 1);
            all = d.getMimeType(i).startsWith(family) ? family + "*" : "*/*";
        }
        return all;
    }

    private void share(String title, String text, JSONArray paths) throws JSONException, Refused {
        Intent i = new Intent(Intent.ACTION_SEND).setType("text/plain");
        if (!text.isEmpty()) {
            i.putExtra(Intent.EXTRA_TEXT, text);
        }
        if (paths.length() > 0) {
            String authority = SharedFiles.authority(host.activity);
            if (authority == null) {
                throw new Refused("partager un fichier demande <provider android:name=\"ax.ibr.nativeui.SharedFiles\"> dans le manifeste (docs/architecture/android.md)");
            }
            List<File> files = new ArrayList<>();
            for (int k = 0; k < paths.length(); k++) {
                files.add(new File(paths.getString(k)));
            }
            ClipData clip;
            try {
                clip = clip(title, files, authority);
            } catch (IOException e) {
                throw new Refused(e.getMessage());
            }
            // Le droit de lecture suit le presse-papiers de l'intention.
            i.setClipData(clip);
            i.setType(common(clip.getDescription())).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            if (clip.getItemCount() == 1) {
                i.putExtra(Intent.EXTRA_STREAM, clip.getItemAt(0).getUri());
            } else {
                ArrayList<Uri> uris = new ArrayList<>();
                for (int k = 0; k < clip.getItemCount(); k++) {
                    uris.add(clip.getItemAt(k).getUri());
                }
                i.setAction(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris);
            }
        }
        if (!title.isEmpty()) {
            i.putExtra(Intent.EXTRA_SUBJECT, title).putExtra(Intent.EXTRA_TITLE, title);
        }
        try {
            host.activity.startActivity(Intent.createChooser(i, title.isEmpty() ? null : title));
        } catch (ActivityNotFoundException e) {
            throw new Refused("aucune application pour partager");
        }
    }

    @SuppressWarnings("deprecation")
    private JSONArray system() throws JSONException {
        ActivityManager.MemoryInfo m = new ActivityManager.MemoryInfo();
        host.activity.getSystemService(ActivityManager.class).getMemoryInfo(m);
        android.util.DisplayMetrics d = new android.util.DisplayMetrics();
        android.view.Display screen = host.activity.getWindowManager().getDefaultDisplay();
        screen.getRealMetrics(d);
        float scale = d.density > 0 ? d.density : 1;
        return Node.array(Build.MODEL, m.totalMem, d.widthPixels / scale, d.heightPixels / scale, scale, screen.getRefreshRate());
    }

    private void print(long token, JSONArray a) throws JSONException, Refused {
        PrintManager manager = host.activity.getSystemService(PrintManager.class);
        if (manager == null) {
            throw new Refused("cet appareil n'imprime pas");
        }
        String title = a.getString(0);
        manager.print(title, new PdfPrint(host, token, title, new File(a.getString(1))), null);
    }

    // ── Fenêtre ─────────────────────────────────────────────────────────

    private JSONArray bounds(long id) throws JSONException {
        Node n = host.node(id);
        if (n == null || !n.view.isShown() || !n.view.isLaidOut()) {
            return null;
        }
        int[] at = new int[2], origin = new int[2];
        n.view.getLocationInWindow(at);
        host.root.getLocationInWindow(origin);
        Theme t = host.theme;
        return Node.array(t.dp(at[0] - origin[0]), t.dp(at[1] - origin[1]), t.dp(n.view.getWidth()), t.dp(n.view.getHeight()));
    }

    /** Ce que lit TalkBack : le nœud que la vue donne au système. */
    private JSONArray accessible(long id) throws JSONException {
        Node n = host.node(id);
        if (n == null) {
            return null;
        }
        AccessibilityNodeInfo info = n.view.createAccessibilityNodeInfo();
        String name = string(info.getContentDescription());
        if (name.isEmpty()) {
            name = string(n.view instanceof EditText ? info.getHintText() : info.getText());
        }
        String value = info.isCheckable() ? (info.isChecked() ? "1" : "0") : "";
        String state = string(info.getStateDescription());
        if (!state.isEmpty()) {
            value += (value.isEmpty() ? "" : ", ") + state;
        }
        int important = n.view.getImportantForAccessibility();
        boolean hidden = important == View.IMPORTANT_FOR_ACCESSIBILITY_NO || important == View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS;
        JSONArray a = new JSONArray();
        return a.put(string(info.getClassName())).put(name).put(string(info.getTooltipText())).put(value).put(hidden);
    }

    private static String string(CharSequence s) {
        return s == null ? "" : s.toString();
    }

    private void softKeyboard(boolean on) {
        View focus = host.activity.getCurrentFocus();
        InputMethodManager m = host.activity.getSystemService(InputMethodManager.class);
        if (on) {
            m.showSoftInput(focus != null ? focus : host.root, 0);
            return;
        }
        WindowInsetsController c = host.root.getWindowInsetsController();
        if (c != null) {
            c.hide(WindowInsets.Type.ime());
        }
    }

    private void orientation(String lock) {
        host.activity.setRequestedOrientation(lock.equals("Portrait") ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
                : lock.equals("Landscape") ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE : ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
    }

    private void grab(long id, String path) throws Refused {
        Node n = host.node(id);
        if (n == null || n.view.getWidth() == 0) {
            throw new Refused("fenêtre inconnue ou non affichée");
        }
        Bitmap b = Bitmap.createBitmap(n.view.getWidth(), n.view.getHeight(), Bitmap.Config.ARGB_8888);
        n.view.draw(new Canvas(b));
        try (FileOutputStream out = new FileOutputStream(path)) {
            b.compress(Bitmap.CompressFormat.PNG, 100, out);
        } catch (IOException e) {
            throw new Refused(e.getMessage());
        }
    }

    // ── Dialogues ───────────────────────────────────────────────────────

    private void dialog(long token, JSONObject d) throws JSONException {
        Theme theme = host.theme;
        JSONArray buttons = d.getJSONArray("buttons");
        BoxPane body = new BoxPane(theme.context, false);
        body.spacing = theme.px(16);
        body.setPadding(theme.px(24), theme.px(8), theme.px(24), theme.px(16));
        EditText field = null;
        if (!d.isNull("input")) {
            JSONObject input = d.getJSONObject("input");
            field = new EditText(theme.context);
            field.setSingleLine(true);
            field.setText(input.getString("text"));
            field.setHint(input.getString("placeholder"));
            JSONArray s = input.optJSONArray("selection");
            int n = field.length();
            field.setSelection(s == null ? 0 : Math.min(n, s.getInt(0)), s == null ? n : Math.min(n, s.getInt(1)));
            body.addView(field, new Pane.Lp());
        }
        BoxPane row = new BoxPane(theme.context, buttons.length() <= 3);
        row.spacing = theme.px(8);
        body.addView(row, new Pane.Lp().align("End", "End"));
        AlertDialog dialog = new AlertDialog.Builder(theme.context)
                .setTitle(d.getString("title"))
                .setMessage(d.getString("message").isEmpty() ? null : d.getString("message"))
                .setView(body)
                .create();
        EditText text = field;
        Integer[] chosen = {null};
        Button main = null;
        // Convention Android : renoncer d'abord, l'action principale en dernier.
        for (int pass = 0; pass < 3; pass++) {
            for (int i = 0; i < buttons.length(); i++) {
                String role = buttons.getJSONArray(i).getString(1);
                if ((role.equals("Cancel") ? 0 : role.equals("Default") ? 2 : 1) != pass) {
                    continue;
                }
                int index = i;
                Button b = Popup.button(theme, buttons.getJSONArray(i).getString(0), role);
                b.setOnClickListener(v -> {
                    chosen[0] = index;
                    dialog.dismiss();
                });
                row.addView(b, new Pane.Lp());
                main = role.equals("Default") ? b : main;
            }
        }
        if (text != null && main != null) {
            Button enter = main;
            text.setOnEditorActionListener((v, action, key) -> enter.performClick());
            dialog.getWindow().setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE);
        }
        dialog.setOnDismissListener(x -> {
            dialogs.remove(dialog);
            host.reply(token, Node.array(chosen[0], text == null ? "" : text.getText().toString()));
        });
        dialogs.add(dialog);
        dialog.show();
    }

    // ── Fichiers ────────────────────────────────────────────────────────

    private void openFiles(long token, JSONArray a) throws JSONException, Refused {
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
        i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, a.getBoolean(0));
        List<String> types = new ArrayList<>();
        JSONArray extensions = a.getJSONArray(1);
        for (int k = 0; k < extensions.length(); k++) {
            String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extensions.getString(k).toLowerCase(java.util.Locale.ROOT));
            if (type == null) {
                // Extension sans type connu : la filtrer cacherait ces fichiers.
                types.clear();
                break;
            }
            types.add(type);
        }
        if (!types.isEmpty()) {
            i.putExtra(Intent.EXTRA_MIME_TYPES, types.toArray(new String[0]));
        }
        int request = nextRequest++;
        try {
            host.activity.startActivityForResult(i, request);
        } catch (ActivityNotFoundException e) {
            throw new Refused("aucun sélecteur de fichiers sur cet appareil");
        }
        files.put(request, token);
    }

    void activityResult(int request, int result, Intent data) {
        Long token = files.remove(request);
        if (token == null) {
            return;
        }
        List<Uri> uris = new ArrayList<>();
        if (result == android.app.Activity.RESULT_OK && data != null) {
            if (data.getClipData() != null) {
                for (int i = 0; i < data.getClipData().getItemCount(); i++) {
                    uris.add(data.getClipData().getItemAt(i).getUri());
                }
            } else if (data.getData() != null) {
                uris.add(data.getData());
            }
        }
        copyAll(uris, paths -> host.reply(token, paths));
    }

    /** Hors du thread UI : un gros fichier ne doit pas figer l'interface. */
    private void copyAll(List<Uri> uris, Consumer<JSONArray> done) {
        new Thread(() -> {
            JSONArray paths = new JSONArray();
            for (Uri u : uris) {
                try {
                    paths.put(copy(u).getPath());
                } catch (IOException | SecurityException e) {
                    android.util.Log.e("NativeUI", "fichier illisible : " + u, e);
                }
            }
            host.later(() -> done.accept(paths));
        }).start();
    }

    /** Copie des fichiers déposés. {@code local} : ils viennent d'ici. */
    void receive(DragEvent e, List<Uri> uris, boolean local, Consumer<JSONArray> done) {
        DragAndDropPermissions access = host.activity.requestDragAndDropPermissions(e);
        List<Uri> safe = new ArrayList<>();
        for (Uri u : uris) {
            if (local || foreign(u)) {
                safe.add(u);
            } else {
                android.util.Log.e("NativeUI", "dépôt refusé : " + u);
            }
        }
        copyAll(safe, paths -> {
            if (access != null) {
                access.release();
            }
            done.accept(paths);
        });
    }

    /**
     * Une autre application ne doit pas nous faire lire nos propres fichiers :
     * ni {@code file://}, ni un fournisseur de cette application.
     */
    private boolean foreign(Uri u) {
        if (!"content".equals(u.getScheme()) || u.getAuthority() == null) {
            return false;
        }
        // « 10@autorité » désigne un autre utilisateur de l'appareil.
        String authority = u.getAuthority().substring(u.getAuthority().lastIndexOf('@') + 1);
        ProviderInfo p = host.activity.getPackageManager().resolveContentProvider(authority, 0);
        return p == null || !host.activity.getPackageName().equals(p.packageName);
    }

    /** Copie dans le cache, sous le nom d'origine et dans son propre dossier. */
    private File copy(Uri uri) throws IOException {
        String name = null;
        try (Cursor c = host.activity.getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                name = c.getString(0);
            }
        }
        // Le nom vient d'une autre application : jamais un chemin.
        name = name == null ? "fichier" : new File(name).getName();
        File dir = new File(host.activity.getCacheDir(), "nativeui/" + java.util.UUID.randomUUID());
        File out = new File(dir, name.isEmpty() || name.equals("..") || name.equals(".") ? "fichier" : name);
        if (!dir.mkdirs()) {
            throw new IOException("dossier de cache inaccessible");
        }
        try (InputStream in = host.activity.getContentResolver().openInputStream(uri); OutputStream o = new FileOutputStream(out)) {
            if (in == null) {
                throw new IOException("contenu inaccessible");
            }
            byte[] buffer = new byte[1 << 16];
            for (int n = in.read(buffer); n > 0; n = in.read(buffer)) {
                o.write(buffer, 0, n);
            }
        }
        return out;
    }

    // ── Autorisations ───────────────────────────────────────────────────

    private static String[] names(String permission) {
        switch (permission) {
            case "Camera": return new String[] {Manifest.permission.CAMERA};
            case "Microphone": return new String[] {Manifest.permission.RECORD_AUDIO};
            case "Location": return new String[] {Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION};
            case "Notifications": return Build.VERSION.SDK_INT >= 33 ? new String[] {Manifest.permission.POST_NOTIFICATIONS} : new String[0];
            default:
                return Build.VERSION.SDK_INT >= 34 ? new String[] {Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED}
                        : new String[] {Build.VERSION.SDK_INT >= 33 ? Manifest.permission.READ_MEDIA_IMAGES : Manifest.permission.READ_EXTERNAL_STORAGE};
        }
    }

    private boolean granted(String name) {
        return host.activity.checkSelfPermission(name) == PackageManager.PERMISSION_GRANTED;
    }

    /** La première autorisation donne l'accès complet, la seconde un accès réduit. */
    private String status(String[] names) {
        if (names.length == 0 || granted(names[0])) {
            return "Granted";
        }
        return names.length > 1 && granted(names[1]) ? "Limited" : null;
    }

    private void permission(long token, String permission) throws Refused {
        String[] names = names(permission);
        String known = status(names);
        if ("Granted".equals(known)) {
            host.later(() -> host.reply(token, known));
            return;
        }
        try {
            List<String> declared = java.util.Arrays.asList(java.util.Objects.requireNonNullElse(
                    host.activity.getPackageManager().getPackageInfo(host.activity.getPackageName(), PackageManager.GET_PERMISSIONS).requestedPermissions, new String[0]));
            if (!declared.contains(names[0])) {
                throw new Refused(names[0] + " absente du manifeste Android");
            }
        } catch (PackageManager.NameNotFoundException e) {
            throw new Refused(e.getMessage());
        }
        int request = nextRequest++;
        permissions.put(request, new Object[] {token, names});
        host.activity.requestPermissions(names, request);
    }

    void permissionResult(int request) {
        Object[] r = permissions.remove(request);
        if (r == null) {
            return;
        }
        String[] names = (String[]) r[1];
        String s = status(names);
        if (s == null) {
            // Après un refus, Android ne propose d'explication que s'il
            // accepte encore de poser la question.
            s = host.activity.shouldShowRequestPermissionRationale(names[0]) ? "Denied" : "Blocked";
        }
        host.reply((Long) r[0], s);
    }
}
