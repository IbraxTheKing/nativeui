package ax.ibr.nativeui;

import java.lang.ref.Cleaner;
import java.util.function.Consumer;

/**
 * Tout objet de NativeUI, sauf l'application.
 *
 * <p>Quand Java n'en a plus besoin, l'objet vit tant qu'un parent ou l'écran le tient : un widget
 * placé n'a pas à être gardé, et rien n'est à fermer. {@link #destroy} sert à le détruire avant.
 */
public abstract class NativeObject {
    private static final Cleaner CLEANER = Cleaner.create();

    final long handle;

    NativeObject(long handle) {
        this.handle = handle;
        // Depuis le thread du ramasse-miettes : c'est permis.
        CLEANER.register(this, () -> Abi.objectRelease(handle));
    }

    /** Vrai tant que l'objet existe. */
    public final boolean isAlive() {
        return Abi.objectIsAlive(handle);
    }

    /** Détruit l'objet et son contenu maintenant. */
    public final void destroy() {
        Abi.objectDestroy(handle);
    }

    /** Handle C, pour ce que cette interface ne couvre pas. */
    public final long getHandle() {
        return handle;
    }

    /** L'objet n'existe plus. */
    public final Connection onDestroyed(Runnable function) {
        return connect(Abi.EVENT_DESTROYED, e -> function.run());
    }

    final Connection connect(int kind, Consumer<Event> function) {
        return new Connection(Abi.objectConnect(handle, kind, new Callback(function)));
    }

    @Override
    public String toString() {
        return getClass().getSimpleName() + " " + handle + (isAlive() ? "" : " (détruit)");
    }
}
