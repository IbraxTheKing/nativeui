internal import CNativeUI

/// Fenêtre. Affichée, elle vit jusqu'à sa fermeture, même si le programme l'oublie.
public final class Window: Widget {
    /// Crée une fenêtre cachée.
    public init(_ title: String) {
        super.init(create { try nui_window_create(c(title)) })
    }

    /// Titre.
    @discardableResult
    public func title(_ title: String) -> Self {
        call { try nui_window_set_title(handle, c(title)) }
        return self
    }

    /// Sous-titre.
    @discardableResult
    public func subtitle(_ subtitle: String) -> Self {
        call { try nui_window_set_subtitle(handle, c(subtitle)) }
        return self
    }

    /// Taille du contenu, en pixels logiques.
    @discardableResult
    public func size(_ width: Int, _ height: Int) -> Self {
        call { try nui_window_resize(handle, c(width), c(height)) }
        return self
    }

    /// Taille en dessous de laquelle la fenêtre ne se réduit pas.
    @discardableResult
    public override func minimumSize(_ width: Int, _ height: Int) -> Self {
        call { try nui_window_set_minimum_size(handle, c(width), c(height)) }
        return self
    }

    /// Contenu ; remplace le précédent. Une fenêtre a soit un contenu, soit des pages.
    @discardableResult
    public func child(_ child: Widget) -> Self {
        call { nui_window_set_child(handle, child.handle) }
        return self
    }

    /// Ajoute une page à la barre latérale. Elle reste jusqu'à la fermeture.
    @discardableResult
    public func addPage(_ id: String, _ title: String, icon: String? = nil, _ page: Widget) -> Self {
        call { try nui_window_add_page(handle, c(id), c(title), c(icon), page.handle) }
        return self
    }

    /// Identifiant de la page affichée.
    public var currentPage: String {
        get { readText { nui_window_current_page(handle) } }
        set { call { try nui_window_set_current_page(handle, c(newValue)) } }
    }

    /// Pastille d'une page ; nil l'enlève.
    @discardableResult
    public func pageBadge(_ id: String, _ badge: String?) -> Self {
        call { try nui_window_set_page_badge(handle, c(id), c(badge)) }
        return self
    }

    /// Montre ou replie la barre latérale.
    @discardableResult
    public func sidebarVisible(_ visible: Bool) -> Self {
        call { nui_window_set_sidebar_visible(handle, c(visible)) }
        return self
    }

    /// Ajoute un bouton à la barre de la fenêtre, qui arrive à ``Widget/onAction(_:)``.
    @discardableResult
    public func addAction(_ id: String, _ title: String, icon: String? = nil, secondary: Bool = false) -> Self {
        call { try nui_window_add_action(handle, c(id), c(title), c(icon), c(secondary)) }
        return self
    }

    /// Active ou grise une commande de la barre et des menus.
    @discardableResult
    public func actionEnabled(_ id: String, _ enabled: Bool) -> Self {
        call { try nui_window_set_action_enabled(handle, c(id), c(enabled)) }
        return self
    }

    /// Menus de l'application ; leurs raccourcis sont actifs dans toute la fenêtre. Copiés.
    @discardableResult
    public func menuBar(_ menus: Menu...) -> Self {
        call { nui_window_set_menu_bar(handle, menus.map(\.handle), menus.count) }
        return self
    }

    /// Montre le champ de recherche, avec ce texte d'invite ; nil l'enlève.
    @discardableResult
    public func search(_ placeholder: String?) -> Self {
        call { try nui_window_set_search(handle, c(placeholder)) }
        return self
    }

    /// Accepte les fichiers déposés.
    @discardableResult
    public func acceptFiles(_ accept: Bool = true) -> Self {
        call { nui_window_set_accept_files(handle, c(accept)) }
        return self
    }

