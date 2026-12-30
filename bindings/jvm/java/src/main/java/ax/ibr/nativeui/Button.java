package ax.ibr.nativeui;

import org.jspecify.annotations.Nullable;

/** Bouton. Sans texte, l'icône seule ; donner alors un nom accessible. */
public final class Button extends Widget {
    public Button(String text) {
        super(Abi.buttonCreate(Convert.text(text)));
    }

    public void setText(String text) {
        Abi.buttonSetText(handle, Convert.text(text));
    }

    /** Nom commun : « save », « folder-open »… */
    public void setIcon(String icon) {
        Abi.buttonSetIcon(handle, Convert.text(icon));
    }

    public void setStyle(ButtonStyle style) {
        Abi.buttonSetStyle(handle, style.value);
    }

    /** Enfoncé. */
    public void setChecked(boolean checked) {
        Abi.buttonSetChecked(handle, checked);
    }

    /** Menu ouvert par le bouton ; null l'enlève. */
    public void setMenu(@Nullable Menu menu) {
        Abi.buttonSetMenu(handle, menu == null ? 0 : menu.handle);
    }

    public Connection onClicked(Runnable function) {
        return connect(Abi.EVENT_CLICKED, e -> function.run());
    }
}
