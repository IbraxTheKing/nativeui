package ax.ibr.nativeui;

/** Appel hors du thread de l'interface : passer par {@link Application#post}. */
public final class UiThreadException extends NativeUIException {
    private static final long serialVersionUID = 1;

    UiThreadException(int code, String message) {
        super(code, message);
    }
}
