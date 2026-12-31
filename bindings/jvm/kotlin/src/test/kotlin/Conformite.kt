import java.lang.ref.WeakReference
import java.nio.file.Path
import java.time.LocalDate
import kotlin.concurrent.thread
import kotlin.system.exitProcess
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.yield
import ax.ibr.nativeui.*
import ax.ibr.nativeui.HeadlessApplication.*
import ax.ibr.nativeui.kotlin.*
import ax.ibr.nativeui.kotlin.coroutines.*

// Conformité de la liaison Kotlin : les scénarios de docs/ffi/conformite.md. Sans
// argument, sans affichage ; avec « natif », sur l'interface réelle du système.

var nativeUi = false
var failures = 0
var before = 0
var scenario = ""

/** La suite d'un scénario, une fois que la boucle a tourné un instant. */
val next = ArrayDeque<Pair<() -> Boolean, () -> Unit>>()

/** Attend aussi `ready`, dix secondes au plus : une machine chargée peut être lente. */
fun then(ready: () -> Boolean = { true }, f: () -> Unit) {
    val limit = System.nanoTime() + 10_000_000_000
    next.add({ ready() || System.nanoTime() - limit > 0 } to f)
}

fun failure(why: String) {
    failures++
    val line = Throwable().stackTrace.first { it.methodName !in setOf("failure", "check") }.lineNumber
    println("  ÉCHEC $scenario:$line $why")
}

fun check(ok: Boolean) {
    if (!ok) failure("")
}

inline fun <reified E : Throwable> fails(action: () -> Unit) {
    val got = runCatching(action).exceptionOrNull()
    if (got !is E || got.message.isNullOrEmpty()) failure(": ${E::class.simpleName} attendue, reçu : $got")
}

/**
 * Laisse tourner la boucle un instant, et jusqu'à `ready`, dix secondes au plus. Sans affichage
 * seulement : celle du système ne tourne qu'une fois.
 */
fun settle(app: Application, ready: () -> Boolean = { true }) {
    val limit = System.nanoTime() + 10_000_000_000
    Timer(50) { if (ready() || System.nanoTime() - limit > 0) app.quit() }.use {
        it.start()
        app.run()
    }
}

/** Vrai si l'objet part au ramasse-miettes. */
fun collected(reference: WeakReference<*>): Boolean {
    repeat(50) {
        if (reference.get() == null) return true
        System.gc()
        Thread.sleep(10)
    }
    return false
}

fun beforeApplication() {
    check(Application.version().length >= 5)
    check(!Application.isUiThread())
    fails<InvalidStateException> { Label("x") }
    check(!Application.post { check(false) })
}

fun windows() {
    var gone = 0
    var childGone = 0
    val label = Label("contenu") { onDestroyed { childGone++ } }
    val w = Window("Fenêtre") {
        onDestroyed { gone++ }
        resize(480, 320)
        child = label
        show()
    }
    fails<InvalidArgumentException> { w.resize(0, 320) }
    then {
        check(w.isAlive)
        w.close()
        w.close()
        check(gone == 1 && childGone == 1)
        fails<DestroyedException> { w.title = "x" }
        fails<DestroyedException> { label.text = "x" }
    }
    var used: Window? = null
    Window("use").use { used = it }
    check(used?.isAlive == false)
}

fun closing(app: Application) {
    var asked = 0
    val w = Window("Fermeture") {
        onCloseRequested { asked++ }
        confirmClose = true
    }
    closeByUser(w)
    check(asked == 1 && w.isAlive)
    w.confirmClose = false
    closeByUser(w)
    check(asked == 2 && !w.isAlive)
    // Avec le système, c'est ainsi que finit le programme : voir `main`.
    if (nativeUi) return
    val closed = lastWindow(app)
    app.run()
    closed()
}

/** La dernière fenêtre fermée arrête la boucle. Rend ce qui le vérifie ensuite. */
fun lastWindow(app: Application): () -> Unit {
    app.quitOnLastWindow = true
    val last = Window("Dernière") { show() }
    val t = Timer(20) { last.close() }
    t.start()
    return {
        check(!last.isAlive)
        t.stop()
        app.quitOnLastWindow = false
    }
}

