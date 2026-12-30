package ax.ibr.nativeui;

/** Des widgets côte à côte. */
public final class Row extends Layout {
    public Row(Widget... children) {
        super(Abi.layoutCreate(Orientation.HORIZONTAL.value), children);
    }
}
