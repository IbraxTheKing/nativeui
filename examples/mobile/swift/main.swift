import NativeUI

// Une liste de courses : la même source pour iOS et pour un Mac.
try Application.run(id: "ax.ibr.nativeui.courses.swift") { _ in
    let count = Label("Rien à acheter").style(.title)
    let field = LineEdit().placeholder("Pain, tomates…")
    let list = ListView().expand(horizontal: true, vertical: true)

    @MainActor func add() {
        if field.text.isEmpty { return }
        list.append(ListItem(field.text))
        field.text = ""
        count.text = "\(list.count) article" + (list.count > 1 ? "s" : "")
    }
    field.onActivated { add() }
    let button = Button("Ajouter").style(.accent)
    button.onClicked { add() }

    Window("Courses").size(400, 700).child(Column(count, field, button, list).spacing(12).margins(16)).show()
}
