// Conformité de la liaison Swift : les scénarios de docs/ffi/conformite.md. Sans argument, sans
// affichage ; avec « natif », sur l'interface réelle du système.

import CNativeUI
import Dispatch
import Foundation
import NativeUI
import NativeUITesting

struct Boom: Error {}

/// Tout de suite, pour savoir où un programme bloqué s'est arrêté.
nonisolated func print(_ text: String) { FileHandle.standardOutput.write(Data((text + "\n").utf8)) }

let native = CommandLine.arguments.dropFirst().first == "natif"
var failures = 0
var before = 0
var scenario = ""

/// La suite d'un scénario, une fois que la boucle a tourné un instant et que la condition est vraie.
/// Une machine chargée peut être lente : après dix secondes, la suite a lieu quand même, et ses
/// vérifications échouent.
var next: [(run: @MainActor () throws -> Void, ready: @MainActor () -> Bool)] = []

@MainActor func then(_ ready: @escaping @MainActor () -> Bool = { true }, _ run: @escaping @MainActor () throws -> Void) {
    next.append((run, within(ready)))
}

@MainActor func within(_ ready: @escaping @MainActor () -> Bool) -> @MainActor () -> Bool {
    let limit = ContinuousClock.now + .seconds(10)
    return { ready() || ContinuousClock.now > limit }
}

@MainActor func expect(_ ok: Bool, line: Int = #line) {
    if ok { return }
    failures += 1
    print("  ÉCHEC \(scenario):\(line)")
}

@MainActor func fails(_ code: NativeUIError.Code, line: Int = #line, _ body: @MainActor () throws -> Void) {
    do {
        try Application.attempt(body)
        print("  ÉCHEC \(scenario):\(line) : \(code) attendue, rien reçu")
    } catch let error as NativeUIError where error.code == code && !error.message.isEmpty {
        return
    } catch {
        print("  ÉCHEC \(scenario):\(line) : \(code) attendue, reçu : \(error)")
    }
    failures += 1
}

@MainActor func booms(line: Int = #line, _ body: @MainActor () throws -> Void) {
    do {
        try body()
        expect(false, line: line)
    } catch { expect(error is Boom, line: line) }
}

/// Laisse tourner la boucle un instant, et jusqu'à ce que la condition soit vraie. Sans affichage
/// seulement : celle du système ne tourne qu'une fois.
@MainActor func settle(_ app: Application, _ ready: @escaping @MainActor () -> Bool = { true }) throws {
    let done = within(ready)
    let timer = UITimer(every: .milliseconds(50))
    timer.onTimeout { if done() { app.quit() } }
    timer.start()
    try app.run()
    timer.destroy()
}

@MainActor func beforeApplication() {
    expect(Application.version.count >= 5)
    expect(!Application.isUIThread && Application.current == nil)
    fails(.notInitialized) { _ = Label("x") }
    expect(!Application.post { expect(false) })
}

@MainActor func windows(_ app: Application) {
    var gone = 0, childGone = 0
    let label = Label("contenu")
    let w = Window("Fenêtre").size(480, 320).child(label)
    w.onDestroyed { gone += 1 }
    label.onDestroyed { childGone += 1 }
    fails(.invalidArgument) { w.size(0, 320) }
    fails(.invalidArgument) { w.size(1 << 40, 320) }
    w.show()
    then {
        expect(w.isAlive)
        w.close()
        w.close()
        w.destroy()
        expect(gone == 1 && childGone == 1)
        fails(.invalidHandle) { w.title("x") }
        fails(.invalidHandle) { label.text = "x" }
        expect(label.description == "Label (détruit)")
    }
}

@MainActor func closing(_ app: Application) throws {
    var asked = 0
    let w = Window("Fermeture").confirmClose()
    w.onCloseRequested { asked += 1 }
    try w.simulateClose()
    expect(asked == 1 && w.isAlive)
    w.confirmClose(false)
    try w.simulateClose()
    expect(asked == 2 && !w.isAlive)
    // Avec le système, c'est ainsi que finit le programme : voir la fin.
    if native { return }
    let closed = lastWindow(app)
    try app.run()
    closed()
}

