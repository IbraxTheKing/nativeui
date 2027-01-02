import Dispatch
import Foundation
import NativeUI
import NativeUITesting

// Une application lancée par le système : ce qui change par rapport à un ordinateur, vérifié
// par elle-même. « NATIVEUI_SORTIE=0 » dit que tout va bien (tools/ios/simulateur.sh).

var failures = 0

@MainActor func verify(_ condition: Bool, _ what: String) {
    if condition { return }
    failures += 1
    print("ÉCHEC : \(what)")
}

try Application.run(id: "ax.ibr.nativeui.essai") { app in
    verify(!app.isRunning, "pas encore lancée")
    let label = Label("…")
    let button = Button("Appuyer")
    var clicks = 0, errors = 0, posted = false
    button.onClicked {
        clicks += 1
        throw CancellationError()
    }
    app.onError { _ in errors += 1 }
    Window("Swift").child(Column(label, button)).show()
    // Rendue à la fin de cette fonction, l'application continue.
    app.onStarted { verify(app.isRunning, "lancée") }

    Application.task {
        // Le retour d'une attente passe par la file principale.
        try await Task.sleep(for: .milliseconds(300))
        verify(app.isRunning, "la boucle est au système")
        app.destroy()
        verify(Application.current === app && label.isAlive, "fermer est sans effet")
        try button.simulateClick()
        verify(clicks == 1, "un clic")
        verify(errors == 1, "l'erreur d'un rappel va à onError")
        DispatchQueue.global().async { Application.post { posted = true } }
        try await Task.sleep(for: .milliseconds(300))
        verify(posted, "une fonction venue d'un autre thread")
        label.text = failures == 0 ? "Conforme" : "\(failures) défauts"
        print("\(label.text)\nNATIVEUI_SORTIE=\(failures == 0 ? 0 : 1)")
        fflush(nil)
        exit(failures == 0 ? 0 : 1)
    }
}
