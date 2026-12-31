internal import CNativeUI

/// Un numéro, pas une adresse : il peut passer d'un thread à l'autre.
private struct Handle: @unchecked Sendable { let value: OpaquePointer? }

/// Tout objet de NativeUI, sauf l'application. Quand le programme l'oublie, il vit tant qu'un
/// parent ou l'écran le tient : rien n'est à garder ni à fermer. ``destroy()`` le détruit avant.
@MainActor
open class NativeObject: CustomStringConvertible {
    /// Handle C, pour ce que cette interface ne couvre pas ; nil si l'objet n'a pas pu être créé.
    public nonisolated var handle: OpaquePointer? { native.value }
    private nonisolated let native: Handle
    private let owned: Bool

    package init(_ handle: OpaquePointer?, owned: Bool = true) {
        native = Handle(value: handle)
        self.owned = owned
    }

    deinit {
        // Permis depuis tout thread, et même après l'application.
        if owned, let handle { _ = nui_object_release(handle) }
    }

    /// Vrai tant que l'objet existe.
    public var isAlive: Bool { nui_object_is_alive(handle) != 0 }

    /// Détruit l'objet et son contenu maintenant, même à l'écran. Sans effet s'il n'existe plus.
    public func destroy() {
        if isAlive { call { nui_object_destroy(handle) } }
    }

    /// L'objet n'existe plus.
    @discardableResult
    public func onDestroyed(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_DESTROYED) { _ in try function() }
    }

    func connect(_ kind: NuiEventType, _ function: @escaping @MainActor (Event) throws -> Void) -> Connection {
        Connection(to: handle, kind, function)
    }

    /// « Label », et « (détruit) » s'il n'existe plus.
    public nonisolated var description: String {
        let name = String(describing: type(of: self))
        return nui_object_is_alive(handle) != 0 ? name : "\(name) (détruit)"
    }
}

/// Un abonnement à un événement. Il dure autant que l'objet : le garder n'est utile que pour
/// l'arrêter avant.
@MainActor
public final class Connection {
    private var handle: OpaquePointer?

    init(to source: OpaquePointer?, _ kind: NuiEventType, _ function: @escaping @MainActor (Event) throws -> Void) {
        handle = create { nui_object_connect(source, kind, Callback.run, Callback(function).retained(), Callback.destroy) }
    }

    /// Arrête l'abonnement, même pendant son propre rappel. Sans effet la seconde fois.
    public func disconnect() {
        // Refusé si l'objet a disparu : l'abonnement est déjà fini.
        if let handle { _ = nui_connection_disconnect(handle) }
        handle = nil
    }
}
