package ax.ibr.nativeui;

import java.nio.file.Path;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** Données d'un événement ; chaque sorte en remplit une partie. */
final class Event {
    final @Nullable String text;
    final long index;
    final double value;
    final boolean checked;
    final int width;
    final int height;
    private final int date;
    private final String[] paths;

    Event(@Nullable String text, long index, double value, boolean checked, int width, int height, int date, String[] paths) {
        this.text = text;
        this.index = index;
        this.value = value;
        this.checked = checked;
        this.width = width;
        this.height = height;
        this.date = date;
        this.paths = paths;
    }

    String text() {
        return text == null ? "" : text;
    }

    int index() {
        return (int) index;
    }

    double value() {
        return value;
    }

    boolean checked() {
        return checked;
    }

    @Nullable LocalDate date() {
        return date == 0 ? null : LocalDate.of(date / 10_000, date / 100 % 100, date % 100);
    }

    List<Path> paths() {
        List<Path> r = new ArrayList<>(paths.length);
        for (String p : paths) r.add(Path.of(p));
        return Collections.unmodifiableList(r);
    }
}
