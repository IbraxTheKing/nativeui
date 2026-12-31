package ax.ibr.nativeui;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.os.Build;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.WindowManager;

/**
 * Activité unique d'une application NativeUI.
 *
 * <p>En Java ou en Kotlin, l'étendre et écrire {@link #main}. En Rust, C ou C++, la
 * déclarer telle quelle, avec le nom de la bibliothèque de l'application dans la
 * métadonnée {@code ax.ibr.nativeui.library} : c'est cette bibliothèque qui contient le
 * point d'entrée.
 *
 * <p>Dans les deux cas, déclarer dans le manifeste les changements de configuration
 * {@code orientation|screenSize|smallestScreenSize|screenLayout|density|fontScale|uiMode|locale|layoutDirection|keyboard|keyboardHidden|navigation} :
 * l'activité n'est alors pas recréée à une rotation.
 */
public class NativeUiActivity extends Activity {
    /** Application en cours dans ce processus. */
    private static Host running;

    private Host host;
    private boolean stopped;

    /**
     * L'application : créer {@code Application}, montrer une fenêtre, appeler {@code run}, qui
     * rend la main tout de suite. Appelée à chaque création de l'activité, donc parfois
     * plusieurs fois dans le même processus.
     */
    protected void main() {
        throw new IllegalStateException(getClass().getName() + " : redéfinir main(), ou donner la bibliothèque de l'application dans la métadonnée ax.ibr.nativeui.library");
    }

    /**
     * Charge la bibliothèque native : celle de la métadonnée {@code ax.ibr.nativeui.library},
     * sinon celle de NativeUI pour Java. À redéfinir pour la charger autrement.
     */
    protected void loadLibrary() {
        try {
            Bundle meta = getPackageManager().getActivityInfo(getComponentName(), PackageManager.GET_META_DATA).metaData;
            String name = meta == null ? null : meta.getString("ax.ibr.nativeui.library");
            System.loadLibrary(name == null ? "nativeui_jni" : name);
        } catch (PackageManager.NameNotFoundException e) {
            throw new IllegalStateException(e);
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        // Les vues sont reconstruites par l'application, pas par Android.
        super.onCreate(null);
        requestWindowFeature(android.view.Window.FEATURE_NO_TITLE);
        getWindow().setDecorFitsSystemWindows(false);
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        WindowManager.LayoutParams p = getWindow().getAttributes();
        p.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        getWindow().setAttributes(p);
        loadLibrary();
        // Android détruit souvent l'activité précédente après avoir créé celle-ci.
        if (running != null) {
            running.destroy();
        }
        host = new Host(this);
        running = host;
        setContentView(host.root);
        if (Build.VERSION.SDK_INT >= 33) {
            host.back = new BackCallback(this, host);
        }
        host.start();
    }

    Host host() {
        return host;
    }

    @Override
    protected void onStart() {
        super.onStart();
        if (stopped) {
            stopped = false;
            host.emit("Resumed", 0);
        }
    }

    @Override
    protected void onStop() {
        super.onStop();
        stopped = true;
        host.emit("Suspended", 0);
    }

    @Override
    protected void onDestroy() {
        host.destroy();
        if (running == host) {
            running = null;
        }
        super.onDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        host.focusChanged(focused);
    }

    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        host.configurationChanged();
    }

    /** Avant Android 13, ou si l'application n'a pas activé le nouveau retour. */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (!host.handleBack()) {
            super.onBackPressed();
        }
    }

    /** Raccourcis de l'application, si aucune vue n'a pris la touche. */
    @Override
    public boolean onKeyDown(int code, KeyEvent e) {
        return host.shortcut(e) || super.onKeyDown(code, e);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        host.services.activityResult(request, result, data);
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] names, int[] results) {
        super.onRequestPermissionsResult(request, names, results);
        host.services.permissionResult(request);
    }
}
