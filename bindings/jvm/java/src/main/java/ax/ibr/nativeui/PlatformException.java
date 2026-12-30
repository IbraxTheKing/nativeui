package ax.ibr.nativeui;

/** Le système a refusé. */
public final class PlatformException extends NativeUIException {
    private static final long serialVersionUID = 1;

    PlatformException(int code, String message) {
        super(code, message);
    }
}
