package ax.ibr.nativeui;

/** Des pages, une seule visible. */
public final class Stack extends Widget {
    public Stack(Widget... pages) {
        super(Abi.stackCreate());
        for (Widget page : pages) add(page);
    }

    public void add(Widget page) {
        Abi.stackAdd(handle, page.handle);
    }

    /** Page visible. */
    public void setCurrent(int position) {
        Abi.stackSetCurrent(handle, position);
    }

    /** Page visible, -1 s'il n'y en a pas. */
    public int getCurrent() {
        return (int) Abi.stackCurrent(handle);
    }
}
