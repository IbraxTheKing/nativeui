package ax.ibr.nativeui;

/** Des widgets les uns sous les autres. */
public final class Column extends Layout {
    public Column(Widget... children) {
        super(Abi.layoutCreate(Orientation.VERTICAL.value), children);
    }
}
