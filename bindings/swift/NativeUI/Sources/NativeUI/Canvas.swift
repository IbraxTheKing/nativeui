internal import CNativeUI

/// Dessin d'une ``Canvas``. Un tracé se compose (`rect`, `moveTo`…), puis `paint` le peint et en commence
/// un autre. En pixels logiques, depuis le coin haut gauche.
public final class Drawing: NativeObject {
    init() { super.init(create { nui_drawing_create() }) }

    func clear() { call { nui_drawing_clear(handle) } }

    /// Commence une ligne.
    @discardableResult
    public func moveTo(_ x: Double, _ y: Double) -> Self {
        call { nui_drawing_move_to(handle, x, y) }
        return self
    }

    /// Droite jusqu'au point donné.
    @discardableResult
    public func lineTo(_ x: Double, _ y: Double) -> Self {
        call { nui_drawing_line_to(handle, x, y) }
        return self
    }

    /// Courbe de Bézier jusqu'à (x, y), par deux points de contrôle.
    @discardableResult
    public func cubicTo(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double, _ x: Double, _ y: Double) -> Self {
        call { nui_drawing_cubic_to(handle, x1, y1, x2, y2, x, y) }
        return self
    }

    /// Arc de cercle, relié à ce qui précède. En radians : 0 à droite, dans le sens des aiguilles d'une montre.
    @discardableResult
    public func arc(_ centerX: Double, _ centerY: Double, radius: Double, start: Double, sweep: Double) -> Self {
        call { nui_drawing_arc(handle, centerX, centerY, radius, start, sweep) }
        return self
    }

    /// Relie le dernier point au premier.
    @discardableResult
    public func closePath() -> Self {
        call { nui_drawing_close_path(handle) }
        return self
    }

    /// Rectangle ; `radius` : rayon des coins.
    @discardableResult
    public func rect(_ x: Double, _ y: Double, _ width: Double, _ height: Double, radius: Double = 0) -> Self {
        call { nui_drawing_rect(handle, x, y, width, height, radius) }
        return self
    }

    /// Cercle.
    @discardableResult
    public func circle(_ centerX: Double, _ centerY: Double, radius: Double) -> Self {
        call { nui_drawing_circle(handle, centerX, centerY, radius) }
        return self
    }

    /// Peint l'intérieur et le trait du tracé ; nil : sans.
    @discardableResult
    public func paint(fill: Color? = nil, stroke: Color? = nil, strokeWidth: Double = 1) -> Self {
        call { withColor(fill) { fill in withColor(stroke) { nui_drawing_paint(handle, fill, $0, strokeWidth) } } }
        return self
    }

    /// Écrit une ligne dans la police de l'interface. `horizontal` et `vertical` : ce que (x, y) désigne
    /// dans le texte, son début, son milieu ou sa fin.
    @discardableResult
    public func text(
        _ x: Double, _ y: Double, _ text: String, size: Double, color: Color, bold: Bool = false, horizontal: Align = .start, vertical: Align = .center
    ) -> Self {
        call {
            let text = try c(text)
            return withColor(color) { nui_drawing_text(handle, x, y, text, size, c(bold), $0, horizontal.rawValue, vertical.rawValue) }
        }
        return self
    }

    /// Limite la suite du dessin à un rectangle, jusqu'à ``popClip()``.
    @discardableResult
    public func pushClip(_ x: Double, _ y: Double, _ width: Double, _ height: Double) -> Self {
        call { nui_drawing_push_clip(handle, x, y, width, height) }
        return self
    }

    /// Lève la dernière limite.
    @discardableResult
    public func popClip() -> Self {
        call { nui_drawing_pop_clip(handle) }
        return self
    }
}

/// Surface dessinée par le programme : la classe à étendre pour écrire son propre widget. La surface se
/// tient en vie elle-même jusqu'à sa destruction : une qui n'est jamais placée se détruit par
/// ``NativeObject/destroy()``. Provisoire, comme toute l'interface 0.x.
///
/// ```swift
/// final class Gauge: Canvas {
///     var value = 0.0 { didSet { update() } }
///
///     override func measure(width: Int) -> (width: Int, height: Int)? { (120, 24) }
///
///     override func paint(_ drawing: Drawing, width: Int, height: Int) {
///         drawing.rect(0, 0, Double(width) * value, Double(height), radius: 4)
///             .paint(fill: Color(red: 53, green: 132, blue: 228))
///     }
/// }
/// ```
open class Canvas: Widget {
    private lazy var drawing = Drawing()
    private var measured: (width: Int, height: Int)?