/// La dernière fenêtre fermée arrête la boucle. Rend ce qui le vérifie ensuite.
@MainActor func lastWindow(_ app: Application) -> @MainActor () -> Void {
    app.quitOnLastWindow(true)
    let last = Window("Dernière")
    last.show()
    let timer = UITimer(every: .milliseconds(20))
    timer.onTimeout { last.close() }
    timer.start()
    return {
        expect(!last.isAlive)
        timer.stop()
        app.quitOnLastWindow(false)
    }
}

@MainActor func widgets(_ app: Application) throws {
    let label = Label("a").style(.title).margins(4).tooltip("aide")
    label.text = "héhé 🎉"
    label.margins(top: 1, right: 2, bottom: 3, left: 4)
    expect(label.text == "héhé 🎉")
    fails(.invalidArgument) { label.text = "a\0b" }
    expect(label.text == "héhé 🎉")
    let button = Button("Enregistrer").icon("save").style(.accent)
    fails(.invalidArgument) { button.icon("icône-inconnue") }

    let line = LineEdit().placeholder("ici"), text = TextEdit(code: true)
    line.text = "abc"
    text.text = "a\nb"
    expect(line.text == "abc" && text.text == "a\nb")
    let box = CheckBox("Option", checked: true)
    expect(box.isChecked)
    box.isChecked = false
    expect(!box.isChecked)
    let slider = Slider(0...10, step: 1)
    slider.value = 4
    expect(slider.value == 4)
    fails(.invalidArgument) { _ = Slider(0...10, step: .nan) }

    let choice = Choice(["un", "deux", "trois"])
    expect(choice.selectedIndex == nil)
    choice.selectedIndex = 2
    expect(choice.selectedIndex == 2)
    fails(.invalidArgument) { choice.selectedIndex = 3 }
    choice.items(["seul"])

    let list = ListView(["un", "deux", "trois"])
    list.insert(ListItem("un et demi", subtitle: "sous-titre", icon: "folder"), at: 1)
    list.append(ListItem("quatre", icon: "save"))
    list.remove(at: 0)
    expect(list.count == 4)
    fails(.invalidArgument) { list.remove(at: 2, count: 5) }
    fails(.invalidArgument) { list.remove(at: -1) }
    list.selectedIndex = 2
    expect(list.selectedIndex == 2)
    list.selectedIndex = nil
    expect(list.selectedIndex == nil)
    list.clear()
    expect(list.count == 0)

    let leap = CalendarDate(year: 2028, month: 2, day: 29), date = DatePicker()
    date.date = leap
    expect(date.date == leap)
    date.date = nil
    expect(date.date == nil)

    Image().rgba(width: 2, height: 1, [255, 0, 0, 255, 0, 255, 0, 255])
    fails(.invalidArgument) { Image().rgba(width: 2, height: 2, [0, 0, 0]) }
    label.foreground(Color(red: 200, green: 0, blue: 0)).foreground(nil).align(.center, .start).inlineStyle("margin: 4")
    fails(.invalidArgument) { label.inlineStyle("margin 4 {") }
    label.accessibleName("Titre")
    try app.setStyleSheet("essai", "label { margin: 2; }")
    try app.removeStyleSheet("essai")
}

@MainActor func events(_ app: Application) throws {
    var clicks = 0
    let button = Button("Clic")
    let connection = button.onClicked { clicks += 1 }
    try button.simulateClick()
    try button.simulateClick()
    expect(clicks == 2)
    connection.disconnect()
    connection.disconnect()
    try button.simulateClick()
    expect(clicks == 2)

    var seen: [AnyHashable] = []
    let line = LineEdit()
    line.onTextChanged { seen.append($0) }
    line.onActivated { seen.append("entrée") }
    line.text = "programme"
    expect(seen.isEmpty)
    try line.simulateTyping("été")
    try line.simulateActivation()
    expect(seen == ["été", "entrée"] && line.text == "été")
    seen = []
    let toggle = Switch(), field = NumberField(0...5, step: 0.5), choice = Choice(["a", "b"], kind: .segmented), card = Card(Label("carte"))
    toggle.onToggled { seen.append($0) }
    field.onValueChanged { seen.append($0) }
    choice.onSelectionChanged { seen.append($0 ?? -1) }
    card.onClicked { seen.append("carte") }
    try toggle.simulateToggle(true)
    try field.simulateValue(2.5)
    try choice.simulateSelection(1)
    try card.simulateClick()
    expect(seen == [true, 2.5, 1, "carte"])
}

