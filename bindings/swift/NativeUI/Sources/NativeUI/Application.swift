internal import CNativeUI

/// L'application : une seule à la fois, créée avant tout le reste, sur le thread principal.
///
/// ```swift
/// try Application.run(id: "org.exemple.bonjour") { app in
///     Window("Bonjour").child(Label("Bonjour !")).show()
/// }
/// ```
@MainActor
public final class Application {
    /// L'application en cours.
    public private(set) static var current: Application?

    private let handle: OpaquePointer
    private var failure: (any Error)?
    /// Le système tient la boucle : elle tourne encore après ``run()``.
    private var external = false
    private var handler: (@MainActor (any Error) -> Void)?
    /// Les refus reçus par ``attempt(_:)``, qui les attend.
    private static var refusals: [any Error]?

    /// Crée l'application avec l'interface du système. `id` : « org.exemple.bonjour ».
    public convenience init(id: String) throws {
        try Self.checkVersion()
        try self.init(check(nui_application_create(c(id))), headless: false)
    }

    /// La bibliothèque chargée est celle de l'en-tête compilé.
    package static func checkVersion() throws {
        let abi = nui_abi_version(), major = UInt32(NUI_ABI_VERSION_MAJOR), minor = UInt32(NUI_ABI_VERSION_MINOR)
        if abi >> 16 != major || (major == 0 ? abi & 0xFFFF != minor : abi & 0xFFFF < minor) {
            throw NativeUIError(.invalidState, "le paquet Swift et la bibliothèque nativeui_c n'ont pas la même version")
        }
    }

    package init(_ handle: OpaquePointer, headless: Bool) {
        self.handle = handle
        Self.current = self
        MainLoop.attach(headless: headless)
    }

    /// Crée l'application, prépare l'interface, fait tourner la boucle et détruit tout à la fin.
    ///
    /// **Sous iOS, ne rend jamais la main** : le système appelle `prepare` quand l'écran est prêt, et
    /// une erreur qui en sort arrête le programme.
    public static func run(id: String, _ prepare: @MainActor (Application) throws -> Void) throws {
#if os(iOS)
        try withoutActuallyEscaping(prepare) { prepare in
            let launch = Launch {
                do {
                    let app = try Application(id: id)
                    try prepare(app)
                    try app.run()
                } catch { uncaught(error) }
            }
            try check(nui_launch({ data in
                let launch = Unmanaged<Launch>.fromOpaque(data!).takeUnretainedValue()
                MainActor.assumeIsolated { launch.start() }
            }, Unmanaged.passRetained(launch).toOpaque()))
        }
#else
        let app = try Application(id: id)
        defer { app.destroy() }
        try prepare(app)
        try app.run()
#endif
    }

#if os(iOS)
    /// Ce que le système appelle une fois prêt.
    @MainActor
    private final class Launch: Sendable {
        let start: @MainActor () -> Void
        init(_ start: @escaping @MainActor () -> Void) { self.start = start }
    }
#endif

    /// Personne à qui rendre l'erreur : elle arrête le programme.
    private static func uncaught(_ error: any Error) -> Never { fatalError("NativeUI : \(error)") }

    /// Version de NativeUI.
    public nonisolated static var version: String { String(cString: nui_version()) }

    /// Vrai sur le thread de l'interface ; faux sans application.
    public nonisolated static var isUIThread: Bool { nui_is_ui_thread() != 0 }

    /// Exécute une fonction dans le thread de l'interface, sans l'attendre. **S'appelle de n'importe
    /// quel thread**, et garde l'ordre. Faux si l'application n'existe pas ou plus.
    @discardableResult
    public nonisolated static func post(_ function: @escaping @MainActor @Sendable () throws -> Void) -> Bool {
        nui_application_post(Callback.run, Callback { _ in try function() }.retained(), Callback.destroy) == NUI_OK
    }