    /// Fermer ne fait alors que signaler ``onCloseRequested(_:)`` : au programme de fermer.
    @discardableResult
    public func confirmClose(_ confirm: Bool = true) -> Self {
        call { nui_window_set_confirm_close(handle, c(confirm)) }
        return self
    }

    /// Message bref en bas de la fenêtre.
    public func toast(_ message: String, _ tone: Tone = .neutral) { call { try nui_window_toast(handle, c(message), tone.rawValue) } }

    /// Affiche la fenêtre.
    public func show() { call { nui_window_show(handle) } }

    /// Ferme et détruit la fenêtre, avec son contenu. Sans effet si elle n'existe plus.
    public func close() {
        if isAlive { call { nui_window_close(handle) } }
    }

    /// Enregistre l'image de la fenêtre affichée.
    public func savePNG(_ path: String) throws { try check(nui_window_save_png(handle, c(path))) }

    /// L'utilisateur veut fermer la fenêtre.
    @discardableResult
    public func onCloseRequested(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLOSE_REQUESTED) { _ in try function() }
    }

    /// Nouvelle taille.
    @discardableResult
    public func onResized(_ function: @escaping @MainActor (_ width: Int, _ height: Int) throws -> Void) -> Connection {
        connect(NUI_EVENT_RESIZED) { try function($0.size.width, $0.size.height) }
    }

    /// La fenêtre devient ou cesse d'être active.
    @discardableResult
    public func onActiveChanged(_ function: @escaping @MainActor (Bool) throws -> Void) -> Connection {
        connect(NUI_EVENT_ACTIVE_CHANGED) { try function($0.isChecked) }
    }

    /// Autre page affichée. Arrive aussi quand le programme en change.
    @discardableResult
    public func onPageChanged(_ function: @escaping @MainActor (String) throws -> Void) -> Connection {
        connect(NUI_EVENT_PAGE_CHANGED) { try function($0.text) }
    }

    /// Texte du champ de recherche.
    @discardableResult
    public func onSearchChanged(_ function: @escaping @MainActor (String) throws -> Void) -> Connection {
        connect(NUI_EVENT_SEARCH_CHANGED) { try function($0.text) }
    }

    /// Fichiers déposés.
    @discardableResult
    public func onFilesDropped(_ function: @escaping @MainActor ([String]) throws -> Void) -> Connection {
        connect(NUI_EVENT_FILES_DROPPED) { try function($0.paths) }
    }
}

/// Dialogue dont le contenu est un widget. Pour un simple message, voir ``Dialogs``.
public final class Dialog: Widget {
    /// Crée un dialogue caché, attaché à la fenêtre de `owner`.
    public init(_ owner: Widget, _ title: String, _ child: Widget) {
        super.init(create { try nui_dialog_create(owner.handle, c(title)) })
        self.child(child)
    }

    /// Contenu ; remplace le précédent.
    @discardableResult
    public func child(_ child: Widget) -> Self {
        call { nui_dialog_set_child(handle, child.handle) }
        return self
    }

    /// Ajoute un bouton. Choisi, il arrive à ``Widget/onAction(_:)`` ; le dialogue reste ouvert.
    @discardableResult
    public func addButton(_ id: String, _ title: String, _ role: ButtonRole = .normal) -> Self {
        call { try nui_dialog_add_button(handle, c(id), c(title), role.rawValue) }
        return self
    }

    /// Active ou grise un bouton.
    @discardableResult
    public func buttonEnabled(_ id: String, _ enabled: Bool) -> Self {
        call { try nui_dialog_set_button_enabled(handle, c(id), c(enabled)) }
        return self
    }

    /// Affiche le dialogue. Refermé par l'utilisateur, il est masqué et peut resservir.
    public func show() { call { nui_dialog_show(handle) } }

    /// Ferme et détruit le dialogue. Sans effet s'il n'existe plus.
    public func close() {
        if isAlive { call { nui_dialog_close(handle) } }
    }

    /// Refermé par l'utilisateur.
    @discardableResult
    public func onClosed(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLOSED) { _ in try function() }
    }
}

