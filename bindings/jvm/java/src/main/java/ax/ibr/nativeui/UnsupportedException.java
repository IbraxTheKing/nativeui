package ax.ibr.nativeui;

/** Ce système ne sait pas le faire ; {@link Application#support} le dit d'avance. */
public final class UnsupportedException extends NativeUIException {
    private static final long serialVersionUID = 1;

    UnsupportedException(int code, String message) {
        super(code, message);
    }
}
