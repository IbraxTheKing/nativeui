package ax.ibr.nativeui;

import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;

/** Ce que tous les widgets savent faire. */
public abstract class Widget extends NativeObject {
    Widget(long handle) {
        super(handle);
    }

    public void setVisible(boolean visible) {
        Abi.widgetSetVisible(handle, visible);
    }

    /** Utilisable. */
    public void setEnabled(boolean enabled) {
        Abi.widgetSetEnabled(handle, enabled);
    }

    /** Bulle d'aide. */
    public void setTooltip(String tooltip) {
        Abi.widgetSetTooltip(handle, Convert.text(tooltip));
    }

    /** La même marge des quatre côtés. */
    public void setMargins(int pixels) {
        setMargins(pixels, pixels, pixels, pixels);
    }

    public void setMargins(int top, int right, int bottom, int left) {
        Abi.widgetSetMargins(handle, top, right, bottom, left);
    }

    /** Prend la place disponible, en largeur et en hauteur. */
    public void setExpand(boolean horizontal, boolean vertical) {
        Abi.widgetSetExpand(handle, horizontal, vertical);
    }

    /** Placement dans la place donnée, en largeur et en hauteur. */
    public void setAlign(Align horizontal, Align vertical) {
        Abi.widgetSetAlign(handle, horizontal.value, vertical.value);
    }

    public void setMinimumSize(int width, int height) {
        Abi.widgetSetMinimumSize(handle, width, height);
    }

    public void setMaximumWidth(int width) {
        Abi.widgetSetMaximumWidth(handle, width);
    }

    /** De 0 à 1. */
    public void setOpacity(double opacity) {
        Abi.widgetSetOpacity(handle, opacity);
    }

    /** Couleur du texte ; null : celle du système. */
    public void setForeground(@Nullable Color color) {
        Abi.widgetSetForeground(handle, Convert.color(color));
    }

    /** Couleur du fond ; null : celle du système. */
    public void setBackground(@Nullable Color color) {
        Abi.widgetSetBackground(handle, Convert.color(color));
    }

    public void setCornerRadius(int pixels) {
        Abi.widgetSetCornerRadius(handle, pixels);
    }

    /** Matériau voulu ; le système donne celui qu'il a. */
    public void setMaterial(Material material) {
        Abi.widgetSetMaterial(handle, material.value);
    }

    /** Nom pour les feuilles de style (`#nom`). */
    public void setName(String name) {
        Abi.widgetSetName(handle, Convert.text(name));
    }

    /** Ajoute ou retire une classe de style (`.classe`). */
    public void setStyleClass(String name, boolean on) {
        Abi.widgetSetClass(handle, Convert.text(name), on);
    }

    /** Style propre à ce widget : « margin: 4; tone: dim ». */
    public void setInlineStyle(String style) {
        Abi.widgetSetStyle(handle, Convert.text(style));
    }

    /** Nom lu par les lecteurs d'écran. */
    public void setAccessibleName(String name) {
        Abi.widgetSetAccessibleName(handle, Convert.text(name));
    }

    /** Description lue après le nom. */
    public void setAccessibleDescription(String description) {
        Abi.widgetSetAccessibleDescription(handle, Convert.text(description));
    }

    public void setAccessibleRole(AccessibleRole role) {
        Abi.widgetSetAccessibleRole(handle, role.value);
    }

    /** Widget qui nomme celui-ci. */
    public void setAccessibleLabel(Widget label) {
        Abi.widgetSetAccessibleLabel(handle, label.handle);
    }

    /** Menu du clic droit ; null l'enlève. Le choix arrive à {@link #onAction}. */
    public void setContextMenu(@Nullable Menu menu) {
        Abi.widgetSetContextMenu(handle, menu == null ? 0 : menu.handle);
    }

    /** Retire le widget de son parent. */
    public void removeFromParent() {
        Abi.widgetRemoveFromParent(handle);
    }

    public void focus() {
        Abi.widgetFocus(handle);
    }

    public boolean hasFocus() {
        return Abi.widgetHasFocus(handle);
    }

    /** Place dans la fenêtre ; une erreur si le widget n'est pas affiché. */
    public Rect getBounds() {
        return new Rect(Abi.widgetBounds(handle));
    }

    /** Le focus clavier entre dans le widget (true) ou en sort. */
    public Connection onFocusChanged(Consumer<Boolean> function) {
        return connect(Abi.EVENT_FOCUS_CHANGED, e -> function.accept(e.checked()));
    }

    /** Commande choisie dans son menu, par son identifiant. */
    public Connection onAction(Consumer<String> function) {
        return connect(Abi.EVENT_ACTION, e -> function.accept(e.text()));
    }
}
