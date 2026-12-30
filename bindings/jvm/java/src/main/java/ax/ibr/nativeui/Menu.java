package ax.ibr.nativeui;

import org.jspecify.annotations.Nullable;

/**
 * Menu, à donner à une fenêtre, à un bouton ou à un widget, qui en prennent une copie. Le choix
 * d'une commande arrive à leur `onAction`.
 */
public final class Menu extends NativeObject {
    public Menu(String title) {
        super(Abi.menuCreate(Convert.text(title)));
    }

    public Menu addItem(String id, String title) {
        return addItem(id, title, null, null);
    }

    /** `shortcut` : « Primary+S ». */
    public Menu addItem(String id, String title, @Nullable String icon, @Nullable String shortcut) {
        Abi.menuAddItem(handle, Convert.text(id), Convert.text(title), Convert.optional(icon), Convert.optional(shortcut));
        return this;
    }

    public Menu addSeparator() {
        Abi.menuAddSeparator(handle);
        return this;
    }

    public Menu addSubmenu(Menu submenu) {
        Abi.menuAddSubmenu(handle, submenu.handle);
        return this;
    }

    public void setEnabled(String id, boolean enabled) {
        Abi.menuSetEnabled(handle, Convert.text(id), enabled);
    }

    public void setChecked(String id, boolean checked) {
        Abi.menuSetChecked(handle, Convert.text(id), checked);
    }

    public void setDestructive(String id, boolean destructive) {
        Abi.menuSetDestructive(handle, Convert.text(id), destructive);
    }
}
