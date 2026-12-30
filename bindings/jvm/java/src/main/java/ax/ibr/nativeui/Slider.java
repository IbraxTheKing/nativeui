package ax.ibr.nativeui;

import java.util.function.DoubleConsumer;

/** Curseur. */
public final class Slider extends Widget {
    public Slider(double minimum, double maximum, double step) {
        super(Abi.sliderCreate(minimum, maximum, step));
    }

    public void setRange(double minimum, double maximum, double step) {
        Abi.sliderSetRange(handle, minimum, maximum, step);
    }

    public void setValue(double value) {
        Abi.sliderSetValue(handle, value);
    }

    public double getValue() {
        return Abi.sliderValue(handle);
    }

    public Connection onValueChanged(DoubleConsumer function) {
        return connect(Abi.EVENT_VALUE_CHANGED, e -> function.accept(e.value()));
    }
}
