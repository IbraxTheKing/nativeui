package ax.ibr.nativeui;

import java.util.Objects;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;

/** Fonction confiée à la bibliothèque, qui la tient jusqu'à ne plus en avoir besoin. */
final class Callback {
    private final Consumer<Event> function;

    Callback(Consumer<Event> function) {
        this.function = Objects.requireNonNull(function);
    }

    /** Appelée par la bibliothèque. Une exception ne traverse pas le C. */
    void call(@Nullable String text, long index, double value, boolean checked, int width, int height, int date, String[] paths, double x, double y, int button, int clicks) {
        try {
            function.accept(new Event(text, index, value, checked, width, height, date, paths, x, y, button, clicks));
        } catch (Throwable t) {
            Application.fail(t);
        }
    }
}
