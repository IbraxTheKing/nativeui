internal import CNativeUI

/// Ce que tous les widgets savent faire. Les réglages rendent le widget, pour s'enchaîner :
/// `Label("Bonjour").style(.title).margins(24)`.
open class Widget: NativeObject {
    /// Visible ou caché.
    @discardableResult
    public func visible(_ visible: Bool) -> Self {
        call { nui_widget_set_visible(handle, c(visible)) }
        return self
    }

    /// Utilisable, ou grisé.
    @discardableResult
    public func enabled(_ enabled: Bool) -> Self {
        call { nui_widget_set_enabled(handle, c(enabled)) }
        return self
    }

    /// Bulle d'aide.
    @discardableResult
    public func tooltip(_ text: String) -> Self {
        call { try nui_widget_set_tooltip(handle, c(text)) }
        return self
    }

    /// La même marge extérieure des quatre côtés.
    @discardableResult
    public func margins(_ pixels: Int) -> Self { margins(top: pixels, right: pixels, bottom: pixels, left: pixels) }

    /// Marges extérieures.
    @discardableResult
    public func margins(top: Int = 0, right: Int = 0, bottom: Int = 0, left: Int = 0) -> Self {
        call { try nui_widget_set_margins(handle, c(top), c(right), c(bottom), c(left)) }
        return self
    }

    /// Prend la place disponible, en largeur et en hauteur.
    @discardableResult
    public func expand(horizontal: Bool = false, vertical: Bool = false) -> Self {
        call { nui_widget_set_expand(handle, c(horizontal), c(vertical)) }
        return self
    }

    /// Placement dans la place donnée, en largeur et en hauteur.
    @discardableResult
    public func align(_ horizontal: Align, _ vertical: Align) -> Self {
        call { nui_widget_set_align(handle, horizontal.rawValue, vertical.rawValue) }
        return self
    }

    /// Taille minimale, en pixels ; -1 : celle du système.
    @discardableResult
    public func minimumSize(_ width: Int, _ height: Int) -> Self {
        call { try nui_widget_set_minimum_size(handle, c(width), c(height)) }
        return self
    }

    /// Largeur maximale, en pixels ; -1 : aucune.
    @discardableResult
    public func maximumWidth(_ width: Int) -> Self {
        call { try nui_widget_set_maximum_width(handle, c(width)) }
        return self
    }

    /// Opacité, de 0 à 1.
    @discardableResult
    public func opacity(_ opacity: Double) -> Self {
        call { nui_widget_set_opacity(handle, opacity) }
        return self
    }

    /// Couleur du texte ; nil : celle du système.
    @discardableResult
    public func foreground(_ color: Color?) -> Self {
        call { withColor(color) { nui_widget_set_foreground(handle, $0) } }
        return self
    }

    /// Couleur du fond ; nil : celle du système.
    @discardableResult
    public func background(_ color: Color?) -> Self {
        call { withColor(color) { nui_widget_set_background(handle, $0) } }
        return self
    }

    /// Rayon des coins, en pixels.
    @discardableResult
    public func cornerRadius(_ pixels: Int) -> Self {
        call { try nui_widget_set_corner_radius(handle, c(pixels)) }
        return self
    }

    /// Matériau voulu ; le système donne celui qu'il a.
    @discardableResult
    public func material(_ material: Material) -> Self {
        call { nui_widget_set_material(handle, material.rawValue) }
        return self
    }

    /// Nom pour les feuilles de style (`#nom`).
    @discardableResult
    public func name(_ name: String) -> Self {
        call { try nui_widget_set_name(handle, c(name)) }
        return self
    }

    /// Ajoute ou retire une classe de style (`.classe`).
    @discardableResult
    public func styleClass(_ name: String, _ on: Bool = true) -> Self {
        call { try nui_widget_set_class(handle, c(name), c(on)) }
        return self
    }

    /// Style propre à ce widget : « margin: 4; tone: dim ».
    @discardableResult
    public func inlineStyle(_ style: String) -> Self {
        call { try nui_widget_set_style(handle, c(style)) }
        return self
    }

    /// Nom lu par les lecteurs d'écran.
    @discardableResult
    public func accessibleName(_ name: String) -> Self {
        call { try nui_widget_set_accessible_name(handle, c(name)) }
        return self
    }

    /// Description lue après le nom.
    @discardableResult
    public func accessibleDescription(_ description: String) -> Self {
        call { try nui_widget_set_accessible_description(handle, c(description)) }
        return self
    }

    /// Rôle pour les lecteurs d'écran. À donner avant l'affichage.
    @discardableResult
    public func accessibleRole(_ role: AccessibleRole) -> Self {
        call { nui_widget_set_accessible_role(handle, role.rawValue) }
        return self
    }

    /// Widget qui nomme celui-ci.
    @discardableResult
    public func accessibleLabel(_ label: Widget) -> Self {
        call { nui_widget_set_accessible_label(handle, label.handle) }
        return self
    }

    /// Menu du clic droit ; nil l'enlève. Le choix arrive à ``onAction(_:)``.
    @discardableResult
    public func contextMenu(_ menu: Menu?) -> Self {
        call { nui_widget_set_context_menu(handle, menu?.handle) }
        return self
    }

    /// Retire le widget de son parent.
    public func removeFromParent() { call { nui_widget_remove_from_parent(handle) } }

    /// Donne le focus clavier au widget.
    public func focus() { call { nui_widget_focus(handle) } }

    /// Le focus clavier est-il dans le widget ou son contenu ?
    public var hasFocus: Bool { read(0) { nui_widget_has_focus(handle, &$0) } != 0 }

    /// Place dans la fenêtre ; une erreur si le widget n'est pas affiché.
    public var bounds: Rect {
        get throws {
            var r = NuiRect()
            try check(nui_widget_bounds(handle, &r))
            return Rect(x: r.x, y: r.y, width: r.width, height: r.height)
        }
    }

    /// Le focus clavier entre dans le widget (vrai) ou en sort.
    @discardableResult
    public func onFocusChanged(_ function: @escaping @MainActor (Bool) throws -> Void) -> Connection {
        connect(NUI_EVENT_FOCUS_CHANGED) { try function($0.isChecked) }
    }

    /// Commande choisie dans son menu ou sa barre, par son identifiant.
    @discardableResult
    public func onAction(_ function: @escaping @MainActor (String) throws -> Void) -> Connection {
        connect(NUI_EVENT_ACTION) { try function($0.text) }
    }
}

/// Pour écrire un composant fait d'autres widgets. Il se place et se règle comme tout widget.
///
/// ```swift
/// final class Setting: Component {
///     let toggle = Switch()
///
///     init(_ title: String) { super.init(Row(Label(title), toggle)) }
/// }
/// ```
open class Component: Widget {
    // Il tient l'objet C, qui serait rendu avec lui.
    private let root: Widget

    /// `root` : le widget extérieur, qui contient les autres.
    public init(_ root: Widget) {
        self.root = root
        super.init(root.handle, owned: false)
    }
}
