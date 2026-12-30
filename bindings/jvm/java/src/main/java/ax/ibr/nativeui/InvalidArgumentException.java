package ax.ibr.nativeui;

/** Valeur refusée ; rien n'a changé. */
public final class InvalidArgumentException extends NativeUIException {
    private static final long serialVersionUID = 1;

    InvalidArgumentException(int code, String message) {
        super(code, message);
    }
}
