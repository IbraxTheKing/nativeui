internal import CNativeUI

/// Refus de NativeUI ou du système.
public struct NativeUIError: Error, Equatable, CustomStringConvertible {
    /// Sorte de refus.
    public enum Code: Int32, Sendable {
        /// Une valeur obligatoire manque ; aussi : l'objet n'a pas pu être créé.
        case nullArgument = 1
        /// Valeur refusée ; rien n'a changé.
        case invalidArgument
        /// Texte mal formé.
        case invalidUTF8
        /// L'objet n'existe plus.
        case invalidHandle
        /// L'objet n'est pas du type attendu.
        case wrongType
        /// Appel hors du thread de l'interface.
        case wrongThread
        /// Aucune application n'est créée.
        case notInitialized
        /// Une application existe déjà.
        case alreadyInitialized
        /// Pas maintenant.
        case invalidState
        /// Ce système ne sait pas le faire.
        case unsupported
        /// Le système a refusé ou échoué.
        case platform
        /// Défaut de NativeUI, à signaler.
        case `internal`
    }

    /// Sorte de refus.
    public let code: Code
    /// Ce qui s'est passé, pour le développeur.
    public let message: String

    /// « invalidArgument : … ».
    public var description: String { "\(code) : \(message)" }

    package init(_ code: Code, _ message: String) {
        self.code = code
        self.message = message
    }

    /// La dernière erreur de ce thread.
    fileprivate init(status: NuiStatus) {
        self.init(Code(rawValue: status) ?? .internal, String(cString: nui_last_error_message()))
    }
}

package func check(_ status: Int32) throws {
    if status != NUI_OK { throw NativeUIError(status: status) }
}

func check(_ created: OpaquePointer?) throws -> OpaquePointer {
    guard let created else { throw NativeUIError(status: nui_last_error()) }
    return created
}

// Une valeur refusée par un réglage ou un constructeur suit le chemin décrit par
// `Application.onError` : Swift ne laisse pas une affectation lever une erreur.

@MainActor func call(_ body: () throws -> NuiStatus) {
    do { try check(body()) } catch { Application.refuse(error) }
}

@MainActor func create(_ body: () throws -> OpaquePointer?) -> OpaquePointer? {
    do { return try check(body()) } catch {
        Application.refuse(error)
        return nil
    }
}

/// Lit une valeur ; en cas de refus, celle donnée.
@MainActor func read<T>(_ initial: T, _ body: (inout T) -> NuiStatus) -> T {
    var value = initial
    call { body(&value) }
    return value
}

@MainActor func readText(_ body: () -> UnsafeMutablePointer<CChar>?) -> String {
    do { return try takeText(body()) } catch {
        Application.refuse(error)
        return ""
    }
}

package func takeText(_ text: UnsafeMutablePointer<CChar>?) throws -> String {
    guard let text else { throw NativeUIError(status: nui_last_error()) }
    defer { nui_string_free(text) }
    return String(cString: text)
}

// ── Vers le C ───────────────────────────────────────────────────────────

/// Un caractère nul finirait le texte.
package func c(_ text: String?) throws -> String? {
    if text?.utf8.contains(0) == true { throw NativeUIError(.invalidArgument, "le texte contient un caractère nul") }
    return text
}

package func c(_ number: Int) throws -> Int32 {
    guard let value = Int32(exactly: number) else { throw NativeUIError(.invalidArgument, "\(number) est trop grand") }
    return value
}

package func c(_ value: Bool) -> Int32 { value ? 1 : 0 }

/// Une position ou un nombre.
func size(_ number: Int) throws -> Int {
    if number < 0 { throw NativeUIError(.invalidArgument, "\(number) est négatif") }
    return number
}

func withColor<R>(_ color: Color?, _ body: (UnsafePointer<NuiColor>?) -> R) -> R {
    guard let color else { return body(nil) }
    var value = NuiColor(red: color.red, green: color.green, blue: color.blue, alpha: color.alpha)
    return body(&value)
}

