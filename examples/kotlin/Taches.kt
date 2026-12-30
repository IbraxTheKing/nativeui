import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import ax.ibr.nativeui.*
import ax.ibr.nativeui.kotlin.*
import ax.ibr.nativeui.kotlin.coroutines.*

/** Une application complète : des pages, une liste, un dialogue, une commande, et un calcul dans un autre thread. */
class Taches(private val scope: CoroutineScope) {
    private val window = Window("Tâches")
    private val list = ListView("Lire la documentation", "Écrire une application") {
        accessibleName = "Tâches"
        setExpand(true, true)
    }

    init {
        window.apply {
            resize(760, 480)
            addPage("tasks", "Tâches", tasksPage(), "check")
            addPage("work", "Calcul", workPage(), "clock")
            addAction("clear", "Vider", "delete")
            onAction { id -> if (id == "clear") scope.launch { askToClear() } }
            show()
        }
    }

    private fun tasksPage(): Widget {
        val entry = LineEdit {
            placeholder = "Nouvelle tâche"
            setExpand(true, false)
            onActivated { addTask(this) }
        }
        val add = Button("Ajouter") { onClicked { addTask(entry) } }
        return page(Row(entry, add) { spacing = 8 }, list)
    }

    private fun workPage(): Widget {
        val progress = ProgressBar()
        val start = Button("Lancer le calcul") {
            style = ButtonStyle.ACCENT
            onClicked { scope.launch { compute(this@Button, progress) } }
        }
        val text = Label("Le calcul tourne dans un autre thread : la fenêtre reste vive.") { wrap = true }
        return page(text, progress, start)
    }

    private fun page(vararg children: Widget) = Column(*children) {
        spacing = 12
        margins = 18
    }

    private fun addTask(entry: LineEdit) {
        if (entry.text.isNotEmpty()) {
            list.add(entry.text, subtitle = "Ajoutée à l'instant", icon = "check")
            entry.text = ""
        }
        entry.focus()
    }

    private suspend fun askToClear() {
        val answers = listOf(Dialogs.Answer("Vider", ButtonRole.DESTRUCTIVE), Dialogs.Answer("Annuler", ButtonRole.CANCEL))
        if (showMessage(window, DialogKind.QUESTION, "Vider la liste ?", "Toutes les tâches seront retirées.", answers) != 0) return
        list.clear()
        window.toast("Liste vidée", Tone.SUCCESS)
    }

    private suspend fun compute(start: Button, progress: ProgressBar) {
        start.enabled = false
        for (i in 1..20) {
            val value = withContext(Dispatchers.Default) { step(i) }
            progress.value = value
        }
        start.enabled = true
        window.toast("Calcul terminé", Tone.SUCCESS)
    }

    private suspend fun step(i: Int): Double {
        delay(60)
        return i / 20.0
    }
}

fun main() = application("org.exemple.taches") { Taches(uiScope()) }
