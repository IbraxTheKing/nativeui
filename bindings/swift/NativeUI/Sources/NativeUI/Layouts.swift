internal import CNativeUI

/// Plusieurs widgets : ``Column``, ``Row``, ``Flow`` ou ``Overlay``.
public class Layout: Widget {
    fileprivate init(_ handle: OpaquePointer?, _ children: [Widget]) {
        super.init(handle)
        for child in children { add(child) }
    }

    /// Espace entre les widgets.
    @discardableResult
    public func spacing(_ pixels: Int) -> Self {
        call { try nui_layout_set_spacing(handle, c(pixels)) }
        return self
    }

    /// Même taille pour tous.
    @discardableResult
    public func homogeneous(_ homogeneous: Bool = true) -> Self {
        call { nui_layout_set_homogeneous(handle, c(homogeneous)) }
        return self
    }

    /// Ajoute un widget à la fin. Placé ailleurs, il est déplacé.
    public func add(_ child: Widget) { call { nui_layout_add(handle, child.handle) } }

    /// Insère un widget avant cette position.
    public func insert(_ child: Widget, at position: Int) { call { try nui_layout_insert(handle, size(position), child.handle) } }

    /// Ajoute un espace qui prend toute la place libre.
    public func addStretch() { call { nui_layout_add_stretch(handle) } }

    /// Ajoute un espace fixe.
    public func addSpacing(_ pixels: Int) { call { try nui_layout_add_spacing(handle, c(pixels)) } }

    /// Détruit tout son contenu, même ce que le programme tient encore.
    public func clear() { call { nui_layout_clear(handle) } }

    /// Nombre de widgets, espaces compris.
    public var count: Int { read(0) { nui_layout_count(handle, &$0) } }

    /// Clic, ou activation au clavier.
    @discardableResult
    public func onClicked(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLICKED) { _ in try function() }
    }
}

/// Des widgets les uns sous les autres.
public final class Column: Layout {
    /// Range ces widgets.
    public init(_ children: [Widget]) { super.init(create { nui_layout_create(NUI_VERTICAL) }, children) }

    /// Range ces widgets.
    public convenience init(_ children: Widget...) { self.init(children) }
}

/// Des widgets côte à côte.
public final class Row: Layout {
    /// Range ces widgets.
    public init(_ children: [Widget]) { super.init(create { nui_layout_create(NUI_HORIZONTAL) }, children) }

    /// Range ces widgets.
    public convenience init(_ children: Widget...) { self.init(children) }
}

/// Des widgets qui passent à la ligne quand la largeur manque.
public final class Flow: Layout {
    /// Colonnes d'au moins `itemWidth` pixels.
    public init(itemWidth: Int, _ children: [Widget]) { super.init(create { try nui_layout_create_flow(c(itemWidth)) }, children) }

    /// Colonnes d'au moins `itemWidth` pixels.
    public convenience init(itemWidth: Int, _ children: Widget...) { self.init(itemWidth: itemWidth, children) }
}

/// Des widgets les uns sur les autres ; le premier est au fond.
public final class Overlay: Layout {
    /// Range ces widgets.
    public init(_ children: [Widget]) { super.init(create { nui_layout_create_overlay() }, children) }

    /// Range ces widgets.
    public convenience init(_ children: Widget...) { self.init(children) }
}

/// Grille.
public final class Grid: Widget {
    /// Crée une grille vide.
    public init() {
        super.init(create { nui_grid_create() })
    }

    /// Espace entre les lignes et entre les colonnes.
    @discardableResult
    public func spacing(rows: Int, columns: Int) -> Self {
        call { try nui_grid_set_spacing(handle, c(rows), c(columns)) }
        return self
    }

    /// Place un widget sur une ou plusieurs cases, comptées depuis 0.
    @discardableResult
    public func place(_ child: Widget, row: Int, column: Int, rowSpan: Int = 1, columnSpan: Int = 1) -> Self {
        call { try nui_grid_set(handle, child.handle, c(row), c(column), c(rowSpan), c(columnSpan)) }
        return self
    }

    /// Détruit tout son contenu, même ce que le programme tient encore.
    public func clear() { call { nui_grid_clear(handle) } }

    /// Clic, ou activation au clavier.
    @discardableResult
    public func onClicked(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLICKED) { _ in try function() }
    }
}

/// Carte.
public final class Card: Widget {
    /// Crée une carte autour de ce widget.
    public init(_ child: Widget) {
        super.init(create { nui_card_create() })
        self.child(child)
    }

    /// Contenu ; remplace le précédent.
    @discardableResult
    public func child(_ child: Widget) -> Self {
        call { nui_card_set_child(handle, child.handle) }
        return self
    }

    /// Marge intérieure.
    @discardableResult
    public func padding(_ pixels: Int) -> Self {
        call { try nui_card_set_padding(handle, c(pixels)) }
        return self
    }

    /// Clic, ou activation au clavier.
    @discardableResult
    public func onClicked(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLICKED) { _ in try function() }
    }
}

/// Zone défilante.
public final class ScrollArea: Widget {
    /// Fait défiler ce widget.
    public init(_ child: Widget) {
        super.init(create { nui_scroll_area_create() })
        self.child(child)
    }

    /// Contenu ; remplace le précédent.
    @discardableResult
    public func child(_ child: Widget) -> Self {
        call { nui_scroll_area_set_child(handle, child.handle) }
        return self
    }

