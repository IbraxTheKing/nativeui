internal import CNativeUI

/// Texte.
public final class Label: Widget {
    /// Crée un texte.
    public init(_ text: String) {
        super.init(create { try nui_label_create(c(text)) })
    }

    /// Texte affiché.
    public var text: String {
        get { readText { nui_label_text(handle) } }
        set { call { try nui_label_set_text(handle, c(newValue)) } }
    }

    /// Rôle typographique.
    @discardableResult
    public func style(_ style: TextStyle) -> Self {
        call { nui_label_set_style(handle, style.rawValue) }
        return self
    }

    /// Couleur, selon le sens du texte.
    @discardableResult
    public func tone(_ tone: Tone) -> Self {
        call { nui_label_set_tone(handle, tone.rawValue) }
        return self
    }

    /// Passe à la ligne.
    @discardableResult
    public func wrap(_ wrap: Bool = true) -> Self {
        call { nui_label_set_wrap(handle, c(wrap)) }
        return self
    }

    /// Coupe un texte trop long par des points de suspension.
    @discardableResult
    public func elided(_ elided: Bool = true) -> Self {
        call { nui_label_set_elided(handle, c(elided)) }
        return self
    }

    /// Clic, ou activation au clavier.
    @discardableResult
    public func onClicked(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLICKED) { _ in try function() }
    }
}

/// Bouton. Sans texte, l'icône seule ; donner alors un nom accessible.
public final class Button: Widget {
    /// Crée un bouton.
    public init(_ text: String = "") {
        super.init(create { try nui_button_create(c(text)) })
    }

    /// Change le texte.
    @discardableResult
    public func text(_ text: String) -> Self {
        call { try nui_button_set_text(handle, c(text)) }
        return self
    }

    /// Nom commun d'une icône : « save », « folder-open »…
    @discardableResult
    public func icon(_ name: String) -> Self {
        call { try nui_button_set_icon(handle, c(name)) }
        return self
    }

    /// Apparence.
    @discardableResult
    public func style(_ style: ButtonStyle) -> Self {
        call { nui_button_set_style(handle, style.rawValue) }
        return self
    }

    /// Enfoncé.
    @discardableResult
    public func checked(_ checked: Bool) -> Self {
        call { nui_button_set_checked(handle, c(checked)) }
        return self
    }

    /// Menu ouvert par le bouton ; nil l'enlève. Le choix arrive à ``Widget/onAction(_:)``.
    @discardableResult
    public func menu(_ menu: Menu?) -> Self {
        call { nui_button_set_menu(handle, menu?.handle) }
        return self
    }

    /// Clic, ou activation au clavier.
    @discardableResult
    public func onClicked(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLICKED) { _ in try function() }
    }
}

/// Champ de saisie d'une ligne.
public final class LineEdit: Widget {
    /// Crée un champ vide.
    public init(_ kind: LineEditKind = .text) {
        super.init(create { nui_line_edit_create(kind.rawValue) })
    }

    /// Le texte saisi.
    public var text: String {
        get { readText { nui_line_edit_text(handle) } }
        set { call { try nui_line_edit_set_text(handle, c(newValue)) } }
    }

    /// Invite affichée quand le champ est vide.
    @discardableResult
    public func placeholder(_ text: String) -> Self {
        call { try nui_line_edit_set_placeholder(handle, c(text)) }
        return self
    }

    /// L'utilisateur a changé le texte.
    @discardableResult
    public func onTextChanged(_ function: @escaping @MainActor (String) throws -> Void) -> Connection {
        connect(NUI_EVENT_TEXT_CHANGED) { try function($0.text) }
    }

    /// Touche Entrée.
    @discardableResult
    public func onActivated(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_ACTIVATED) { _ in try function() }
    }
}

/// Zone de texte.
public final class TextEdit: Widget {
    /// Crée une zone vide ; `code` : police à chasse fixe.
    public init(code: Bool = false) {
        super.init(create { nui_text_edit_create(c(code)) })
    }

    /// Le texte saisi.
    public var text: String {
        get { readText { nui_text_edit_text(handle) } }
        set { call { try nui_text_edit_set_text(handle, c(newValue)) } }
    }

    /// Passe à la ligne. Oui par défaut.
    @discardableResult
    public func wrap(_ wrap: Bool) -> Self {
        call { nui_text_edit_set_wrap(handle, c(wrap)) }
        return self
    }

    /// L'utilisateur a changé le texte.
    @discardableResult
    public func onTextChanged(_ function: @escaping @MainActor (String) throws -> Void) -> Connection {
        connect(NUI_EVENT_TEXT_CHANGED) { try function($0.text) }
    }
}

/// Case à cocher.
public final class CheckBox: Widget {
    /// Crée une case.
    public init(_ text: String, checked: Bool = false) {
        super.init(create { try nui_check_box_create(c(text), c(checked)) })
    }

