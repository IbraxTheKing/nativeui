package ax.ibr.nativeui;

import java.util.function.IntConsumer;
import org.jspecify.annotations.Nullable;

/** Onglets. */
public final class Tabs extends Widget {
    public Tabs() {
        super(Abi.tabsCreate());
    }

    public void add(Widget page, String title) {
        add(page, title, null, false);
    }

    public void add(Widget page, String title, @Nullable String icon, boolean closable) {
        Abi.tabsAdd(handle, page.handle, Convert.text(title), Convert.optional(icon), closable);
    }

    public void remove(int position) {
        Abi.tabsRemove(handle, position);
    }

    public void setTitle(int position, String title) {
        Abi.tabsSetTitle(handle, position, Convert.text(title));
    }

    public void setModified(int position, boolean modified) {
        Abi.tabsSetModified(handle, position, modified);
    }

    /** Onglet visible. */
    public void setCurrent(int position) {
        Abi.tabsSetCurrent(handle, position);
    }

    /** Onglet visible, -1 s'il n'y en a pas. */
    public int getCurrent() {
        return (int) Abi.tabsCurrent(handle);
    }

    /** Nombre d'onglets. */
    public int size() {
        return (int) Abi.tabsCount(handle);
    }

    /** Reçoit la position, -1 s'il n'y a plus d'onglet. Arrive aussi quand le programme en change. */
    public Connection onSelectionChanged(IntConsumer function) {
        return connect(Abi.EVENT_SELECTION_CHANGED, e -> function.accept(e.index()));
    }

    /** L'utilisateur veut fermer cet onglet : au programme de le retirer. */
    public Connection onTabCloseRequested(IntConsumer function) {
        return connect(Abi.EVENT_TAB_CLOSE_REQUESTED, e -> function.accept(e.index()));
    }
}
