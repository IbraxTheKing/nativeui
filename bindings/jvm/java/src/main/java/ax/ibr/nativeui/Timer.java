package ax.ibr.nativeui;

/** Minuteur. En marche, il bat jusqu'à {@link #stop}, même si Java l'oublie. */
public final class Timer extends NativeObject implements AutoCloseable {
    public Timer(int intervalMs) {
        super(Abi.timerCreate(intervalMs));
    }

    public Timer(int intervalMs, Runnable function) {
        super(Abi.timerCreate(intervalMs));
        onTimeout(function);
    }

    /** Délai entre deux battements. */
    public void setInterval(int ms) {
        Abi.timerSetInterval(handle, ms);
    }

    public void start() {
        Abi.timerStart(handle);
    }

    public void stop() {
        Abi.timerStop(handle);
    }

    /** L'arrête, s'il existe encore. */
    @Override
    public void close() {
        if (isAlive()) stop();
    }

    public Connection onTimeout(Runnable function) {
        return connect(Abi.EVENT_TIMEOUT, e -> function.run());
    }
}
