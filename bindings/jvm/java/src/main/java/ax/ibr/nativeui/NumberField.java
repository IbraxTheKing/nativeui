package ax.ibr.nativeui;

import java.util.function.DoubleConsumer;

/** Champ numérique. */
public final class NumberField extends Widget {
    public NumberField(double minimum, double maximum, double step) {
        super(Abi.numberFieldCreate(minimum, maximum, step));
    }

    public void setRange(double minimum, double maximum, double step) {
        Abi.numberFieldSetRange(handle, minimum, maximum, step);
    }

    public void setValue(double value) {
        Abi.numberFieldSetValue(handle, value);
    }

    public double getValue() {
        return Abi.numberFieldValue(handle);
    }

    /** Chiffres après la virgule. */
    public void setDigits(int digits) {
        Abi.numberFieldSetDigits(handle, digits);
    }

    public Connection onValueChanged(DoubleConsumer function) {
        return connect(Abi.EVENT_VALUE_CHANGED, e -> function.accept(e.value()));
    }
}