fun widgets(app: Application) {
    val label = Label("a") {
        style = TextStyle.TITLE
        margins = 4
        tooltip = "aide"
        text = "héhé 🎉"
    }
    check(label.text == "héhé 🎉")
    fails<InvalidArgumentException> { label.text = "a\u0000b" }
    check(label.text == "héhé 🎉")
    val button = Button("Enregistrer") {
        icon = "save"
        style = ButtonStyle.ACCENT
    }
    fails<InvalidArgumentException> { button.icon = "icône-inconnue" }

    val line = LineEdit { text = "abc" }
    val text = TextEdit(true)
    text.text = "a\nb"
    check(line.text == "abc" && text.text == "a\nb")
    val box = CheckBox("Option", true)
    check(box.isChecked)
    box.isChecked = false
    check(!box.isChecked)
    val slider = Slider(0.0, 10.0, 1.0) { value = 4.0 }
    check(slider.value == 4.0)
    fails<InvalidArgumentException> { Slider(10.0, 0.0, 1.0) }

    val choice = Choice("un", "deux", "trois")
    check(choice.selectedIndex == null)
    choice.selectedIndex = 2
    check(choice.selectedIndex == 2)
    fails<InvalidArgumentException> { choice.selectedIndex = 3 }
    choice.items = listOf("seul")

    val list = ListView("un", "deux", "trois") {
        insert(1, ListItem("un et demi", "sous-titre", "folder"))
        add("quatre", icon = "save")
        remove(0)
    }
    check(list.size == 4)
    fails<InvalidArgumentException> { list.remove(2, 5) }
    list.selectedIndex = 2
    check(list.selectedIndex == 2)
    list.selectedIndex = null
    check(list.selectedIndex == null)
    list.clear()
    check(list.size == 0)

    val leap = LocalDate.of(2028, 2, 29)
    val date = DatePicker { date = leap }
    check(date.date == leap)
    date.date = null
    check(date.date == null)

    Image { setRgba(2, 1, byteArrayOf(-1, 0, 0, -1, 0, -1, 0, -1)) }
    fails<InvalidArgumentException> { Image().setRgba(2, 2, ByteArray(3)) }
    label.foreground = Color(200, 0, 0)
    label.foreground = null
    label.setAlign(Align.CENTER, Align.START)
    label.inlineStyle = "margin: 4"
    fails<InvalidArgumentException> { label.inlineStyle = "margin 4 {" }
    label.accessibleName = "Titre"
    app.setStyleSheet("essai", "label { margin: 2; }")
    app.removeStyleSheet("essai")
}

fun events() {
    val seen = mutableListOf<Any?>()
    var clicks = 0
    val button = Button("Clic") { onClicked { clicks++ } }
    click(button)
    click(button)
    check(clicks == 2)
    val line = LineEdit {
        onTextChanged { seen += it }
        onActivated { seen += "entrée" }
        text = "programme"
    }
    check(seen.isEmpty())
    type(line, "été")
    activate(line)
    check(seen == listOf<Any?>("été", "entrée") && line.text == "été")
    seen.clear()
    toggle(Switch { onToggled { seen += it } }, true)
    setValue(NumberField(0.0, 5.0, 0.5) { onValueChanged { seen += it } }, 2.5)
    select(Choice(ChoiceKind.SEGMENTED, "a", "b") { onSelectionChanged { seen += it } }, 1)
    click(Card(Label("carte")) { onClicked { seen += "carte" } })
    check(seen == listOf<Any?>(true, 2.5, 1, "carte"))
}

fun actions() {
    val seen = mutableListOf<String>()
    val pages = mutableListOf<String>()
    val picked = mutableListOf<String>()
    val one = Label("1")
    val file = Menu("Fichier") {
        item("file.save", "Enregistrer", icon = "save", shortcut = "Primary+S")
        separator()
        submenu("Récents") { item("recent.1", "notes.txt") }
    }
    val w = Window("Commandes") {
        onAction { seen += it }
        onPageChanged { pages += it }
        addAction("add", "Ajouter", "add")
        menuBar = listOf(file)
    }
    action(w, "add")
    fails<InvalidArgumentException> { file.item("x", "X", shortcut = "Primary+Rien") }
    file.setEnabled("recent.1", false)
    fails<InvalidArgumentException> { file.setEnabled("absent", false) }
    action(w, "file.save")
    check(seen == listOf("add", "file.save"))
    w.addPage("one", "Première", one, "home")
    w.addPage("two", "Seconde", Label("2"))
    check(w.currentPage == "one")
    w.currentPage = "two"
    check(pages == listOf("one", "two"))
    fails<InvalidArgumentException> { w.currentPage = "trois" }
    fails<InvalidStateException> { w.child = one }
    fails<InvalidStateException> { one.destroy() }
    val label = Label("menu") {
        contextMenu = file
        onAction { picked += it }
    }
    action(label, "file.save")
    check(picked == listOf("file.save"))
    w.close()
    check(!one.isAlive)
}

