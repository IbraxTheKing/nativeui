package ax.ibr.nativeui;

import java.nio.file.Path;
import java.util.Objects;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;

/**
 * L'application, une par processus. La créer d'abord ; sous macOS, sur le premier thread, avec
 * l'option `-XstartOnFirstThread` de Java ; sous Android, dans `NativeUiActivity.main`.
 *
 * <p>{@link #close} la détruit avec tout ce qui reste.
 */
public class Application implements AutoCloseable {
    /** L'application en cours ; du thread de l'interface seulement. */
    private static @Nullable Application current;

    private final long handle;
    /** Le système tient la boucle : elle tourne encore après {@link #run}. */
    private boolean external;
    private @Nullable Throwable failure;
    private @Nullable Consumer<Throwable> onError;

    /** `id` : « org.exemple.application ». */
    public Application(String id) {
        this(Abi.applicationCreate(Convert.text(id)));
    }

    Application(long handle) {
        this.handle = handle;
        current = this;
    }

    /** Version de la bibliothèque NativeUI. */
    public static String version() {
        return Abi.version();
    }

    public static boolean isUiThread() {
        return Abi.isUiThread();
    }

    /**
     * Exécute `function` dans le thread de l'interface. **S'appelle de n'importe quel thread**, et
     * rend la main tout de suite. Faux si l'application n'existe pas ou plus.
     */
    public static boolean post(Runnable function) {
        Objects.requireNonNull(function);
        try {
            Abi.applicationPost(new Callback(e -> function.run()));
            return true;
        } catch (InvalidStateException e) {
            return false;
        }
    }

    /**
     * {@link #post} sous la forme qu'attend {@link java.util.concurrent.CompletableFuture} :
     * `future.thenAcceptAsync(label::setText, Application.executor())`.
     */
    public static Executor executor() {
        return function -> {
            if (!post(function)) throw new RejectedExecutionException("aucune application NativeUI");
        };
    }

    /**
     * Fait tourner la boucle jusqu'à {@link #quit} ou à la fermeture de la dernière fenêtre, une
     * seule fois. Lève l'exception sortie d'un rappel.
     *
     * <p>Sous Android, rend la main tout de suite : l'application vit jusqu'à la fin de l'activité,
     * et une exception sortie d'un rappel l'arrête, comme toute autre.
     */
    public void run() {
        rethrow();
        Abi.applicationRun(handle);
        external = Abi.applicationIsRunning(handle);
        rethrow();
    }

    /** Vrai pendant {@link #run} ; sous Android, jusqu'à la fin de l'activité. */
    public boolean isRunning() {
        return Abi.objectIsAlive(handle) && Abi.applicationIsRunning(handle);
    }

    public void quit() {
        Abi.applicationQuit(handle);
    }

    /**
     * Reçoit les exceptions sorties des rappels, au lieu d'arrêter la boucle ; null : {@link #run}
     * les lève.
     */
    public void setOnError(@Nullable Consumer<Throwable> function) {
        onError = function;
    }

    /** Détruit l'application. Sans effet la seconde fois, et sous Android après {@link #run}. */
    @Override
    public void close() {
        if (current != this) return;
        Abi.objectDestroy(handle);
        if (!Abi.objectIsAlive(handle)) current = null;
    }

    /** Personne à qui rendre l'exception : elle arrête le programme. */
    private static void uncaught(Throwable t) {
        Thread thread = Thread.currentThread();
        thread.getUncaughtExceptionHandler().uncaughtException(thread, t);
    }

    static void fail(Throwable t) {
        Application app = current;
        if (app == null) {
            uncaught(t);
            return;
        }
        if (app.onError != null) {
            try {
                app.onError.accept(t);
                return;
            } catch (Throwable other) {
                t = other;
            }
        }
        if (app.external) {
            uncaught(t);
            return;
        }
        if (app.failure == null) app.failure = t;
        else app.failure.addSuppressed(t);
        try {
            app.quit();
        } catch (NativeUIException e) {
            // Déjà en train de se fermer.
        }
    }

