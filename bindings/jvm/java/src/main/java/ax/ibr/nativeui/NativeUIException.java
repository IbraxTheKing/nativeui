package ax.ibr.nativeui;

/** Appel refusé, ou impossible sur ce système. */
public class NativeUIException extends RuntimeException {
    private static final long serialVersionUID = 1;

    private final int code;

    NativeUIException(int code, String message) {
        super(message);
        this.code = code;
    }

    /** Code `NuiStatus` de l'interface C. */
    public int getCode() {
        return code;
    }

    static NativeUIException of(int code, String message) {
        switch (code) {
            case Abi.ERROR_NULL_ARGUMENT:
            case Abi.ERROR_INVALID_ARGUMENT:
            case Abi.ERROR_INVALID_UTF8:
            case Abi.ERROR_WRONG_TYPE:
                return new InvalidArgumentException(code, message);
            case Abi.ERROR_INVALID_HANDLE:
                return new DestroyedException(code, message);
            case Abi.ERROR_WRONG_THREAD:
                return new UiThreadException(code, message);
            case Abi.ERROR_NOT_INITIALIZED:
            case Abi.ERROR_ALREADY_INITIALIZED:
            case Abi.ERROR_INVALID_STATE:
                return new InvalidStateException(code, message);
            case Abi.ERROR_UNSUPPORTED:
                return new UnsupportedException(code, message);
            case Abi.ERROR_PLATFORM:
                return new PlatformException(code, message);
            default:
                return new NativeUIException(code, message);
        }
    }
}
