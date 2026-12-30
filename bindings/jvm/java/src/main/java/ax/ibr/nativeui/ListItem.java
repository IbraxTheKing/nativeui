package ax.ibr.nativeui;

import org.jspecify.annotations.Nullable;

/** Ligne de liste. `icon` : nom commun, comme « folder ». */
public final class ListItem {
    public final String title;
    public final @Nullable String subtitle;
    public final @Nullable String icon;

    public ListItem(String title) {
        this(title, null, null);
    }

    public ListItem(String title, @Nullable String subtitle, @Nullable String icon) {
        this.title = title;
        this.subtitle = subtitle;
        this.icon = icon;
    }
}
