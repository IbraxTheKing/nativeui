# NativeUI en Swift

Des classes Swift au-dessus de l'[interface C](contrat.md), que Swift lit directement. Swift 6.0
ou plus récent, sous Linux, Windows et macOS 13 ou plus.

## Installer

Une archive par système est jointe aux releases, ou se fabrique avec
`tools/empaqueter_swift.py <dossier>`. Elle contient un paquet SwiftPM, `NativeUI/`, avec ses
sources et la bibliothèque native. Dans le `Package.swift` de l'application :

```swift
// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Bonjour",
    platforms: [.macOS(.v13)],
    dependencies: [.package(path: "<archive déballée>/NativeUI")],
    targets: [
        .executableTarget(name: "Bonjour", dependencies: [.product(name: "NativeUI", package: "NativeUI")])
    ]
)
```

Restent à installer : sous Linux, GTK 4.14 et libadwaita 1.5 (Ubuntu 24.04 :
`libgtk-4-1 libadwaita-1-0`) ; sous Windows, le
[Windows App Runtime 2.7](https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe).

**Livrer l'application** : la bibliothèque de `NativeUI/lib` va à côté du programme, sous Linux
(`libnativeui_c.so.0`), macOS (`libnativeui_c.0.dylib`) et Windows (les deux DLL). Pendant le
développement, elle est trouvée dans le paquet ; sous Windows, ajouter ce dossier à `PATH`.

`NATIVEUI_LIB` désigne un autre dossier que `NativeUI/lib`. Ce n'est pas un paquet à prendre par
l'adresse du dépôt : il lui faut la bibliothèque compilée.

## Première fenêtre

```swift
import NativeUI

try Application.run(id: "org.exemple.bonjour") { app in
    let label = Label("Bonjour !")
    let button = Button("Appuyer").style(.accent)
    button.onClicked { label.text = "Merci !" }
    Window("Bonjour").child(Column(label, button).spacing(12).margins(24)).show()
}
```

`Application.run` crée l'application, prépare l'interface, fait tourner la boucle et détruit tout à
la fin. Les trois se font aussi à part : `Application(id:)`, `run()`, `destroy()`.

**Le programme principal reste synchrone** : pas de `static func main() async`, ni d'`await` au
premier niveau de `main.swift`. La boucle y bloquerait toutes les tâches de l'interface.

Exemple complet : [`Taches`](../../examples/swift/Sources/Taches/main.swift).

## Réglages, propriétés et événements

- Un **réglage** est une méthode qui rend l'objet, pour s'enchaîner, et se rappelle plus tard :
  `button.enabled(false)`.
- Ce que l'utilisateur peut changer se relit : c'est une **propriété**, `line.text`,
  `slider.value`, `list.selectedIndex` (`nil` : rien).
- Un **événement** commence par `on` et reçoit sa valeur : `slider.onValueChanged { v in … }`. Il
  rend une `Connection`, à garder seulement pour se désabonner par `disconnect()`.

## Durée de vie

Quand le programme oublie un objet, le widget vit **tant que quelque chose le tient** : son parent,
l'écran, sa marche pour un minuteur. Il n'y a rien à garder ni à fermer.

`destroy()` détruit tout de suite, **même à l'écran**. `isAlive` dit si l'objet existe encore.

Un objet capturé par son propre rappel (`button.onClicked { button.enabled(false) }`) reste jusqu'à
la destruction du widget, qui rend le rappel : dans une fenêtre, rien à faire. `[weak self]` ne sert
que pour un objet qui n'est jamais placé.

## Erreurs

Ce qui dépend du système ou d'un texte venu d'ailleurs lève `NativeUIError`, avec un `code` et un
`message` : créer l'application, feuilles de style, presse-papiers, notifications, `savePNG`…

Un réglage ou une propriété ne peut pas lever d'erreur en Swift. Une **valeur refusée**, ou un objet
déjà détruit, ne change rien et n'arrête pas le programme brutalement : l'erreur suit le chemin de
celles des rappels. Elle arrête la boucle et **ressort de `run()`**, sauf si on la reçoit :

```swift
app.onError { window.toast("\($0)", .error) }
```

Pour la traiter sur place, par exemple avec un style tapé par l'utilisateur :

```swift
do {
    try Application.attempt { label.inlineStyle(line.text) }
} catch { line.tooltip("\(error)") }
```

## Threads et `async`

Tout est `@MainActor` : le compilateur refuse un appel depuis un autre thread. Après un `await`, le
code revient de lui-même dans l'interface, sur les trois systèmes :

```swift
button.onClicked {
    Application.task {
        label.text = try await load()
        _ = try await Dialogs.showMessage(window, .info, "Terminé")
    }
}
```

- `Application.task` fait suivre aux erreurs le chemin de celles des rappels. Avec `Task` seule,
  Swift les perd.
- `Dialogs` et `clipboardText()` qui attendent encore à la fermeture lèvent `CancellationError`.
  `Application.task` l'ignore.
- `Application.post { … }` s'appelle de n'importe quel thread et garde l'ordre.
- `DispatchQueue.main.async` marche aussi. Sous Linux et Windows, un minuteur de `Foundation`
  (`Timer`, `RunLoop.main`) ne bat pas : prendre `UITimer`.
- Après la boucle, les tâches de l'interface n'avancent plus.

SwiftUI, AppKit et UIKit ont leurs propres `Button`, `Label` ou `Image` : dans un fichier qui les
importe aussi, écrire `NativeUI.Button`.

## Composants

`Component` assemble des widgets, `Canvas` se dessine : [composants](composants.md).

## Noms

Les noms sont ceux de l'interface C : `nui_label_set_style(label, …)` devient `label.style(…)`,
`NUI_EVENT_CLICKED` devient `onClicked`. Quelques-uns suivent Swift : `isChecked`, `selectedIndex`,
`ListView`, et `UITimer`, puisque `Timer` est pris par Foundation.

`tools/liaisons.py` écrit les énumérations depuis `nativeui.h`. Le module `CNativeUI` donne
l'interface C elle-même, et `handle` l'objet C d'un widget.

## Tester son application

Le module `NativeUITesting` ajoute `Application.headless()`, une application sans affichage avec une
vraie boucle, et des gestes : `button.simulateClick()`, `line.simulateTyping("été")`,
`Application.answerDialog(0)`… Exemple :
[`Conformite`](../../bindings/swift/Conformite/Sources/Conformite/main.swift).

## Mobile

Pas encore : ces classes servent au bureau. Le point d'entrée existe dans l'interface C
([mobile.md](mobile.md)) ; iOS vient ensuite.