@MainActor func actions(_ app: Application) throws {
    var seen: [String] = [], pages: [String] = [], picked: [String] = []
    let file = Menu("Fichier")
        .add("file.save", "Enregistrer", icon: "save", shortcut: "Primary+S")
        .addSeparator()
        .add(Menu("Récents").add("recent.1", "notes.txt"))
    let w = Window("Commandes").addAction("add", "Ajouter", icon: "add")
    w.onAction { seen.append($0) }
    w.onPageChanged { pages.append($0) }
    try w.simulateAction("add")
    fails(.invalidArgument) { file.add("x", "X", shortcut: "Primary+Rien") }
    file.enabled("recent.1", false)
    fails(.invalidArgument) { file.enabled("absent", false) }
    w.menuBar(file)
    try w.simulateAction("file.save")
    expect(seen == ["add", "file.save"])
    let one = Label("1")
    w.addPage("one", "Première", icon: "home", one).addPage("two", "Seconde", Label("2"))
    expect(w.currentPage == "one")
    w.currentPage = "two"
    expect(pages == ["one", "two"])
    fails(.invalidArgument) { w.currentPage = "trois" }
    fails(.invalidState) { w.child(one) }
    fails(.invalidState) { one.destroy() }
    let label = Label("menu").contextMenu(file)
    label.onAction { picked.append($0) }
    try label.simulateAction("file.save")
    expect(picked == ["file.save"])
    w.close()
    expect(!one.isAlive)
}

@MainActor func errors(_ app: Application) {
    let label = Label("x")
    fails(.invalidArgument) { label.inlineStyle("}") }
    fails(.alreadyInitialized) { _ = try Application.headless() }
    fails(.internal) { try Application.simulatePanic() }
    // Le mauvais type ne s'écrit pas en Swift : par l'interface C.
    expect(nui_button_set_text(label.handle, "x") == NUI_ERROR_WRONG_TYPE)
    label.text = "encore là"
    expect((app.platform == .headless) != native)
    if native { return }
    expect(app.support(.notifications) == .unsupported)
    fails(.unsupported) { try app.notify("a", "b") }
}

@MainActor func ownership(_ app: Application) {
    let b = Label("b"), kept = Label("gardé"), row = Row()
    let column = Column(Label("a"), row).spacing(4)
    column.insert(b, at: 0)
    expect(column.count == 3)
    fails(.invalidArgument) { row.add(column) }
    // Oublié du programme mais placé, un widget reste ; seul, il disparaît.
    var placedGone = false, lostGone = false
    do {
        let placed = Label("placé"), lost = Label("perdu")
        placed.onDestroyed { placedGone = true }
        lost.onDestroyed { lostGone = true }
        row.add(placed)
    }
    let w = Window("Parent").child(kept)
    w.child(column)
    expect(kept.isAlive)
    w.show()
    let page = Label("1")
    let tabs = Tabs().add(page, "Un").add(Label("2"), "Deux", icon: "document", closable: true)
    let stack = Stack(page)
    expect(tabs.count == 1 && stack.selectedIndex == 0)
    tabs.remove(at: 0)
    expect(tabs.count == 0 && tabs.selectedIndex == nil)
    // Un composant tient ce qui l'entoure, avant même d'être placé.
    let setting = Setting("Son")
    then {
        expect(!placedGone && lostGone)
        row.clear()
        expect(placedGone && setting.isAlive)
        w.destroy()
        expect(!column.isAlive && !b.isAlive && kept.isAlive)
    }
}

