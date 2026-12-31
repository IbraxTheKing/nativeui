internal import CNativeUI
import NativeUI

// Pour les tests : une application sans affichage, et des gestes simulés. Les gestes lèvent
// l'erreur sortie d'un rappel. Sans garantie de version.

extension Application {
    /// Application sans affichage, avec une vraie boucle et des dialogues simulés. Se relance, et se
    /// recrée après `destroy()`.
    public static func headless() throws -> Application {
        try checkVersion()
        guard let handle = nui_test_application_create("ax.ibr.nativeui.essais") else {
            throw NativeUIError(.init(rawValue: nui_last_error()) ?? .internal, String(cString: nui_last_error_message()))
        }
        return Application(handle, headless: true)
    }

    /// Répond au plus ancien message, nil : refermé ; `text` pour une demande de texte.
    public static func answerDialog(_ button: Int?, text: String? = nil) throws {
        try perform(nui_test_answer_dialog(Int64(button ?? -1), c(text)))
    }

    /// Répond au plus ancien sélecteur de fichiers.
    public static func answerFiles(_ paths: [String]) throws {
        try perform(withTexts(paths) { nui_test_answer_files($0, $0.count) })
    }

    /// Provoque un défaut interne.
    public static func simulatePanic() throws { try perform(nui_test_panic()) }
}

@MainActor private func perform(_ gesture: @autoclosure () throws -> Int32) throws {
    let status = Result { try check(gesture()) }
    try Application.rethrow()
    try status.get()
}

extension Widget {
    /// Clic.
    public func simulateClick() throws { try perform(nui_test_click(handle)) }

    /// Saisie : le champ contient maintenant ce texte.
    public func simulateTyping(_ text: String) throws { try perform(nui_test_type(handle, c(text))) }

    /// Touche Entrée.
    public func simulateActivation() throws { try perform(nui_test_activate(handle)) }

    /// Coche, décoche, déplie ou replie.
    public func simulateToggle(_ checked: Bool) throws { try perform(nui_test_toggle(handle, c(checked))) }

    /// Règle un curseur ou un champ numérique.
    public func simulateValue(_ value: Double) throws { try perform(nui_test_set_value(handle, value)) }

    /// Choisit un élément ; nil : aucun.
    public func simulateSelection(_ position: Int?) throws { try perform(nui_test_select(handle, Int64(position ?? -1))) }

    /// Choisit une commande de menu ou de barre, ou un bouton de dialogue.
    public func simulateAction(_ id: String) throws { try perform(nui_test_action(handle, c(id))) }

    /// Ferme une fenêtre, un dialogue, une bulle ou un bandeau, comme l'utilisateur.
    public func simulateClose() throws { try perform(nui_test_close(handle)) }
}

extension Canvas {
    /// Donne cette taille à la surface.
    public func simulateResize(_ width: Int, _ height: Int) throws { try perform(nui_test_canvas_resize(handle, c(width), c(height))) }

    /// Bouton enfoncé.
    public func simulatePointerDown(_ x: Double, _ y: Double) throws { try perform(nui_test_canvas_pointer(handle, NUI_EVENT_POINTER_DOWN, x, y)) }

    /// Souris déplacée.
    public func simulatePointerMove(_ x: Double, _ y: Double) throws { try perform(nui_test_canvas_pointer(handle, NUI_EVENT_POINTER_MOVED, x, y)) }

    /// Bouton relâché.
    public func simulatePointerUp(_ x: Double, _ y: Double) throws { try perform(nui_test_canvas_pointer(handle, NUI_EVENT_POINTER_UP, x, y)) }

    /// Touche, écrite comme un raccourci : « Left », « Primary+S ».
    public func simulateKey(_ key: String) throws { try perform(nui_test_canvas_key(handle, c(key))) }

    /// Ce que montre la surface, une opération par ligne.
    public func drawingDescription() throws -> String { try takeText(nui_test_canvas_drawing(handle)) }
}
