package ax.ibr.nativeui;

import java.util.function.Consumer;

/** Case à cocher. */
public final class CheckBox extends Widget {
    public CheckBox(String text) {
        this(text, false);
    }

    public CheckBox(String text, boolean checked) {
        super(Abi.checkBoxCreate(Convert.text(text), checked));
    }

    public void setText(String text) {
        Abi.checkBoxSetText(handle, Convert.text(text));
    }

    public void setChecked(boolean checked) {
        Abi.checkBoxSetChecked(handle, checked);
    }

    public boolean isChecked() {
        return Abi.checkBoxIsChecked(handle);
    }

    public Connection onToggled(Consumer<Boolean> function) {
        return connect(Abi.EVENT_TOGGLED, e -> function.accept(e.checked()));
    }
}
