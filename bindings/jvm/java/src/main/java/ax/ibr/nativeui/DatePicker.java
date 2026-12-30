package ax.ibr.nativeui;

import java.time.LocalDate;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;

/** Date. */
public final class DatePicker extends Widget {
    public DatePicker() {
        super(Abi.datePickerCreate());
    }

    /** null : aucune date. */
    public void setDate(@Nullable LocalDate date) {
        if (date == null) Abi.datePickerSetDate(handle, 0, 0, 0);
        else Abi.datePickerSetDate(handle, date.getYear(), date.getMonthValue(), date.getDayOfMonth());
    }

    /** La date, ou null. */
    public @Nullable LocalDate getDate() {
        int[] d = Abi.datePickerDate(handle);
        return d[0] == 0 ? null : LocalDate.of(d[0], d[1], d[2]);
    }

    /** Reçoit la date, ou null. */
    public Connection onDateChanged(Consumer<@Nullable LocalDate> function) {
        return connect(Abi.EVENT_DATE_CHANGED, e -> function.accept(e.date()));
    }
}
