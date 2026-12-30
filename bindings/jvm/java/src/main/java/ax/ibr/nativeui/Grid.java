package ax.ibr.nativeui;

/** Grille. */
public final class Grid extends Widget {
    public Grid() {
        super(Abi.gridCreate());
    }

    /** Entre les lignes et entre les colonnes. */
    public void setSpacing(int rows, int columns) {
        Abi.gridSetSpacing(handle, rows, columns);
    }

    public void set(Widget child, int row, int column) {
        set(child, row, column, 1, 1);
    }

    public void set(Widget child, int row, int column, int rowSpan, int columnSpan) {
        Abi.gridSet(handle, child.handle, row, column, rowSpan, columnSpan);
    }

    /** Détruit tout son contenu, même ce que Java tient encore. */
    public void clear() {
        Abi.gridClear(handle);
    }

    public Connection onClicked(Runnable function) {
        return connect(Abi.EVENT_CLICKED, e -> function.run());
    }
}