    /// Reste en bas quand le contenu grandit.
    @discardableResult
    public func followEnd(_ follow: Bool = true) -> Self {
        call { nui_scroll_area_set_follow_end(handle, c(follow)) }
        return self
    }

    /// Fait défiler jusqu'à ce nombre de pixels du haut.
    public func scrollTo(_ offset: Double) { call { nui_scroll_area_scroll_to(handle, offset) } }
}

/// Section repliable.
public final class Expander: Widget {
    /// Crée une section dépliée.
    public init(_ title: String, _ child: Widget) {
        super.init(create { try nui_expander_create(c(title)) })
        self.child(child)
    }

    /// Contenu ; remplace le précédent.
    @discardableResult
    public func child(_ child: Widget) -> Self {
        call { nui_expander_set_child(handle, child.handle) }
        return self
    }

    /// Dépliée ou repliée.
    public var isExpanded: Bool {
        get { read(0) { nui_expander_is_expanded(handle, &$0) } != 0 }
        set { call { nui_expander_set_expanded(handle, c(newValue)) } }
    }

    /// L'utilisateur a changé l'état.
    @discardableResult
    public func onToggled(_ function: @escaping @MainActor (Bool) throws -> Void) -> Connection {
        connect(NUI_EVENT_TOGGLED) { try function($0.isChecked) }
    }
}

/// Des pages, une seule visible.
public final class Stack: Widget {
    /// Crée une pile de ces pages.
    public init(_ pages: Widget...) {
        super.init(create { nui_stack_create() })
        for page in pages { add(page) }
    }

    /// Ajoute une page ; la première s'affiche.
    public func add(_ page: Widget) { call { nui_stack_add(handle, page.handle) } }

    /// Position de la page visible, nil s'il n'y en a pas.
    public var selectedIndex: Int? {
        get { let i = read(Int64(-1)) { nui_stack_current(handle, &$0) }; return i < 0 ? nil : Int(i) }
        set { call { try nui_stack_set_current(handle, size(newValue ?? -1)) } }
    }
}

/// Onglets.
public final class Tabs: Widget {
    /// Crée une barre d'onglets vide.
    public init() {
        super.init(create { nui_tabs_create() })
    }

    /// Ajoute un onglet à la fin.
    @discardableResult
    public func add(_ page: Widget, _ title: String, icon: String? = nil, closable: Bool = false) -> Self {
        call { try nui_tabs_add(handle, page.handle, c(title), c(icon), c(closable)) }
        return self
    }

    /// Retire un onglet ; sa page n'est pas détruite.
    public func remove(at position: Int) { call { try nui_tabs_remove(handle, size(position)) } }

    /// Change le titre d'un onglet.
    @discardableResult
    public func title(at position: Int, _ title: String) -> Self {
        call { try nui_tabs_set_title(handle, size(position), c(title)) }
        return self
    }

    /// Marque un onglet comme modifié, pas encore enregistré.
    @discardableResult
    public func modified(at position: Int, _ modified: Bool) -> Self {
        call { try nui_tabs_set_modified(handle, size(position), c(modified)) }
        return self
    }

    /// Position de l'onglet visible, nil s'il n'y en a pas.
    public var selectedIndex: Int? {
        get { let i = read(Int64(-1)) { nui_tabs_current(handle, &$0) }; return i < 0 ? nil : Int(i) }
        set { call { try nui_tabs_set_current(handle, size(newValue ?? -1)) } }
    }

    /// Nombre d'onglets.
    public var count: Int { read(0) { nui_tabs_count(handle, &$0) } }

    /// Autre onglet visible ; reçoit sa position, nil s'il n'y en a plus. Arrive aussi quand le programme en change.
    @discardableResult
    public func onSelectionChanged(_ function: @escaping @MainActor (Int?) throws -> Void) -> Connection {
        connect(NUI_EVENT_SELECTION_CHANGED) { try function($0.index) }
    }

    /// L'utilisateur veut fermer cet onglet : au programme de le retirer.
    @discardableResult
    public func onCloseRequested(_ function: @escaping @MainActor (Int) throws -> Void) -> Connection {
        connect(NUI_EVENT_TAB_CLOSE_REQUESTED) { try function($0.index ?? 0) }
    }
}

/// Deux volets séparés par une poignée.
public final class Splitter: Widget {
    /// Crée deux volets côte à côte, ou l'un sous l'autre.
    public init(_ orientation: Orientation, _ start: Widget, _ end: Widget) {
        super.init(create { nui_splitter_create(orientation.rawValue, start.handle, end.handle) })
    }

    /// Taille du volet gardé, en pixels ; nil si elle est inconnue.
    public var position: Int? {
        let pixels = read(Int32(-1)) { nui_splitter_position(handle, &$0) }
        return pixels < 0 ? nil : Int(pixels)
    }

    /// Change la taille d'un volet ; `keepEnd` : c'est le second qui la garde quand la place change.
    @discardableResult
    public func position(_ pixels: Int, keepEnd: Bool = false) -> Self {
        call { try nui_splitter_set_position(handle, c(pixels), c(keepEnd)) }
        return self
    }

    /// Poignée déplacée ; reçoit la taille du volet gardé.
    @discardableResult
    public func onMoved(_ function: @escaping @MainActor (Int) throws -> Void) -> Connection {
        connect(NUI_EVENT_SPLIT_MOVED) { try function($0.index ?? 0) }
    }
}