    /// Une tâche dans l'interface, dont l'erreur suit le chemin de celles des rappels ; `Task` seule
    /// la perdrait. Une annulation n'est pas une erreur.
    @discardableResult
    public static func task(_ function: @escaping @MainActor () async throws -> Void) -> Task<Void, Never> {
        Task {
            do { try await function() } catch is CancellationError {} catch { fail(error) }
        }
    }

    /// Fait tourner la boucle jusqu'à ``quit()`` ou à la fermeture de la dernière fenêtre, **une seule
    /// fois**. Lève l'erreur sortie d'un rappel, ou la première valeur refusée : voir ``onError(_:)``.
    /// À appeler hors de toute tâche : `main` reste synchrone.
    ///
    /// Sous iOS, rend la main tout de suite : l'application vit jusqu'à ce que le système la termine.
    public func run() throws {
        try Self.rethrow()
        try check(nui_application_run(handle))
        external = isRunning
        try Self.rethrow()
    }

    /// Vrai pendant ``run()`` ; sous iOS, tant que le système garde l'application.
    public var isRunning: Bool { Self.current === self && read(0) { nui_application_is_running(handle, &$0) } != 0 }

    /// Arrête la boucle.
    public func quit() { call { nui_application_quit(handle) } }

    /// Détruit l'application et tout ce qu'elle contient. Sans effet la seconde fois, et sous iOS après
    /// ``run()``.
    public func destroy() {
        guard Self.current === self, !(external && isRunning) else { return }
        do { try check(nui_object_destroy(handle)) } catch { return Self.fail(error) }
        Self.current = nil
        // Les tâches qui attendaient une réponse finissent, par `CancellationError`. Swift les fait
        // passer par un autre thread : leur laisser le temps, sans bloquer une fermeture.
        let limit = ContinuousClock.now + .seconds(1)
        while pendingAnswers > 0, ContinuousClock.now < limit { MainLoop.drain() }
    }

    // ── Erreurs ─────────────────────────────────────────────────────────

    /// Reçoit les erreurs sorties des rappels et les valeurs refusées, comme un réglage hors bornes
    /// ou un objet déjà détruit. Sans cette fonction, la première arrête la boucle et ressort de
    /// ``run()``.
    @discardableResult
    public func onError(_ function: (@MainActor (any Error) -> Void)?) -> Self {
        handler = function
        return self
    }

    /// Lève la première valeur refusée pendant `body`, au lieu de la confier à ``onError(_:)`` :
    /// `try Application.attempt { label.inlineStyle(saisi) }`.
    @discardableResult
    public static func attempt<T>(_ body: @MainActor () throws -> T) throws -> T {
        let outer = refusals
        refusals = []
        defer { refusals = outer }
        let result = try body()
        if let first = refusals?.first { throw first }
        return result
    }

    static func refuse(_ error: any Error) {
        if refusals != nil { refusals!.append(error) } else { fail(error) }
    }

    /// Un rappel : ses erreurs, et les refus qu'il provoque, ne sont pas ceux de qui l'a déclenché.
    static func shielded(_ body: @MainActor () throws -> Void) {
        let outer = refusals
        refusals = nil
        defer { refusals = outer }
        do { try body() } catch { fail(error) }
    }

    static func fail(_ error: any Error) {
        guard let app = current else {
            // Personne à qui la rendre.
            print("NativeUI : \(error)")
            return
        }
        if let handler = app.handler { return handler(error) }
        if app.external { uncaught(error) }
        // Les suivantes sont souvent des conséquences de la première.
        if app.failure == nil { app.failure = error }
        _ = nui_application_quit(app.handle)
    }

    package static func rethrow() throws {
        guard let app = current, let failure = app.failure else { return }
        app.failure = nil
        throw failure
    }

    // ── Réglages et services ────────────────────────────────────────────

    /// La fermeture de la dernière fenêtre arrête la boucle. Oui par défaut.
    @discardableResult
    public func quitOnLastWindow(_ quit: Bool) -> Self {
        call { nui_application_set_quit_on_last_window(handle, c(quit)) }
        return self
    }

    /// Apparence claire, sombre, ou celle du système.
    @discardableResult
    public func colorScheme(_ scheme: ColorScheme) -> Self {
        call { nui_application_set_color_scheme(handle, scheme.rawValue) }
        return self
    }

