package org.nativeui;

/** Dialogue dont le contenu est un widget. Pour un simple message, voir {@link Dialogs}. */
public final class Dialog extends Widget implements AutoCloseable {
    public Dialog(Widget owner, String title, Widget child) {
        super(Abi.dialogCreate(owner.handle, Convert.text(title)));
        setChild(child);
    }

    /** Remplace le contenu. */
    public void setChild(Widget child) {
        Abi.dialogSetChild(handle, child.handle);
    }

    /** Choisi, il arrive à {@link #onAction} ; le dialogue reste ouvert jusqu'à {@link #close}. */
    public void addButton(String id, String title, ButtonRole role) {
        Abi.dialogAddButton(handle, Convert.text(id), Convert.text(title), role.value);
    }

    public void setButtonEnabled(String id, boolean enabled) {
        Abi.dialogSetButtonEnabled(handle, Convert.text(id), enabled);
    }

    public void show() {
        Abi.dialogShow(handle);
    }

    /** Le referme ; {@link #show} le montre à nouveau. Sans effet s'il n'existe plus. */
    @Override
    public void close() {
        if (isAlive()) Abi.dialogClose(handle);
    }

    /** Refermé par l'utilisateur. */
    public Connection onClosed(Runnable function) {
        return connect(Abi.EVENT_CLOSED, e -> function.run());
    }
}