    /// Change le texte.
    @discardableResult
    public func text(_ text: String) -> Self {
        call { try nui_check_box_set_text(handle, c(text)) }
        return self
    }

    /// Cochée ou non.
    public var isChecked: Bool {
        get { read(0) { nui_check_box_is_checked(handle, &$0) } != 0 }
        set { call { nui_check_box_set_checked(handle, c(newValue)) } }
    }

    /// L'utilisateur a changé l'état.
    @discardableResult
    public func onToggled(_ function: @escaping @MainActor (Bool) throws -> Void) -> Connection {
        connect(NUI_EVENT_TOGGLED) { try function($0.isChecked) }
    }
}

/// Interrupteur.
public final class Switch: Widget {
    /// Crée un interrupteur.
    public init(checked: Bool = false) {
        super.init(create { nui_switch_create(c(checked)) })
    }

    /// Allumé ou éteint.
    public var isChecked: Bool {
        get { read(0) { nui_switch_is_checked(handle, &$0) } != 0 }
        set { call { nui_switch_set_checked(handle, c(newValue)) } }
    }

    /// L'utilisateur a changé l'état.
    @discardableResult
    public func onToggled(_ function: @escaping @MainActor (Bool) throws -> Void) -> Connection {
        connect(NUI_EVENT_TOGGLED) { try function($0.isChecked) }
    }
}

/// Curseur.
public final class Slider: Widget {
    /// Crée un curseur.
    public init(_ range: ClosedRange<Double>, step: Double) {
        super.init(create { nui_slider_create(range.lowerBound, range.upperBound, step) })
    }

    /// Change les bornes et le pas.
    @discardableResult
    public func range(_ range: ClosedRange<Double>, step: Double) -> Self {
        call { nui_slider_set_range(handle, range.lowerBound, range.upperBound, step) }
        return self
    }

    /// Valeur.
    public var value: Double {
        get { read(0) { nui_slider_value(handle, &$0) } }
        set { call { nui_slider_set_value(handle, newValue) } }
    }

    /// L'utilisateur a changé la valeur.
    @discardableResult
    public func onValueChanged(_ function: @escaping @MainActor (Double) throws -> Void) -> Connection {
        connect(NUI_EVENT_VALUE_CHANGED) { try function($0.value) }
    }
}

/// Champ numérique.
public final class NumberField: Widget {
    /// Crée un champ numérique.
    public init(_ range: ClosedRange<Double>, step: Double) {
        super.init(create { nui_number_field_create(range.lowerBound, range.upperBound, step) })
    }

    /// Change les bornes et le pas.
    @discardableResult
    public func range(_ range: ClosedRange<Double>, step: Double) -> Self {
        call { nui_number_field_set_range(handle, range.lowerBound, range.upperBound, step) }
        return self
    }

    /// Valeur.
    public var value: Double {
        get { read(0) { nui_number_field_value(handle, &$0) } }
        set { call { nui_number_field_set_value(handle, newValue) } }
    }

    /// Chiffres après la virgule.
    @discardableResult
    public func digits(_ digits: Int) -> Self {
        call { try nui_number_field_set_digits(handle, UInt32(size(digits))) }
        return self
    }

    /// L'utilisateur a changé la valeur.
    @discardableResult
    public func onValueChanged(_ function: @escaping @MainActor (Double) throws -> Void) -> Connection {
        connect(NUI_EVENT_VALUE_CHANGED) { try function($0.value) }
    }
}

/// Barre de progression.
public final class ProgressBar: Widget {
    /// Crée une barre vide.
    public init() {
        super.init(create { nui_progress_bar_create() })
    }

    /// Avancement, de 0 à 1.
    @discardableResult
    public func value(_ value: Double) -> Self {
        call { nui_progress_bar_set_value(handle, value) }
        return self
    }
}

/// Indicateur d'activité.
public final class Spinner: Widget {
    /// Crée un indicateur en marche.
    public init() {
        super.init(create { nui_spinner_create() })
    }

    /// En marche, ou caché.
    @discardableResult
    public func active(_ active: Bool) -> Self {
        call { nui_spinner_set_active(handle, c(active)) }
        return self
    }
}

/// Liste déroulante, ou segments.
public final class Choice: Widget {
    /// Crée un choix ; rien n'est choisi au départ.
    public init(_ items: [String], kind: ChoiceKind = .combo) {
        super.init(create { try withTexts(items) { nui_choice_create(kind.rawValue, $0, $0.count) } })
    }

    /// Textes proposés. Les remplacer annule le choix.
    @discardableResult
    public func items(_ items: [String]) -> Self {
        call { try withTexts(items) { nui_choice_set_items(handle, $0, $0.count) } }
        return self
    }

