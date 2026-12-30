import ax.ibr.nativeui.*
import ax.ibr.nativeui.kotlin.*

/** Une fenêtre, un bouton, un compteur. */
fun main() = application("org.exemple.bonjour") {
    var count = 0
    val label = Label("Bonjour depuis Kotlin !") { style = TextStyle.TITLE }
    Window("Bonjour") {
        resize(360, 200)
        child = Column(
            label,
            Button("Appuyer") {
                style = ButtonStyle.ACCENT
                onClicked { label.text = "Appuyé ${++count} fois" }
            },
        ) {
            spacing = 12
            margins = 24
        }
        show()
    }
}