@MainActor func callbacks(_ app: Application) throws {
    // Détruire l'objet, puis sa fenêtre, pendant le rappel.
    var seen: [Bool] = []
    let own = Button("x")
    own.onClicked {
        own.destroy()
        seen.append(own.isAlive)
    }
    own.onClicked { seen.append(true) }
    try own.simulateClick()
    expect(seen == [false])
    let w = Window("x"), closer = Button("Fermer")
    closer.onClicked { w.close() }
    w.child(closer)
    try closer.simulateClick()
    expect(!w.isAlive && !closer.isAlive)

    let button = Button("x")
    var once = 0
    var connection: Connection?
    connection = button.onClicked {
        once += 1
        connection?.disconnect()
    }
    try button.simulateClick()
    try button.simulateClick()
    expect(once == 1)

    // Une erreur ne traverse pas la bibliothèque ; un refus et une tâche suivent le même chemin.
    button.onClicked { throw Boom() }
    var errors: [any Error] = []
    app.onError { errors.append($0) }
    try button.simulateClick()
    try Application.attempt { try button.simulateClick() }
    Application.task { throw Boom() }
    Application.task { throw CancellationError() }
    button.icon("icône-inconnue")
    then({ errors.count >= 4 }) {
        expect(errors.count == 4 && errors.filter { $0 is Boom }.count == 3)
        app.onError(nil)
        // Elle arrêterait la boucle du système, qui tourne déjà.
        if native { return }
        booms { try button.simulateClick() }
        Application.post { throw Boom() }
        booms { try app.run() }
        button.icon("icône-inconnue")
        do {
            try app.run()
            expect(false)
        } catch { expect((error as? NativeUIError)?.code == .invalidArgument) }
    }

    // Oublié, un minuteur en marche continue.
    var beats = 0
    var timer: UITimer? = UITimer(every: .milliseconds(1))
    let ticking = timer!.onTimeout { beats += 1 }
    timer!.start()
    timer = nil
    then({ beats >= 2 }) {
        expect(beats >= 2)
        ticking.disconnect()
    }
}

/// Ce qu'écrit un autre thread, lu une fois qu'il a fini.
final class Shared: @unchecked Sendable { var value: Int32 = 0 }

/// Ce que reçoit l'interface d'un autre thread.
@MainActor final class Received {
    var order: [Int] = []
    var woken = false
}

@MainActor func threads(_ app: Application) {
    let label = Label("fil")
    let received = Received()
    let status = Shared(), done = DispatchSemaphore(value: 0)
    nonisolated(unsafe) let handle = label.handle
    Thread.detachNewThread {
        // Swift refuse d'écrire `label.text` ici : par l'interface C.
        status.value = nui_label_set_text(handle, "x")
        for i in 0..<500 { Application.post { received.order.append(i) } }
        done.signal()
    }
    done.wait()
    expect(status.value == NUI_ERROR_WRONG_THREAD && received.order.isEmpty)
    // Un calcul ailleurs, son résultat dans l'interface.
    var finished = false, dispatched = false
    Application.task {
        let result = await Task.detached { Application.isUIThread ? "non" : "calculé" }.value
        try await Task.sleep(for: .milliseconds(1))
        expect(Application.isUIThread)
        label.text = result
        finished = true
    }
    DispatchQueue.main.async { dispatched = true }
    then({ finished && dispatched && received.order.count >= 500 }) {
        expect(received.order == Array(0..<500))
        expect(finished && dispatched && label.text == "calculé")
        // Un appel réveille une boucle endormie.
        Thread.detachNewThread {
            Application.post {
                received.woken = true
                if !native { app.quit() }
            }
        }
        if !native { try app.run() }
        then({ received.woken }) { expect(received.woken) }
    }
}

@MainActor func services(_ app: Application) throws {
    // Personne ne répondrait à un vrai dialogue.
    if native { return }
    var got: [AnyHashable?] = []
    let files = ["/tmp/a.png", "/tmp/é.jpg"]
    Application.task {
        got.append(try await Dialogs.showMessage(
            nil, .warning, "Supprimer ?", buttons: [DialogButton("Supprimer", .destructive), DialogButton("Annuler", .cancel)]))
        got.append(try await Dialogs.promptText(nil, "Nom", initialText: "a.txt", accept: "Créer", cancel: "Annuler"))
        got.append(try await Dialogs.promptText(nil, "Nom", accept: "Créer", cancel: "Annuler"))
        got.append(try await Dialogs.chooseFiles(nil, .openMany, "Ouvrir", directory: "/tmp", filters: [FileFilter("Images", ["png", "jpg"])]))
        try app.setClipboardText("copié")
        got.append(try await app.clipboardText())
        do {
            _ = try await Dialogs.showMessage(nil, .info, "a\0b")
        } catch { got.append((error as? NativeUIError)?.code) }
        do {
            _ = try await Dialogs.showMessage(nil, .info, "x", buttons: [])
        } catch { got.append((error as? NativeUIError)?.code) }
    }
    try settle(app)
    try Application.answerDialog(0)
    try settle(app) { got.count == 1 }
    try Application.answerDialog(0, text: "b.txt")
    try settle(app) { got.count == 2 }
    try Application.answerDialog(1)
    try settle(app) { got.count == 3 }
    try Application.answerFiles(files)
    try settle(app) { got.count == 7 }
    let refused = NativeUIError.Code.invalidArgument
    expect(got == [0, "b.txt", nil, files, "copié", refused, refused])
    var dark = false
    app.onAppearanceChanged { dark = $0 }
    app.colorScheme(.dark)
    try settle(app) { dark }
    expect(dark && app.isDark)
    app.colorScheme(.system)
}