fun errors(app: Application) {
    val label = Label("x")
    try {
        label.inlineStyle = "}"
        check(false)
    } catch (e: NativeUIException) {
        check(e.code == 2 && e.message.orEmpty().length > 5)
    }
    fails<InvalidStateException> { HeadlessApplication() }
    fails<NativeUIException> { panic() }
    label.text = "encore là"
    check((app.platform == Platform.HEADLESS) != nativeUi)
    if (!nativeUi) {
        check(app.support(Capability.NOTIFICATIONS) == Support.UNSUPPORTED)
        fails<UnsupportedException> { app.notify("a", "b") }
    }
}

fun ownership() {
    val b = Label("b")
    val kept = Label("gardé")
    val row = Row()
    val column = Column(Label("a"), row) { spacing = 4 }
    column.insert(0, b)
    check(column.size == 3)
    fails<InvalidArgumentException> { row.add(column) }
    // Oublié de Kotlin mais placé, un widget reste ; retiré, il disparaît.
    var placedGone = false
    var lostGone = false
    val placed = forgotten(row) { placedGone = true }
    val lost = forgotten(null) { lostGone = true }
    check(collected(placed) && collected(lost))
    val w = Window("Parent") { child = kept }
    w.child = column
    check(kept.isAlive)
    w.show()
    val page = Label("1")
    val tabs = Tabs {
        add(page, "Un")
        add(Label("2"), "Deux", "document", true)
    }
    val stack = Stack(page)
    check(tabs.size == 1 && stack.current == 0)
    tabs.remove(0)
    check(tabs.size == 0 && tabs.selectedIndex == null)
    then {
        // Le ramasse-miettes a rendu les deux entre-temps.
        check(!placedGone && lostGone)
        row.clear()
        check(placedGone)
        w.destroy()
        check(!column.isAlive && !b.isAlive && kept.isAlive)
    }
}

fun forgotten(parent: Row?, gone: () -> Unit): WeakReference<Label> {
    val label = Label("oublié") { onDestroyed { gone() } }
    parent?.add(label)
    return WeakReference(label)
}

fun callbacks(app: Application) {
    // Détruire l'objet, puis sa fenêtre, pendant le rappel.
    val seen = mutableListOf<Any>()
    val self = Button("x") {
        onClicked {
            destroy()
            seen += isAlive
        }
        onClicked { seen += "jamais" }
    }
    click(self)
    check(seen == listOf<Any>(false))
    val w = Window("x")
    val closer = Button("Fermer") { onClicked { w.close() } }
    w.child = closer
    click(closer)
    check(!w.isAlive && !closer.isAlive)

    val button = Button("x")
    var once = 0
    lateinit var c: Connection
    c = button.onClicked {
        once++
        c.disconnect()
    }
    click(button)
    click(button)
    c.disconnect()
    check(once == 1)
    button.onClicked { once++ }.use { click(button) }
    click(button)
    check(once == 2)

    // Une exception ne traverse pas la bibliothèque.
    button.onClicked { throw ArithmeticException("dans un rappel") }
    val errors = mutableListOf<Throwable>()
    app.setOnError { errors += it }
    click(button)
    // L'erreur d'une coroutine suit le même chemin.
    val scope = app.uiScope()
    scope.launch { throw ArithmeticException("dans une coroutine") }
    check(scope.isActive)
    then {
        check(errors.size == 2 && errors.all { it is ArithmeticException })
        app.setOnError(null)
        // Elle arrêterait la boucle du système, qui tourne déjà.
        if (!nativeUi) {
            fails<ArithmeticException> { click(button) }
            Application.post { throw ArithmeticException("dans la boucle") }
            fails<ArithmeticException> { app.run() }
        }
    }

    // Oublié, un minuteur en marche continue.
    var beats = 0
    var t: Timer? = Timer(1) { beats++ }
    t?.start()
    then({ beats >= 2 }) {
        check(beats >= 2)
        t?.stop()
        t = null
    }
}

