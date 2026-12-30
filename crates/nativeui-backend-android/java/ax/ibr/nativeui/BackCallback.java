package ax.ibr.nativeui;

import android.annotation.TargetApi;
import android.app.Activity;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;

/**
 * Retour à partir d'Android 13 : inscrit seulement quand NativeUI a quelque
 * chose à faire du geste, pour laisser au système son animation prédictive
 * de sortie.
 */
@TargetApi(33)
final class BackCallback {
    private final Activity activity;
    private final OnBackInvokedCallback callback;
    private boolean registered;

    BackCallback(Activity activity, Host host) {
        this.activity = activity;
        this.callback = host::handleBack;
    }

    void set(boolean on) {
        if (on == registered) {
            return;
        }
        registered = on;
        OnBackInvokedDispatcher d = activity.getOnBackInvokedDispatcher();
        if (on) {
            d.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback);
        } else {
            d.unregisterOnBackInvokedCallback(callback);
        }
    }
}