@MainActor func dialogWindows(_ app: Application) {
    var seen: [String] = []
    let w = Window("Dialogues")
    w.show()
    let d = Dialog(w, "Réglages", Label("contenu")).addButton("ok", "Valider", .default)
    d.onAction { seen.append($0) }
    d.onClosed { seen.append("fermé") }
    d.show()
    then {
        try d.simulateAction("ok")
        try d.simulateClose()
        expect(seen == ["ok", "fermé"] && d.isAlive)
        d.show()
        try d.simulateClose()
        then {
            expect(seen.count == 3)
            w.close()
        }
    }
}

/// Un widget écrit par le programme, dessiné.
final class Gauge: Canvas {
    var value: Int { didSet { update() } }

    init(_ value: Int) {
        self.value = value
        super.init()
        onKeyPressed { [unowned self] in self.value += ["Right": 1, "Left": -1][$0] ?? 0 }
        onPointerDown { [unowned self] in self.value = Int($0.x * 10 / Double(size.width)) }
    }

    override func measure(width: Int) -> (width: Int, height: Int)? { (100, 20) }

    override func paint(_ drawing: Drawing, width: Int, height: Int) {
        let (w, h) = (Double(width), Double(height))
        drawing.rect(0, 0, w, h).paint(fill: Color(red: 224, green: 224, blue: 224))
        drawing.rect(0, 0, w * Double(value) / 10, h).paint(fill: Color(red: 53, green: 132, blue: 228))
        drawing.text(w / 2, h / 2, "\(value * 10) %", size: 12, color: Color(red: 0, green: 0, blue: 0), bold: true, horizontal: .center)
    }
}

final class Refused: Canvas {
    override func paint(_ drawing: Drawing, width: Int, height: Int) throws {
        fails(.invalidState) { drawing.lineTo(1, 1) }
        fails(.invalidState) { drawing.popClip() }
        fails(.invalidArgument) { drawing.circle(0, 0, radius: -1) }
        fails(.invalidArgument) { drawing.moveTo(.nan, 0) }
        drawing.moveTo(0, 0).lineTo(3, 4).paint(fill: Color(red: 1, green: 2, blue: 3), stroke: Color(red: 4, green: 5, blue: 6), strokeWidth: 2)
        if width == 11 { throw Boom() }
    }
}

/// Un composant fait d'autres widgets.
final class Setting: Component {
    let toggle = Switch()

    init(_ title: String) { super.init(Row(Label(title), toggle)) }
}

