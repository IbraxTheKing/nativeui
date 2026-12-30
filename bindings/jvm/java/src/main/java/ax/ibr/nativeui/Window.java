package ax.ibr.nativeui;

import java.nio.file.Path;
import java.util.List;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;

/** Fenêtre. Affichée, elle vit jusqu'à sa fermeture, même si Java l'oublie. */
public class Window extends Widget implements AutoCloseable {
    public Window(String title) {
        super(Abi.windowCreate(Convert.text(title)));
    }

    public void setTitle(String title) {
        Abi.windowSetTitle(handle, Convert.text(title));
    }

    public void setSubtitle(String subtitle) {
        Abi.windowSetSubtitle(handle, Convert.text(subtitle));
    }

    public void resize(int width, int height) {
        Abi.windowResize(handle, width, height);
    }

    @Override
    public void setMinimumSize(int width, int height) {
        Abi.windowSetMinimumSize(handle, width, height);
    }

    /** Remplace le contenu. */
    public void setChild(Widget child) {
        Abi.windowSetChild(handle, child.handle);
    }

    public void addPage(String id, String title, Widget page) {
        addPage(id, title, page, null);
    }

    /** Une page de la barre latérale. Elle reste jusqu'à la fermeture. */
    public void addPage(String id, String title, Widget page, @Nullable String icon) {
        Abi.windowAddPage(handle, Convert.text(id), Convert.text(title), Convert.optional(icon), page.handle);
    }

    public void setCurrentPage(String id) {
        Abi.windowSetCurrentPage(handle, Convert.text(id));
    }

    /** Identifiant de la page affichée. */
    public String getCurrentPage() {
        return Abi.windowCurrentPage(handle);
    }

    /** null l'enlève. */
    public void setPageBadge(String id, @Nullable String badge) {
        Abi.windowSetPageBadge(handle, Convert.text(id), Convert.optional(badge));
    }

    public void setSidebarVisible(boolean sidebarVisible) {
        Abi.windowSetSidebarVisible(handle, sidebarVisible);
    }

    public void addAction(String id, String title, @Nullable String icon) {
        addAction(id, title, icon, false);
    }

    /** Un bouton de la barre de la fenêtre, qui arrive à {@link #onAction}. */
    public void addAction(String id, String title, @Nullable String icon, boolean secondary) {
        Abi.windowAddAction(handle, Convert.text(id), Convert.text(title), Convert.optional(icon), secondary);
    }

    public void setActionEnabled(String id, boolean enabled) {
        Abi.windowSetActionEnabled(handle, Convert.text(id), enabled);
    }

    public void setMenuBar(Menu... menus) {
        long[] handles = new long[menus.length];
        for (int i = 0; i < menus.length; i++) handles[i] = menus[i].handle;
        Abi.windowSetMenuBar(handle, handles);
    }

    /** Champ de recherche : son texte d'invite. */
    public void setSearch(String placeholder) {
        Abi.windowSetSearch(handle, Convert.text(placeholder));
    }

    /** Accepte les fichiers déposés. */
    public void setAcceptFiles(boolean accept) {
        Abi.windowSetAcceptFiles(handle, accept);
    }

    /** Fermer n'appelle alors que {@link #onCloseRequested} : au programme de fermer. */
    public void setConfirmClose(boolean confirm) {
        Abi.windowSetConfirmClose(handle, confirm);
    }

    /** Message bref en bas de la fenêtre. */
    public void toast(String message, Tone tone) {
        Abi.windowToast(handle, Convert.text(message), tone.value);
    }

    public void show() {
        Abi.windowShow(handle);
    }

    /** Ferme et détruit la fenêtre, avec son contenu. Sans effet si elle n'existe plus. */
    @Override
    public void close() {
        if (isAlive()) Abi.windowClose(handle);
    }

    public void savePng(Path file) {
        Abi.windowSavePng(handle, Convert.path(file));
    }

    public Connection onCloseRequested(Runnable function) {
        return connect(Abi.EVENT_CLOSE_REQUESTED, e -> function.run());
    }

    /** Reçoit la largeur et la hauteur. */
    public Connection onResized(BiConsumer<Integer, Integer> function) {
        return connect(Abi.EVENT_RESIZED, e -> function.accept(e.width, e.height));
    }

    public Connection onActiveChanged(Consumer<Boolean> function) {
        return connect(Abi.EVENT_ACTIVE_CHANGED, e -> function.accept(e.checked()));
    }

    /** Arrive aussi quand le programme change de page. */
    public Connection onPageChanged(Consumer<String> function) {
        return connect(Abi.EVENT_PAGE_CHANGED, e -> function.accept(e.text()));
    }

    public Connection onSearchChanged(Consumer<String> function) {
        return connect(Abi.EVENT_SEARCH_CHANGED, e -> function.accept(e.text()));
    }

    public Connection onFilesDropped(Consumer<List<Path>> function) {
        return connect(Abi.EVENT_FILES_DROPPED, e -> function.accept(e.paths()));
    }
}