    /// Position choisie, nil si rien ne l'est.
    public var selectedIndex: Int? {
        get { let i = read(Int64(-1)) { nui_choice_current(handle, &$0) }; return i < 0 ? nil : Int(i) }
        set { call { nui_choice_set_current(handle, Int64(newValue ?? -1)) } }
    }

    /// L'utilisateur a choisi ; reçoit la position, nil s'il n'y en a pas.
    @discardableResult
    public func onSelectionChanged(_ function: @escaping @MainActor (Int?) throws -> Void) -> Connection {
        connect(NUI_EVENT_SELECTION_CHANGED) { try function($0.index) }
    }
}

/// Liste de lignes.
public final class ListView: Widget {
    /// Crée une liste avec ces titres.
    public init(_ titles: [String] = []) {
        super.init(create { nui_list_create() })
        if !titles.isEmpty { self.titles(titles) }
    }

    /// Remplace toutes les lignes ; celles qui ne changent pas gardent leur affichage.
    @discardableResult
    public func titles(_ titles: [String]) -> Self {
        call { try withTexts(titles) { nui_list_set_titles(handle, $0, $0.count) } }
        return self
    }

    /// Ajoute une ligne à la fin.
    public func append(_ item: ListItem) { insert(item, at: count) }

    /// Insère une ligne avant cette position.
    public func insert(_ item: ListItem, at position: Int) {
        call { try nui_list_insert(handle, size(position), c(item.title), c(item.subtitle), c(item.icon)) }
    }

    /// Remplace une ligne.
    public func replace(at position: Int, with item: ListItem) {
        call { try nui_list_set(handle, size(position), c(item.title), c(item.subtitle), c(item.icon)) }
    }

    /// Retire des lignes à partir de cette position.
    public func remove(at position: Int, count: Int = 1) {
        call { try nui_list_remove(handle, size(position), size(count)) }
    }

    /// Retire toutes les lignes.
    public func clear() { titles([]) }

    /// Nombre de lignes.
    public var count: Int { read(0) { nui_list_count(handle, &$0) } }

    /// Position de la ligne choisie, nil si aucune ne l'est.
    public var selectedIndex: Int? {
        get { let i = read(Int64(-1)) { nui_list_current(handle, &$0) }; return i < 0 ? nil : Int(i) }
        set { call { nui_list_set_current(handle, Int64(newValue ?? -1)) } }
    }

    /// L'utilisateur a choisi ; reçoit la position, nil s'il n'y en a pas.
    @discardableResult
    public func onSelectionChanged(_ function: @escaping @MainActor (Int?) throws -> Void) -> Connection {
        connect(NUI_EVENT_SELECTION_CHANGED) { try function($0.index) }
    }
}

/// Date.
public final class DatePicker: Widget {
    /// Crée un choix de date, vide.
    public init() {
        super.init(create { nui_date_picker_create() })
    }

    /// La date, ou nil.
    public var date: CalendarDate? {
        get {
            var (year, month, day) = (Int32(0), Int32(0), Int32(0))
            call { nui_date_picker_date(handle, &year, &month, &day) }
            return CalendarDate(year, month, day)
        }
        set { call { try nui_date_picker_set_date(handle, c(newValue?.year ?? 0), c(newValue?.month ?? 0), c(newValue?.day ?? 0)) } }
    }

    /// L'utilisateur a changé la date ; nil s'il l'a effacée.
    @discardableResult
    public func onDateChanged(_ function: @escaping @MainActor (CalendarDate?) throws -> Void) -> Connection {
        connect(NUI_EVENT_DATE_CHANGED) { try function($0.date) }
    }
}

/// Image.
public final class Image: Widget {
    /// Crée une image vide.
    public init() {
        super.init(create { nui_image_create() })
    }

    /// Change les pixels : quatre octets chacun (rouge, vert, bleu, opacité), ligne par ligne, sans marge. Copiés.
    @discardableResult
    public func rgba(width: Int, height: Int, _ pixels: [UInt8]) -> Self {
        call { try nui_image_set_rgba(handle, UInt32(c(size(width))), UInt32(c(size(height))), pixels, pixels.count) }
        return self
    }

    /// Clic, ou activation au clavier.
    @discardableResult
    public func onClicked(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLICKED) { _ in try function() }
    }
}

/// Icône du système, par son nom commun.
public final class Icon: Widget {
    /// Crée une icône ; `size` : côté en pixels, 0 pour la taille ordinaire.
    public init(_ name: String, size: Int = 0) {
        super.init(create { try nui_icon_create(c(name), c(size)) })
    }

    /// Couleur, selon le sens.
    @discardableResult
    public func tone(_ tone: Tone) -> Self {
        call { nui_icon_set_tone(handle, tone.rawValue) }
        return self
    }

    /// Clic, ou activation au clavier.
    @discardableResult
    public func onClicked(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLICKED) { _ in try function() }
    }
}

