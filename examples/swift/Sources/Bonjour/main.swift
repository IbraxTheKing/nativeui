import NativeUI

// Une fenêtre, un bouton, un compteur.
try Application.run(id: "org.exemple.bonjour") { _ in
    var count = 0
    let label = Label("Bonjour depuis Swift !").style(.title)
    let button = Button("Appuyer").style(.accent)
    button.onClicked {
        count += 1
        label.text = "Appuyé \(count) fois"
    }
    Window("Bonjour").size(360, 200).child(Column(label, button).spacing(12).margins(24)).show()
}
