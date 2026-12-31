import NativeUI

/// Une application complète : des pages, une liste, un dialogue, une commande, et un calcul dans un
/// autre thread.
@MainActor
final class Taches {
    let window = Window("Tâches").size(760, 480)
    let entry = LineEdit().placeholder("Nouvelle tâche").expand(horizontal: true)
    let list = ListView(["Lire la documentation", "Écrire une application"]).accessibleName("Tâches").expand(horizontal: true, vertical: true)
    let progress = ProgressBar()
    let start = Button("Lancer le calcul").style(.accent)

    init() {
        let add = Button("Ajouter")
        // Les rappels gardent l'application en vie, jusqu'à la fermeture de la fenêtre.
        add.onClicked { self.addTask() }
        entry.onActivated { self.addTask() }
        start.onClicked { Application.task(self.compute) }

        let text = Label("Le calcul tourne dans un autre thread : la fenêtre reste vive.").wrap()
        window.addPage("tasks", "Tâches", icon: "check", page(Row(entry, add).spacing(8), list))
        window.addPage("work", "Calcul", icon: "clock", page(text, progress, start))
        window.addAction("clear", "Vider", icon: "delete")
        window.onAction { if $0 == "clear" { Application.task(self.askToClear) } }
        window.show()
    }

    func page(_ children: Widget...) -> Column { Column(children).spacing(12).margins(18) }

    func addTask() {
        if !entry.text.isEmpty {
            list.append(ListItem(entry.text, subtitle: "Ajoutée à l'instant", icon: "check"))
            entry.text = ""
        }
        entry.focus()
    }

    func askToClear() async throws {
        let answer = try await Dialogs.showMessage(
            window, .question, "Vider la liste ?", "Toutes les tâches seront retirées.",
            buttons: [DialogButton("Vider", .destructive), DialogButton("Annuler", .cancel)])
        guard answer == 0 else { return }
        list.clear()
        window.toast("Liste vidée", .success)
    }

    func compute() async throws {
        start.enabled(false)
        for step in 1...20 {
            let value = try await work(step)
            // La fenêtre a pu se fermer entre-temps.
            guard window.isAlive else { return }
            progress.value(value)
        }
        start.enabled(true)
        window.toast("Calcul terminé", .success)
    }
}

/// Hors de l'interface.
nonisolated func work(_ step: Int) async throws -> Double {
    try await Task.sleep(for: .milliseconds(60))
    return Double(step) / 20
}

try Application.run(id: "org.exemple.taches") { _ in _ = Taches() }
