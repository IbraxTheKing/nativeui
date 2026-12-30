/**
 * Les constructeurs de Java, avec un bloc pour régler l'objet :
 *
 * ```kotlin
 * Column(
 *     Label("Nom"),
 *     Button("Ajouter") { onClicked { add() } },
 * ) { spacing = 12 }
 * ```
 */
package ax.ibr.nativeui.kotlin

import ax.ibr.nativeui.*

/** Dans un bloc, seul l'objet le plus proche se règle sans le nommer. */
@DslMarker
@Target(AnnotationTarget.TYPE)
public annotation class NativeUIDsl

/**
 * Crée l'application, affiche ce que prépare [content], tourne jusqu'à la dernière fenêtre
 * et ferme. Une erreur sortie d'un rappel ressort d'ici.
 */
public fun application(id: String, content: Application.() -> Unit) {
    Application(id).use { app ->
        app.content()
        app.run()
    }
}

public fun Label(text: String, init: (@NativeUIDsl Label).() -> Unit): Label = Label(text).apply(init)
public fun Button(text: String, init: (@NativeUIDsl Button).() -> Unit): Button = Button(text).apply(init)
public fun CheckBox(text: String, init: (@NativeUIDsl CheckBox).() -> Unit): CheckBox = CheckBox(text).apply(init)
public fun Switch(init: (@NativeUIDsl Switch).() -> Unit): Switch = Switch().apply(init)
public fun LineEdit(init: (@NativeUIDsl LineEdit).() -> Unit): LineEdit = LineEdit().apply(init)
public fun LineEdit(kind: LineEditKind, init: (@NativeUIDsl LineEdit).() -> Unit): LineEdit = LineEdit(kind).apply(init)
public fun TextEdit(init: (@NativeUIDsl TextEdit).() -> Unit): TextEdit = TextEdit().apply(init)
public fun NumberField(minimum: Double, maximum: Double, step: Double, init: (@NativeUIDsl NumberField).() -> Unit): NumberField = NumberField(minimum, maximum, step).apply(init)
public fun Slider(minimum: Double, maximum: Double, step: Double, init: (@NativeUIDsl Slider).() -> Unit): Slider = Slider(minimum, maximum, step).apply(init)
public fun ProgressBar(init: (@NativeUIDsl ProgressBar).() -> Unit): ProgressBar = ProgressBar().apply(init)
public fun Spinner(init: (@NativeUIDsl Spinner).() -> Unit): Spinner = Spinner().apply(init)
public fun DatePicker(init: (@NativeUIDsl DatePicker).() -> Unit): DatePicker = DatePicker().apply(init)
public fun Image(init: (@NativeUIDsl Image).() -> Unit): Image = Image().apply(init)
public fun Icon(name: String, init: (@NativeUIDsl Icon).() -> Unit): Icon = Icon(name).apply(init)
public fun Icon(name: String, size: Int, init: (@NativeUIDsl Icon).() -> Unit): Icon = Icon(name, size).apply(init)
public fun Badge(text: String, tone: Tone, init: (@NativeUIDsl Badge).() -> Unit): Badge = Badge(text, tone).apply(init)
public fun InfoBar(title: String, message: String, tone: Tone, init: (@NativeUIDsl InfoBar).() -> Unit): InfoBar = InfoBar(title, message, tone).apply(init)
public fun Choice(vararg items: String, init: (@NativeUIDsl Choice).() -> Unit): Choice = Choice(*items).apply(init)
public fun Choice(kind: ChoiceKind, vararg items: String, init: (@NativeUIDsl Choice).() -> Unit): Choice = Choice(kind, *items).apply(init)
public fun ListView(vararg titles: String, init: (@NativeUIDsl ListView).() -> Unit): ListView = ListView(*titles).apply(init)
public fun Column(vararg children: Widget, init: (@NativeUIDsl Column).() -> Unit): Column = Column(*children).apply(init)
public fun Row(vararg children: Widget, init: (@NativeUIDsl Row).() -> Unit): Row = Row(*children).apply(init)
public fun Overlay(vararg children: Widget, init: (@NativeUIDsl Overlay).() -> Unit): Overlay = Overlay(*children).apply(init)
public fun Flow(itemWidth: Int, vararg children: Widget, init: (@NativeUIDsl Flow).() -> Unit): Flow = Flow(itemWidth, *children).apply(init)
public fun Grid(init: (@NativeUIDsl Grid).() -> Unit): Grid = Grid().apply(init)
public fun Stack(vararg pages: Widget, init: (@NativeUIDsl Stack).() -> Unit): Stack = Stack(*pages).apply(init)
public fun Tabs(init: (@NativeUIDsl Tabs).() -> Unit): Tabs = Tabs().apply(init)
public fun Card(child: Widget, init: (@NativeUIDsl Card).() -> Unit): Card = Card(child).apply(init)
public fun Expander(title: String, child: Widget, init: (@NativeUIDsl Expander).() -> Unit): Expander = Expander(title, child).apply(init)
public fun ScrollArea(child: Widget, init: (@NativeUIDsl ScrollArea).() -> Unit): ScrollArea = ScrollArea(child).apply(init)
public fun Splitter(orientation: Orientation, start: Widget, end: Widget, init: (@NativeUIDsl Splitter).() -> Unit): Splitter = Splitter(orientation, start, end).apply(init)
public fun Popover(anchor: Widget, child: Widget, init: (@NativeUIDsl Popover).() -> Unit): Popover = Popover(anchor, child).apply(init)
public fun Dialog(owner: Widget, title: String, child: Widget, init: (@NativeUIDsl Dialog).() -> Unit): Dialog = Dialog(owner, title, child).apply(init)
public fun Window(title: String, init: (@NativeUIDsl Window).() -> Unit): Window = Window(title).apply(init)
public fun Menu(title: String, init: (@NativeUIDsl Menu).() -> Unit): Menu = Menu(title).apply(init)

/** Une commande de menu ; `shortcut` s'écrit comme `Primary+S`. */
public fun Menu.item(id: String, title: String, icon: String? = null, shortcut: String? = null): Menu = addItem(id, title, icon, shortcut)

public fun Menu.separator(): Menu = addSeparator()

public fun Menu.submenu(title: String, init: (@NativeUIDsl Menu).() -> Unit): Menu = addSubmenu(Menu(title, init))

public fun ListView.add(title: String, subtitle: String? = null, icon: String? = null): Unit = add(ListItem(title, subtitle, icon))