    /// Crée une surface, et la mesure. Une classe qui étend `Canvas` donne d'abord une valeur à ses
    /// propriétés, comme Swift le demande.
    public init() {
        super.init(create { nui_canvas_create() })
        _ = connect(NUI_EVENT_RESIZED) { _ in try self.redraw() }
        update()
    }

    /// Dessine le contenu. Appelée quand la taille change et par ``update()``.
    open func paint(_ drawing: Drawing, width: Int, height: Int) throws {}

    /// Taille dont le contenu a besoin, pour la largeur actuelle (0 au départ) ; nil : celle de
    /// `minimumSize`. La largeur rendue ne doit pas dépendre de celle reçue.
    open func measure(width: Int) -> (width: Int, height: Int)? { nil }

    /// Mesure et dessine à nouveau : à appeler quand le contenu change.
    public func update() {
        do { try redraw() } catch { Application.fail(error) }
    }

    private func redraw() throws {
        let (width, height) = size
        if let need = measure(width: width), measured == nil || need != measured! {
            measured = need
            call { try nui_widget_set_minimum_size(handle, c(need.width), c(need.height)) }
        }
        if width == 0 || height == 0 { return }
        drawing.clear()
        try paint(drawing, width: width, height: height)
        call { nui_canvas_set_drawing(handle, drawing.handle) }
    }

    /// Taille actuelle ; 0 tant que la surface n'est pas à l'écran.
    public var size: (width: Int, height: Int) {
        var (width, height) = (Int32(0), Int32(0))
        call { nui_canvas_size(handle, &width, &height) }
        return (Int(width), Int(height))
    }

    /// Bouton enfoncé, ou doigt posé.
    @discardableResult
    public func onPointerDown(_ function: @escaping @MainActor (PointerEvent) throws -> Void) -> Connection {
        connect(NUI_EVENT_POINTER_DOWN) { try function($0.pointer) }
    }

    /// Déplacement, bouton enfoncé ou non.
    @discardableResult
    public func onPointerMoved(_ function: @escaping @MainActor (PointerEvent) throws -> Void) -> Connection {
        connect(NUI_EVENT_POINTER_MOVED) { try function($0.pointer) }
    }

    /// Bouton relâché.
    @discardableResult
    public func onPointerUp(_ function: @escaping @MainActor (PointerEvent) throws -> Void) -> Connection {
        connect(NUI_EVENT_POINTER_UP) { try function($0.pointer) }
    }

    /// Le pointeur entre dans la surface.
    @discardableResult
    public func onPointerEntered(_ function: @escaping @MainActor (PointerEvent) throws -> Void) -> Connection {
        connect(NUI_EVENT_POINTER_ENTERED) { try function($0.pointer) }
    }

    /// Le pointeur sort de la surface.
    @discardableResult
    public func onPointerLeft(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_POINTER_LEFT) { _ in try function() }
    }

    /// Geste interrompu : ``onPointerUp(_:)`` ne viendra pas.
    @discardableResult
    public func onPointerCancelled(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_POINTER_CANCELLED) { _ in try function() }
    }

    /// Molette ou défilement, en pixels.
    @discardableResult
    public func onScrolled(_ function: @escaping @MainActor (_ x: Double, _ y: Double) throws -> Void) -> Connection {
        connect(NUI_EVENT_SCROLLED) { try function($0.offset.x, $0.offset.y) }
    }

    /// Touche qui n'écrit rien, ou raccourci : « Left », « Primary+C ».
    @discardableResult
    public func onKeyPressed(_ function: @escaping @MainActor (String) throws -> Void) -> Connection {
        connect(NUI_EVENT_KEY_PRESSED) { try function($0.text) }
    }

    /// Texte tapé, déjà composé.
    @discardableResult
    public func onTextInput(_ function: @escaping @MainActor (String) throws -> Void) -> Connection {
        connect(NUI_EVENT_TEXT_INPUT) { try function($0.text) }
    }

    /// Autre thème du système ; vrai s'il est sombre.
    @discardableResult
    public func onAppearanceChanged(_ function: @escaping @MainActor (Bool) throws -> Void) -> Connection {
        connect(NUI_EVENT_APPEARANCE_CHANGED) { try function($0.isChecked) }
    }
}
