package ax.ibr.nativeui;

/** Pas maintenant : application absente, page déjà placée… */
public final class InvalidStateException extends NativeUIException {
    private static final long serialVersionUID = 1;

    InvalidStateException(int code, String message) {
        super(code, message);
    }
}
