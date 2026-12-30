package ax.ibr.nativeui;

import java.util.function.Consumer;

/** Section repliable. */
public final class Expander extends Widget {
    public Expander(String title, Widget child) {
        super(Abi.expanderCreate(Convert.text(title)));
        setChild(child);
    }

    /** Remplace le contenu. */
    public void setChild(Widget child) {
        Abi.expanderSetChild(handle, child.handle);
    }

    public void setExpanded(boolean expanded) {
        Abi.expanderSetExpanded(handle, expanded);
    }

    public boolean isExpanded() {
        return Abi.expanderIsExpanded(handle);
    }

    public Connection onToggled(Consumer<Boolean> function) {
        return connect(Abi.EVENT_TOGGLED, e -> function.accept(e.checked()));
    }
}
