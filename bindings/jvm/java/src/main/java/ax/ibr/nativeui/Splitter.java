package ax.ibr.nativeui;

import java.util.function.IntConsumer;

/** Deux volets séparés par une poignée. */
public final class Splitter extends Widget {
    public Splitter(Orientation orientation, Widget start, Widget end) {
        super(Abi.splitterCreate(orientation.value, start.handle, end.handle));
    }

    public void setPosition(int pixels) {
        setPosition(pixels, false);
    }

    /** `keepEnd` : c'est le second volet qui garde sa taille. */
    public void setPosition(int pixels, boolean keepEnd) {
        Abi.splitterSetPosition(handle, pixels, keepEnd);
    }

    /** Taille du volet gardé, en pixels. */
    public int getPosition() {
        return Abi.splitterPosition(handle);
    }

    public Connection onSplitMoved(IntConsumer function) {
        return connect(Abi.EVENT_SPLIT_MOVED, e -> function.accept(e.index()));
    }
}