/// Pastille.
public final class Badge: Widget {
    /// Crée une pastille.
    public init(_ text: String, _ tone: Tone = .neutral) {
        super.init(create { try nui_badge_create(c(text), tone.rawValue) })
    }

    /// Change le texte et la couleur.
    @discardableResult
    public func set(_ text: String, _ tone: Tone) -> Self {
        call { try nui_badge_set(handle, c(text), tone.rawValue) }
        return self
    }

    /// Clic, ou activation au clavier.
    @discardableResult
    public func onClicked(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLICKED) { _ in try function() }
    }
}

/// Bandeau d'information.
public final class InfoBar: Widget {
    /// Crée un bandeau.
    public init(_ title: String, _ message: String, _ tone: Tone = .neutral) {
        super.init(create { try nui_info_bar_create(c(title), c(message), tone.rawValue) })
    }

    /// Le message.
    @discardableResult
    public func text(_ message: String) -> Self {
        call { try nui_info_bar_set_text(handle, c(message)) }
        return self
    }

    /// Bouton de fermeture.
    @discardableResult
    public func closable(_ closable: Bool) -> Self {
        call { nui_info_bar_set_closable(handle, c(closable)) }
        return self
    }

    /// Son bouton, qui arrive à ``Widget/onAction(_:)``.
    @discardableResult
    public func action(_ id: String, _ title: String) -> Self {
        call { try nui_info_bar_set_action(handle, c(id), c(title)) }
        return self
    }

    /// Refermé par l'utilisateur.
    @discardableResult
    public func onClosed(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_CLOSED) { _ in try function() }
    }
}

/// Trait de séparation.
public final class Separator: Widget {
    /// Crée un trait.
    public init() {
        super.init(create { nui_separator_create() })
    }
}

/// Menu, à donner à une fenêtre, à un bouton ou à un widget, qui en prennent une copie. Le choix
/// d'une commande arrive à leur ``Widget/onAction(_:)``.
public final class Menu: NativeObject {
    /// Crée un menu vide.
    public init(_ title: String = "") {
        super.init(create { try nui_menu_create(c(title)) })
    }

    /// Ajoute une commande ; `shortcut` : « Primary+S ».
    @discardableResult
    public func add(_ id: String, _ title: String, icon: String? = nil, shortcut: String? = nil) -> Self {
        call { try nui_menu_add_item(handle, c(id), c(title), c(icon), c(shortcut)) }
        return self
    }

    /// Ajoute un séparateur.
    @discardableResult
    public func addSeparator() -> Self {
        call { nui_menu_add_separator(handle) }
        return self
    }

    /// Ajoute une copie d'un autre menu.
    @discardableResult
    public func add(_ submenu: Menu) -> Self {
        call { nui_menu_add_submenu(handle, submenu.handle) }
        return self
    }

    /// Active ou grise une commande.
    @discardableResult
    public func enabled(_ id: String, _ enabled: Bool) -> Self {
        call { try nui_menu_set_enabled(handle, c(id), c(enabled)) }
        return self
    }

    /// Fait d'une commande une case, cochée ou non.
    @discardableResult
    public func checked(_ id: String, _ checked: Bool) -> Self {
        call { try nui_menu_set_checked(handle, c(id), c(checked)) }
        return self
    }

    /// Signale une commande qui détruit des données.
    @discardableResult
    public func destructive(_ id: String, _ destructive: Bool = true) -> Self {
        call { try nui_menu_set_destructive(handle, c(id), c(destructive)) }
        return self
    }
}

/// Minuteur dans le thread de l'interface. En marche, il bat jusqu'à ``stop()``, même si le programme
/// l'oublie. (`Timer` est déjà pris par Foundation.)
public final class UITimer: NativeObject {
    /// Crée un minuteur arrêté.
    public init(every interval: Duration) {
        super.init(create { try nui_timer_create(milliseconds(interval)) })
    }

    /// Délai entre deux battements.
    @discardableResult
    public func interval(_ interval: Duration) -> Self {
        call { try nui_timer_set_interval(handle, milliseconds(interval)) }
        return self
    }

    /// Démarre, ou repart de zéro.
    public func start() { call { nui_timer_start(handle) } }

    /// Arrête.
    public func stop() { call { nui_timer_stop(handle) } }

    /// Battement.
    @discardableResult
    public func onTimeout(_ function: @escaping @MainActor () throws -> Void) -> Connection {
        connect(NUI_EVENT_TIMEOUT) { _ in try function() }
    }
}

private func milliseconds(_ duration: Duration) throws -> UInt32 {
    guard let value = UInt32(exactly: (duration / .milliseconds(1)).rounded()) else {
        throw NativeUIError(.invalidArgument, "délai impossible : \(duration)")
    }
    return value
}