fun threads(app: Application) {
    val label = Label("fil")
    val order = mutableListOf<Int>()
    var refused = false
    thread {
        refused = runCatching { label.text = "x" }.exceptionOrNull() is UiThreadException
        for (i in 0 until 500) Application.post { order += i }
    }.join()
    check(refused && order.isEmpty())
    // Un calcul ailleurs, son résultat dans l'interface.
    val scope = app.uiScope()
    val steps = mutableListOf<String>()
    scope.launch {
        steps += "avant"
        val result = withContext(Dispatchers.Default) { if (Application.isUiThread()) "non" else "calculé" }
        delay(1)
        withContext(Dispatchers.NativeUI.immediate) { label.text = result }
        steps += if (Application.isUiThread()) "après" else "ailleurs"
    }
    // Commencée tout de suite. Une machine lente la finit parfois aussi : une attente déjà échue ne suspend pas.
    check(steps.firstOrNull() == "avant")
    then({ order.size >= 500 && steps.size >= 2 }) {
        check(order == (0 until 500).toList())
        check(steps == listOf("avant", "après") && label.text == "calculé")
        // Un post réveille une boucle endormie.
        var woken = false
        thread {
            Application.post {
                woken = true
                if (!nativeUi) app.quit()
            }
        }
        if (!nativeUi) app.run()
        then({ woken }) { check(woken) }
    }
}

fun services(app: Application) {
    // Personne ne répondrait à un vrai dialogue.
    if (nativeUi) return
    val got = mutableListOf<Any?>()
    val scope = app.uiScope()
    val answers = listOf(Dialogs.Answer("Supprimer", ButtonRole.DESTRUCTIVE), Dialogs.Answer("Annuler", ButtonRole.CANCEL))
    val files = listOf(Path.of("/tmp/a.png"), Path.of("/tmp/é.jpg"))
    val asking = scope.launch {
        got += showMessage(null, DialogKind.WARNING, "Supprimer ?", null, answers)
        got += promptText(null, "Nom", "Créer", "Annuler", initialText = "a.txt")
        got += promptText(null, "Nom", "Créer", "Annuler")
        got.add(chooseFiles(null, FileDialogMode.OPEN_MANY, "Ouvrir", Path.of("/tmp"), filters = mapOf("Images" to "png;jpg")))
        try {
            showMessage(null, DialogKind.INFO, "x", null, emptyList())
        } catch (e: InvalidArgumentException) {
            got += "refusé"
        }
        app.clipboardText = "copié"
        got += app.readClipboardText()
    }
    // L'utilisateur, pendant que la boucle tourne.
    scope.launch {
        check(got.isEmpty())
        // La question suivante s'affiche quand cette coroutine-ci rend la main.
        for (answer in listOf({ answerDialog(0, null) }, { answerDialog(0, "b.txt") }, { answerDialog(1, null) }, { answerFiles(files) })) {
            answer()
            yield()
        }
        asking.join()
        check(got == listOf(0, "b.txt", null, files, "refusé", "copié"))
        // Une réponse arrivée après l'annulation ne sert plus.
        val late = launch { got += promptText(null, "Nom", "Créer", "Annuler") }
        late.cancelAndJoin()
        answerDialog(0, "tard")
        yield()
        check(got.size == 6)
        got += "fini"
    }
    settle(app) { got.lastOrNull() == "fini" }
    check(got.last() == "fini" && !scope.isActive)
    app.onAppearanceChanged { got += it }.use {
        app.colorScheme = ColorScheme.DARK
        settle(app)
        check(got.last() == true && app.isDark)
    }
    app.colorScheme = ColorScheme.SYSTEM
}

fun dialogs() {
    val seen = mutableListOf<String>()
    val w = Window("Dialogues") { show() }
    val d = Dialog(w, "Réglages", Label("contenu")) {
        onAction { seen += it }
        onClosed { seen += "fermé" }
        addButton("ok", "Valider", ButtonRole.DEFAULT)
        show()
    }
    then {
        action(d, "ok")
        closeByUser(d)
        check(seen == listOf("ok", "fermé") && d.isAlive)
        d.show()
        closeByUser(d)
        then {
            check(seen.size == 3)
            w.close()
        }
    }
}

/** Un widget écrit par le programme, dessiné. */
class Gauge(value: Int) : Canvas() {
    var value = value
        set(v) {
            field = v
            update()
        }

    init {
        onKeyPressed { if (it == "Right") this.value++ else if (it == "Left") this.value-- }
        onPointerDown { this.value = (it.x * 10 / size.width).toInt() }
        update()
    }

    override fun measure(width: Int) = Size(100, 20)

    override fun paint(drawing: Drawing, width: Int, height: Int) {
        drawing.rect(0.0, 0.0, width.toDouble(), height.toDouble(), 0.0).paint(Color(224, 224, 224))
        drawing.rect(0.0, 0.0, width * value / 10.0, height.toDouble(), 0.0).paint(Color(53, 132, 228))
        drawing.text(width / 2.0, height / 2.0, "${value * 10} %", 12.0, true, Color(0, 0, 0), Align.CENTER, Align.CENTER)
    }
}

