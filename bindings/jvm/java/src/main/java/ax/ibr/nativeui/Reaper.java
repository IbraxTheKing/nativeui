package ax.ibr.nativeui;

import java.lang.ref.PhantomReference;
import java.lang.ref.ReferenceQueue;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Rend à la bibliothèque les objets que Java a oubliés. {@link java.lang.ref.Cleaner} ferait la
 * même chose, mais Android ne l'a que depuis la version 13.
 */
final class Reaper extends PhantomReference<NativeObject> {
    private static final ReferenceQueue<NativeObject> FORGOTTEN = new ReferenceQueue<>();
    /** Une référence oubliée elle-même ne serait jamais signalée. */
    private static final Set<Reaper> WATCHED = ConcurrentHashMap.newKeySet();

    static {
        Thread thread = new Thread(Reaper::run, "nativeui-reaper");
        thread.setDaemon(true);
        // Celui de l'application le retiendrait en mémoire dans un serveur.
        thread.setContextClassLoader(null);
        thread.start();
    }

    private final long handle;

    private Reaper(NativeObject object, long handle) {
        super(object, FORGOTTEN);
        this.handle = handle;
    }

    static void watch(NativeObject object, long handle) {
        WATCHED.add(new Reaper(object, handle));
    }

    private static void run() {
        while (true) {
            try {
                Reaper r = (Reaper) FORGOTTEN.remove();
                WATCHED.remove(r);
                Abi.objectRelease(r.handle);
            } catch (InterruptedException e) {
                // Personne n'arrête ce thread, qui finit avec le programme.
            }
        }
    }
}