/// Bulle attachée à un widget.
public final class Popover: Widget {
    /// Crée une bulle cachée.
    public init(_ anchor: Widget, _ child: Widget) {
        super.init(create { nui_popover_create(anchor.handle) })
        self.child(child)
    }

    /// Contenu ; remplace le précédent.
    @discardableResult
    public func child(_ child: Widget) -> Self {
        call { nui_popover_set_child(handle, child.handle) }
        return self
    }

    /// Affiche la bulle.
    public func show() { call { nui_popover_show(handle) } }

    /// Masque la bulle, qui peut resservir.
    public func hide() { call { nui_popover_hide(handle) } }

    /// Refermé par l'utilisateur.
    @discardableResult
    public func onClosed(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLOSED) { _ in try function() }
    }
}

/// Bouton d'un message.
public struct DialogButton: Equatable, Sendable {
    /// Texte.
    public var title: String
    /// Place, touche et couleur.
    public var role: ButtonRole

    /// Crée un bouton.
    public init(_ title: String, _ role: ButtonRole = .normal) {
        (self.title, self.role) = (title, role)
    }
}

/// Types de fichiers proposés par un sélecteur : « Images », `["png", "jpg"]`.
public struct FileFilter: Equatable, Sendable {
    /// Nom affiché.
    public var name: String
    /// Extensions, sans point.
    public var extensions: [String]

    /// Crée un filtre.
    public init(_ name: String, _ extensions: [String]) {
        (self.name, self.extensions) = (name, extensions)
    }
}

/// Questions posées par le système, à attendre par `await`. Celles qui attendent encore à la fermeture
/// lèvent `CancellationError`.
@MainActor
public enum Dialogs {
    /// Affiche un message ; sans bouton donné, « OK ». Rend la position du bouton choisi, nil si le
    /// message est refermé.
    public static func showMessage(
        _ owner: Widget?, _ kind: DialogKind, _ title: String, _ message: String? = nil, buttons: [DialogButton] = [DialogButton("OK", .default)]
    ) async throws -> Int? {
        try await answer({ $0.index }) { callback in
            let (title, message) = try (c(title), c(message))
            return try withTexts(buttons.map(\.title)) { labels in
                nui_show_message(
                    owner?.handle, kind.rawValue, title, message, labels, buttons.map(\.role.rawValue), labels.count,
                    Callback.run, callback.retained(), Callback.destroy)
            }
        }
    }

    /// Demande un texte. Rend nil si l'utilisateur renonce.
    public static func promptText(
        _ owner: Widget?, _ title: String, _ message: String? = nil, initialText: String? = nil, accept: String, cancel: String
    ) async throws -> String? {
        try await answer({ $0.index == 0 ? $0.text : nil }) { callback in
            let texts = try (c(title), c(message), c(initialText), c(accept), c(cancel))
            return nui_show_text_prompt(
                owner?.handle, texts.0, texts.1, texts.2, texts.3, texts.4, Callback.run, callback.retained(), Callback.destroy)
        }
    }

    /// Sélecteur de fichiers. Rend les chemins, aucun si l'utilisateur renonce.
    public static func chooseFiles(
        _ owner: Widget?, _ mode: FileDialogMode, _ title: String, directory: String? = nil, fileName: String? = nil, filters: [FileFilter] = []
    ) async throws -> [String] {
        try await answer({ $0.paths }) { callback in
            let texts = try (c(title), c(directory), c(fileName))
            return try withTexts(filters.flatMap { [$0.name, $0.extensions.joined(separator: ";")] }) { all in
                let list = filters.indices.map { NuiFileFilter(name: all[2 * $0], extensions: all[2 * $0 + 1]) }
                return nui_show_file_dialog(
                    owner?.handle, mode.rawValue, texts.0, texts.1, texts.2, list, list.count, Callback.run, callback.retained(), Callback.destroy)
            }
        }
    }
}
