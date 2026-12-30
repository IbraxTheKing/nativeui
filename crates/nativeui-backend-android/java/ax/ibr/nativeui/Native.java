package ax.ibr.nativeui;

/**
 * Moitié Rust de NativeUI. {@link #start} est écrite par la macro
 * {@code nativeui_mobile::entry_point!} dans la bibliothèque de
 * l'application ; elle enregistre les autres méthodes.
 */
final class Native {
    private Native() {}

    static native void start(Host host);

    static native void event(String json);

    /** Vrai si le minuteur doit être relancé. */
    static native boolean timer(long token);

    static native void drain();

    static native void reply(long token, String json);

    static native void stop();

    /** Tracé d'une icône (boîte 256 × 256), lu par {@link DrawOps#path}. */
    static native byte[] icon(String name);
}
