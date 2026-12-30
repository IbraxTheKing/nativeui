package ax.ibr.nativeui;

import java.util.function.Consumer;

/** Interrupteur. */
public final class Switch extends Widget {
    public Switch() {
        this(false);
    }

    public Switch(boolean checked) {
        super(Abi.switchCreate(checked));
    }

    public void setChecked(boolean checked) {
        Abi.switchSetChecked(handle, checked);
    }

    public boolean isChecked() {
        return Abi.switchIsChecked(handle);
    }

    public Connection onToggled(Consumer<Boolean> function) {
        return connect(Abi.EVENT_TOGGLED, e -> function.accept(e.checked()));
    }
}