    /// Couleur d'accent ; nil : celle de l'utilisateur.
    @discardableResult
    public func accentColor(_ color: Color?) -> Self {
        call { withColor(color) { nui_application_set_accent_color(handle, $0) } }
        return self
    }

    /// L'interface est-elle sombre en ce moment ?
    public var isDark: Bool { read(0) { nui_application_is_dark(handle, &$0) } != 0 }

    /// Langue du système, « fr-FR ».
    public var locale: String { readText { nui_application_locale(handle) } }

    /// Système sur lequel tourne l'application.
    public var platform: Platform { Platform(rawValue: read(0) { nui_application_platform(handle, &$0) }) ?? .unknown }

    /// « GTK 4.14 / libadwaita 1.5 ».
    public var toolkit: String { readText { nui_application_toolkit(handle) } }

    /// Ce système sait-il le faire ?
    public func support(_ feature: Capability) -> Support {
        Support(rawValue: read(0) { nui_application_support(handle, feature.rawValue, &$0) }) ?? .unsupported
    }

    /// Ajoute une feuille de style, ou remplace celle du même nom. Une erreur de syntaxe laisse
    /// l'ancienne en place.
    public func setStyleSheet(_ name: String, _ source: String) throws {
        try check(nui_application_set_style_sheet(handle, c(name), c(source)))
    }

    /// Retire une feuille de style.
    public func removeStyleSheet(_ name: String) throws {
        try check(nui_application_remove_style_sheet(handle, c(name)))
    }

    /// Fait dire un message aux lecteurs d'écran.
    public func announce(_ message: String, _ when: Politeness = .polite) throws {
        try check(nui_application_announce(handle, c(message), when.rawValue))
    }

    /// Copie un texte dans le presse-papiers.
    public func setClipboardText(_ text: String) throws {
        try check(nui_application_set_clipboard_text(handle, c(text)))
    }

    /// Lit le presse-papiers ; nil s'il n'y a pas de texte.
    public func clipboardText() async throws -> String? {
        try await answer({ $0.optionalText }) { nui_application_request_clipboard_text(handle, Callback.run, $0.retained(), Callback.destroy) }
    }

    /// Ouvre une adresse dans l'application prévue par le système.
    public func openURI(_ uri: String) throws { try check(nui_application_open_uri(handle, c(uri))) }

    /// Envoie une notification.
    public func notify(_ title: String, _ body: String) throws { try check(nui_application_notify(handle, c(title), c(body))) }

    /// Met un fichier ou un dossier à la corbeille.
    public func moveToTrash(_ path: String) throws { try check(nui_application_move_to_trash(handle, c(path))) }

    /// Montre un fichier dans le gestionnaire de fichiers.
    public func revealFile(_ path: String) throws { try check(nui_application_reveal_file(handle, c(path))) }

    // ── Événements ──────────────────────────────────────────────────────

    /// La boucle tourne.
    @discardableResult
    public func onStarted(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        Connection(to: handle, NUI_EVENT_STARTED) { _ in try function() }
    }

    /// Passage en arrière-plan, sur mobile.
    @discardableResult
    public func onSuspended(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        Connection(to: handle, NUI_EVENT_SUSPENDED) { _ in try function() }
    }

    /// Retour au premier plan.
    @discardableResult
    public func onResumed(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        Connection(to: handle, NUI_EVENT_RESUMED) { _ in try function() }
    }

    /// La boucle est arrêtée, les widgets existent encore.
    @discardableResult
    public func onClosing(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        Connection(to: handle, NUI_EVENT_CLOSING) { _ in try function() }
    }

    /// L'apparence a changé ; reçoit vrai si elle est sombre.
    @discardableResult
    public func onAppearanceChanged(_ function: @escaping @MainActor (Bool) throws -> Void) -> Connection {
        Connection(to: handle, NUI_EVENT_APPEARANCE_CHANGED) { try function($0.isChecked) }
    }
}
