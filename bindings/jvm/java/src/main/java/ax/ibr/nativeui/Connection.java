package ax.ibr.nativeui;

/** Abonnement à un événement. Peut être ignoré : il dure autant que l'objet écouté. */
public final class Connection implements AutoCloseable {
    private long handle;

    Connection(long handle) {
        this.handle = handle;
    }

    /** Se désabonne. Sans effet s'il est déjà terminé. */
    public void disconnect() {
        long h = handle;
        handle = 0;
        if (h == 0) return;
        try {
            Abi.connectionDisconnect(h);
        } catch (DestroyedException e) {
            // Terminé avec l'objet.
        }
    }

    /** Comme {@link #disconnect}, pour `try (…)`. */
    @Override
    public void close() {
        disconnect();
    }
}