    static void rethrow() {
        Application app = current;
        if (app == null || app.failure == null) return;
        Throwable t = app.failure;
        app.failure = null;
        Application.<RuntimeException>raise(t);
    }

    /** Une exception vérifiée ne peut venir que d'un autre langage, comme Kotlin. */
    @SuppressWarnings("unchecked")
    private static <T extends Throwable> void raise(Throwable t) throws T {
        throw (T) t;
    }

    public void setQuitOnLastWindow(boolean quit) {
        Abi.applicationSetQuitOnLastWindow(handle, quit);
    }

    /** Handle C, pour ce que cette interface ne couvre pas. */
    public long getHandle() {
        return handle;
    }

    public void setColorScheme(ColorScheme scheme) {
        Abi.applicationSetColorScheme(handle, scheme.value);
    }

    /** null : celle de l'utilisateur. */
    public void setAccentColor(@Nullable Color color) {
        Abi.applicationSetAccentColor(handle, Convert.color(color));
    }

    public boolean isDark() {
        return Abi.applicationIsDark(handle);
    }

    /** Langue du système, « fr-FR ». */
    public String getLocale() {
        return Abi.applicationLocale(handle);
    }

    public void setStyleSheet(String name, String source) {
        Abi.applicationSetStyleSheet(handle, Convert.text(name), Convert.text(source));
    }

    public void removeStyleSheet(String name) {
        Abi.applicationRemoveStyleSheet(handle, Convert.text(name));
    }

    /** Fait dire un message aux lecteurs d'écran. */
    public void announce(String message, Politeness when) {
        Abi.applicationAnnounce(handle, Convert.text(message), when.value);
    }

    public Platform getPlatform() {
        return Platform.of(Abi.applicationPlatform(handle));
    }

    /** « GTK 4.14 / libadwaita 1.5 ». */
    public String getToolkit() {
        return Abi.applicationToolkit(handle);
    }

    /** Ce système sait-il le faire ? */
    public Support support(Capability feature) {
        return Support.of(Abi.applicationSupport(handle, feature.value));
    }

    public void setClipboardText(String text) {
        Abi.applicationSetClipboardText(handle, Convert.text(text));
    }

    /** Lit le presse-papiers ; null s'il n'y a pas de texte. */
    public void requestClipboardText(Consumer<@Nullable String> function) {
        Objects.requireNonNull(function);
        Abi.applicationRequestClipboardText(handle, new Callback(e -> function.accept(e.text)));
    }

    public void openUri(String uri) {
        Abi.applicationOpenUri(handle, Convert.text(uri));
    }

    public void notify(String title, String body) {
        Abi.applicationNotify(handle, Convert.text(title), Convert.text(body));
    }

    public void moveToTrash(Path file) {
        Abi.applicationMoveToTrash(handle, Convert.path(file));
    }

    public void revealFile(Path file) {
        Abi.applicationRevealFile(handle, Convert.path(file));
    }

    public Connection onStarted(Runnable function) {
        return connect(Abi.EVENT_STARTED, e -> function.run());
    }

    public Connection onSuspended(Runnable function) {
        return connect(Abi.EVENT_SUSPENDED, e -> function.run());
    }

    public Connection onResumed(Runnable function) {
        return connect(Abi.EVENT_RESUMED, e -> function.run());
    }

    /** La boucle est arrêtée, les widgets existent encore. */
    public Connection onClosing(Runnable function) {
        return connect(Abi.EVENT_CLOSING, e -> function.run());
    }

    /** Reçoit true si l'apparence est sombre. */
    public Connection onAppearanceChanged(Consumer<Boolean> function) {
        return connect(Abi.EVENT_APPEARANCE_CHANGED, e -> function.accept(e.checked));
    }

    private Connection connect(int kind, Consumer<Event> function) {
        return new Connection(Abi.objectConnect(handle, kind, new Callback(function)));
    }
}