/** Un composant fait d'autres widgets. */
class Setting private constructor(label: Label, val toggle: Switch) : Component(Row(label, toggle)) {
    constructor(title: String) : this(Label(title), Switch())
}

fun components() {
    val gauge = Gauge(4)
    resize(gauge, 100, 20)
    check(
        drawing(gauge) == """
            path M 0 0 L 100 0 L 100 20 L 0 20 Z fill #e0e0e0ff
            path M 0 0 L 40 0 L 40 20 L 0 20 Z fill #3584e4ff
            text 50 10 "40 %" 12 Bold #000000ff Center Middle

        """.trimIndent(),
    )
    key(gauge, "Right")
    check(gauge.value == 5)
    pointerDown(gauge, 75.0, 10.0)
    check(gauge.value == 7)
    val setting = Setting("Son")
    val w = Window("Jauge") {
        child = Column {
            add(gauge)
            add(setting)
        }
        show()
    }
    then {
        check("\"70 %\"" in drawing(gauge) && (!nativeUi || gauge.size.width >= 100))
        w.close()
        check(!gauge.isAlive && !setting.isAlive)
    }
}

val scenarios: Map<String, (Application) -> Unit> = linkedMapOf(
    "fenetres" to { _ -> windows() },
    "fermeture" to ::closing,
    "widgets" to ::widgets,
    "evenements" to { _ -> events() },
    "commandes" to { _ -> actions() },
    "erreurs" to ::errors,
    "propriete" to { _ -> ownership() },
    "rappels" to ::callbacks,
    "threads" to ::threads,
    "services" to ::services,
    "dialogues" to { _ -> dialogs() },
    "composants" to { _ -> components() },
)

fun report() = println((if (failures == before) "ok " else "ÉCHEC ") + scenario)

fun attempt(action: () -> Unit) {
    runCatching(action).onFailure {
        failures++
        println(it.stackTraceToString())
    }
}

/** Une étape ; faux quand il n'y en a plus. */
fun step(app: Application, names: ArrayDeque<String>): Boolean {
    next.firstOrNull()?.let { (ready, f) ->
        if (ready()) {
            next.removeFirst()
            attempt(f)
        }
        return true
    }
    if (names.size < scenarios.size) report()
    scenario = names.removeFirstOrNull() ?: return false
    before = failures
    attempt { scenarios.getValue(scenario)(app) }
    return true
}

fun main(args: Array<String>) {
    nativeUi = args.firstOrNull() == "natif"
    System.setOut(java.io.PrintStream(java.io.FileOutputStream(java.io.FileDescriptor.out), true, "UTF-8"))
    // Bloqué : dire où, et finir.
    thread(isDaemon = true) {
        Thread.sleep(90_000)
        Thread.getAllStackTraces().forEach { (t, s) -> println("$t ${s.contentToString()}") }
        Runtime.getRuntime().halt(3)
    }

    scenario = "sans-application"
    beforeApplication()
    report()
    repeat(if (nativeUi) 1 else 2) {
        val app = if (nativeUi) Application("ax.ibr.nativeui.conformite") else HeadlessApplication()
        app.quitOnLastWindow = false
        val survivor = Label("survivant")
        val names = ArrayDeque(scenarios.keys)
        var late = 0
        var cleaned = false
        app.uiScope().launch {
            try {
                awaitCancellation()
            } finally {
                cleaned = survivor.isAlive
            }
        }
        if (nativeUi) {
            var closed: (() -> Unit)? = null
            val t = Timer(100)
            t.onTimeout {
                if (!step(app, names)) {
                    t.stop()
                    closed = lastWindow(app)
                }
            }
            t.start()
            app.run()
            check(closed != null)
            closed?.invoke()
            fails<InvalidStateException> { app.run() }
        } else {
            // Les coroutines de `uiScope` s'annulent quand la boucle s'arrête : pas avant la suite.
            while (step(app, names)) settle(app) { next.firstOrNull()?.first?.invoke() ?: true }
            Dialogs.showMessage(null, DialogKind.INFO, "x", null, listOf(Dialogs.Answer("OK", ButtonRole.DEFAULT))) { late++ }
            Timer(1) { late++ }.start()
        }
        scenario = "arret"
        before = failures
        Application.post { late++ }
        app.close()
        app.close()
        check(late == 0 && !survivor.isAlive && !Application.isUiThread())
        check(cleaned)
        fails<InvalidStateException> { survivor.text = "x" }
        report()
    }
    println(if (failures > 0) "$failures vérification(s) en échec" else "Conforme.")
    exitProcess(if (failures > 0) 1 else 0)
}
