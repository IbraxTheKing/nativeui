package ax.ibr.nativeui;

/** L'objet n'existe plus. */
public final class DestroyedException extends NativeUIException {
    private static final long serialVersionUID = 1;

    DestroyedException(int code, String message) {
        super(code, message);
    }
}
