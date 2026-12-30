package ax.ibr.nativeui;

/** Des widgets qui passent à la ligne quand la largeur manque. */
public final class Flow extends Layout {
    public Flow(int itemWidth, Widget... children) {
        super(Abi.layoutCreateFlow(itemWidth), children);
    }
}