@MainActor func components(_ app: Application) throws {
    let w = Window("Jauge")
    weak var kept: Gauge?
    do {
        let gauge = Gauge(4)
        kept = gauge
        try gauge.simulateResize(100, 20)
        expect(try gauge.drawingDescription() == """
            path M 0 0 L 100 0 L 100 20 L 0 20 Z fill #e0e0e0ff
            path M 0 0 L 40 0 L 40 20 L 0 20 Z fill #3584e4ff
            text 50 10 "40 %" 12 Bold #000000ff Center Middle

            """)
        try gauge.simulateKey("Right")
        expect(gauge.value == 5)
        var seen: [PointerEvent] = []
        gauge.onPointerMoved { seen.append($0) }
        gauge.onPointerUp { seen.append($0) }
        try gauge.simulatePointerDown(75, 10)
        try gauge.simulatePointerMove(80, 11)
        try gauge.simulatePointerUp(80, 11)
        expect(gauge.value == 7 && seen == [PointerEvent(x: 80, y: 11, button: .none, clicks: 0), PointerEvent(x: 80, y: 11, button: .primary, clicks: 1)])
        let setting = Setting("Son")
        var changes: [Bool] = []
        setting.toggle.onToggled { changes.append($0) }
        try setting.toggle.simulateToggle(true)
        expect(changes == [true])
        w.child(Column(gauge, setting))
        w.show()
    }
    let refused = Refused()
    try refused.simulateResize(10, 10)
    expect(try refused.drawingDescription() == "path M 0 0 L 3 4 fill #010203ff stroke #040506ff 2\n")
    if !native { booms { try refused.simulateResize(11, 10) } }
    refused.destroy()
    then {
        // Placée, le programme peut l'oublier : elle continue.
        expect(try kept?.drawingDescription().contains("\"70 %\"") == true && kept!.size.width >= 100)
        w.close()
        then { expect(kept == nil) }
    }
}

let scenarios: [(name: String, run: @MainActor (Application) throws -> Void)] = [
    ("fenetres", windows), ("fermeture", closing), ("widgets", widgets), ("evenements", events), ("commandes", actions),
    ("erreurs", errors), ("propriete", ownership), ("rappels", callbacks), ("threads", threads), ("services", services),
    ("dialogues", dialogWindows), ("composants", components),
]

@MainActor func report() { print((failures == before ? "ok " : "ÉCHEC ") + scenario) }

@MainActor func tryOut(_ body: () throws -> Void) {
    do { try body() } catch {
        failures += 1
        print("  ÉCHEC \(scenario) : \(error)")
    }
}

/// Une étape ; faux quand il n'y en a plus.
@MainActor func step(_ app: Application, _ position: inout Int) -> Bool {
    if let first = next.first {
        if first.ready() {
            next.removeFirst()
            tryOut(first.run)
        }
        return true
    }
    if position > 0 { report() }
    if position == scenarios.count { return false }
    let current = scenarios[position]
    position += 1
    scenario = current.name
    before = failures
    tryOut { try current.run(app) }
    return true
}

@MainActor func conformance() throws {
    scenario = "sans-application"
    beforeApplication()
    report()
    for _ in 0..<(native ? 1 : 2) {
        let app = native ? try Application(id: "ax.ibr.nativeui.conformite") : try Application.headless()
        app.quitOnLastWindow(false)
        let survivor = Label("survivant")
        var position = 0, late = 0
        let cancelled = Shared(), ended = DispatchSemaphore(value: 0)
        if native {
            var closed: (@MainActor () -> Void)?
            let timer = UITimer(every: .milliseconds(100))
            timer.onTimeout {
                if step(app, &position) { return }
                timer.stop()
                closed = lastWindow(app)
            }
            timer.start()
            try app.run()
            expect(closed != nil)
            closed?()
            fails(.invalidState) { try app.run() }
        } else {
            while step(app, &position) { try settle(app) }
            // Une réponse et un appel en attente à l'arrêt n'ont pas lieu.
            Task.detached {
                do { _ = try await Dialogs.showMessage(nil, .info, "x") } catch is CancellationError { cancelled.value = 1 } catch {}
                ended.signal()
            }
            try settle(app)
            let timer = UITimer(every: .milliseconds(1))
            timer.onTimeout { late += 1 }
            timer.start()
        }
        scenario = "arret"
        before = failures
        Application.post { late += 1 }
        app.destroy()
        app.destroy()
        expect(late == 0 && !survivor.isAlive && !Application.isUIThread && Application.current == nil)
        if !native { expect(ended.wait(timeout: .now() + 5) == .success && cancelled.value == 1) }
        expect(nui_label_set_text(survivor.handle, "x") == NUI_ERROR_NOT_INITIALIZED)
        survivor.destroy()
        report()
    }
}

// Bloqué : le dire, et finir.
DispatchQueue.global().asyncAfter(deadline: .now() + 90) {
    print("  BLOQUÉ")
    exit(3)
}
tryOut(conformance)
print(failures > 0 ? "\(failures) vérification(s) en échec" : "Conforme.")
exit(failures > 0 ? 1 : 0)
