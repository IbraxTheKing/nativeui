package ax.ibr.nativeui;

import java.util.function.IntConsumer;

/** Liste de lignes. (`List` est déjà pris en Java.) */
public final class ListView extends Widget {
    public ListView(String... titles) {
        super(Abi.listCreate());
        if (titles.length > 0) setTitles(titles);
    }

    /** Ajoute une ligne à la fin. */
    public void add(String title) {
        add(new ListItem(title));
    }

    /** Ajoute une ligne à la fin. */
    public void add(ListItem item) {
        insert(size(), item);
    }

    public void insert(int position, ListItem item) {
        Abi.listInsert(handle, position, Convert.text(item.title), Convert.optional(item.subtitle), Convert.optional(item.icon));
    }

    /** Remplace une ligne. */
    public void set(int position, ListItem item) {
        Abi.listSet(handle, position, Convert.text(item.title), Convert.optional(item.subtitle), Convert.optional(item.icon));
    }

    /** Remplace toutes les lignes ; celles qui ne changent pas gardent leur affichage. */
    public void setTitles(String... titles) {
        Abi.listSetTitles(handle, Convert.texts(titles));
    }

    public void remove(int position) {
        remove(position, 1);
    }

    public void remove(int position, int count) {
        Abi.listRemove(handle, position, count);
    }

    /** Retire toutes les lignes. */
    public void clear() {
        setTitles();
    }

    /** Nombre de lignes. */
    public int size() {
        return (int) Abi.listCount(handle);
    }

    /** -1 : aucune. */
    public void setCurrent(int position) {
        Abi.listSetCurrent(handle, position);
    }

    /** Ligne choisie, -1 s'il n'y en a pas. */
    public int getCurrent() {
        return (int) Abi.listCurrent(handle);
    }

    /** Reçoit la position choisie, -1 s'il n'y en a pas. */
    public Connection onSelectionChanged(IntConsumer function) {
        return connect(Abi.EVENT_SELECTION_CHANGED, e -> function.accept(e.index()));
    }
}