/// Un tableau de chaînes C, valable pendant `body`.
package func withTexts<R>(_ texts: [String], _ body: ([UnsafePointer<CChar>?]) throws -> R) throws -> R {
    var copies: [UnsafeMutablePointer<CChar>] = []
    defer { copies.forEach { $0.deallocate() } }
    for text in texts {
        let bytes = Array((try c(text) ?? "").utf8CString)
        let copy = UnsafeMutablePointer<CChar>.allocate(capacity: bytes.count)
        copy.initialize(from: bytes, count: bytes.count)
        copies.append(copy)
    }
    return try body(copies.map { UnsafePointer($0) })
}

// ── Rappels ─────────────────────────────────────────────────────────────

/// Un événement, à lire pendant le rappel seulement.
struct Event {
    let data: UnsafePointer<NuiEvent>

    var optionalText: String? { data.pointee.text.map { String(cString: $0) } }
    var text: String { optionalText ?? "" }
    var index: Int? { data.pointee.index < 0 ? nil : Int(data.pointee.index) }
    var value: Double { data.pointee.value }
    var isChecked: Bool { data.pointee.checked != 0 }
    var size: (width: Int, height: Int) { (Int(data.pointee.width), Int(data.pointee.height)) }
    var offset: (x: Double, y: Double) { (data.pointee.x, data.pointee.y) }
    var date: CalendarDate? { CalendarDate(data.pointee.year, data.pointee.month, data.pointee.day) }
    var pointer: PointerEvent {
        PointerEvent(x: data.pointee.x, y: data.pointee.y, button: PointerButton(rawValue: data.pointee.button) ?? .none, clicks: Int(data.pointee.clicks))
    }
    var paths: [String] {
        (0..<data.pointee.path_count).map { i in data.pointee.paths[i].map { String(cString: $0) } ?? "" }
    }
}

/// Une fonction confiée à la bibliothèque, qui la tient jusqu'à ne plus en avoir besoin.
final class Callback {
    private let function: @MainActor (Event) throws -> Void
    /// Appelée quand la bibliothèque la rend.
    private let dropped: () -> Void

    init(_ function: @escaping @MainActor (Event) throws -> Void, dropped: @escaping () -> Void = {}) {
        self.function = function
        self.dropped = dropped
    }

    func retained() -> UnsafeMutableRawPointer { Unmanaged.passRetained(self).toOpaque() }

    static let run: NuiCallback = { event, data in
        let call = Call(callback: Unmanaged<Callback>.fromOpaque(data!).takeUnretainedValue(), event: Event(data: event!))
        MainActor.assumeIsolated {
            Application.shielded { try call.callback.function(call.event) }
        }
    }

    /// La bibliothèque appelle toujours sur le thread de l'interface : rien n'en change.
    private struct Call: @unchecked Sendable {
        let callback: Callback
        let event: Event
    }

    static let destroy: NuiDestroy = { data in
        Unmanaged<Callback>.fromOpaque(data!).takeRetainedValue().dropped()
    }
}

/// Les tâches arrêtées dans ``answer(_:_:)``.
@MainActor var pendingAnswers = 0

/// Une réponse qui arrive par un rappel. Abandonnée avec l'application : `CancellationError`.
@MainActor func answer<T: Sendable>(_ read: @escaping @MainActor (Event) -> T, _ ask: (Callback) throws -> NuiStatus) async throws -> T {
    pendingAnswers += 1
    defer { pendingAnswers -= 1 }
    return try await withCheckedThrowingContinuation { continuation in
        var waiting: CheckedContinuation<T, any Error>? = continuation
        var asking = true
        let callback = Callback({ event in
            waiting?.resume(returning: read(event))
            waiting = nil
        }, dropped: {
            // Pendant la demande, c'est un refus : l'erreur vient ensuite.
            if asking { return }
            waiting?.resume(throwing: CancellationError())
            waiting = nil
        })
        do { try check(ask(callback)) } catch {
            waiting?.resume(throwing: error)
            waiting = nil
        }
        asking = false
    }
}
