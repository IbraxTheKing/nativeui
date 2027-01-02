package ax.ibr.nativeui.courses.kotlin

import ax.ibr.nativeui.ButtonStyle
import ax.ibr.nativeui.Label
import ax.ibr.nativeui.ListView
import ax.ibr.nativeui.NativeUiActivity
import ax.ibr.nativeui.TextStyle
import ax.ibr.nativeui.kotlin.*
import ax.ibr.nativeui.kotlin.coroutines.uiScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Une liste de courses, en Kotlin, avec un travail hors du thread de l'interface. */
class Courses : NativeUiActivity() {
    override fun main() = application("ax.ibr.nativeui.courses.kotlin") {
        val scope = uiScope()
        val count = Label("Rien à acheter") { style = TextStyle.TITLE }
        val list = ListView { setExpand(true, true) }
        val field = LineEdit { placeholder = "Pain, tomates…" }

        fun add() {
            val text = field.text.ifEmpty { return }
            field.text = ""
            scope.launch {
                list.add(withContext(Dispatchers.Default) { tidy(text) })
                count.text = "${list.size()} article" + if (list.size() > 1) "s" else ""
            }
        }
        field.onActivated { add() }

        Window("Courses") {
            child = Column(
                count,
                field,
                Button("Ajouter") {
                    style = ButtonStyle.ACCENT
                    onClicked { add() }
                },
                list,
            ) {
                spacing = 12
                setMargins(16)
            }
            show()
        }
    }

    /** « pain » devient « Pain ». */
    private fun tidy(text: String) = text.trim().replaceFirstChar { it.uppercase() }
}
