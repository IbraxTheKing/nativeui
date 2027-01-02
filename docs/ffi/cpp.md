# NativeUI en C++

Un en-tête, `nativeui.hpp`, au-dessus de l'[interface C](contrat.md). C++17 ou plus
récent, sans Rust. Rien de C++ ne traverse la bibliothèque : GCC, Clang et MSVC
conviennent, quelle que soit la version qui l'a compilée.

## Installer

Le paquet est [le même que pour le C](c.md#obtenir-la-bibliothèque).

```cmake
find_package(NativeUI CONFIG REQUIRED)
add_executable(application main.cpp)
target_link_libraries(application PRIVATE NativeUI::NativeUI)
nativeui_deploy(application)
```

```sh
cmake -B build -DCMAKE_PREFIX_PATH=<dossier du paquet>
cmake --build build
```

`nativeui_deploy` copie la bibliothèque à côté du programme et l'y fait chercher : le
dossier se livre tel quel. `NativeUI::C` donne l'interface C seule.

## Première fenêtre

```cpp
#include <nativeui.hpp>

int main() {
    nui::Application app("org.exemple.bonjour");

    nui::Label label("Bonjour !");
    nui::Button button("Appuyer");
    button.on_clicked([label]() mutable { label.set_text("Merci !"); });

    nui::Window window("Bonjour");
    window.set_child(nui::Column{label, button});
    window.show();
    app.run();
}
```

Exemple complet : [`taches.cpp`](../../examples/cpp/taches.cpp).

## Durée de vie

Un objet C++ est une **référence partagée**. Le copier ne copie pas le widget : les deux
le désignent, ce qui permet de le capturer par valeur dans un rappel.

Quand la dernière copie disparaît, le widget vit **tant que quelque chose le tient** :

| Objet | Ce qui le tient sans copie |
|---|---|
| widget placé | son parent |
| fenêtre, dialogue, bulle affichés | l'écran, jusqu'à leur fermeture |
| minuteur en marche | sa marche, jusqu'à `stop` |
| autre | rien : il est détruit |

Il n'y a donc rien à garder pour qu'une interface fonctionne, et rien à détruire. À
l'inverse, une copie n'empêche pas un widget de partir avec sa fenêtre : s'en servir
ensuite lève `nui::Error`, `is_alive()` le dit d'avance.

`nui::Application` ne se copie pas. Sa fin détruit tout ; les objets qui lui survivent
sont sans effet. La déclarer en premier dans `main`.

## Rappels

Une fonction reçoit les données de l'événement, ou rien si elle n'en veut pas :

```cpp
entry.on_text_changed([](const std::string &text) { … });
entry.on_text_changed([] { … });
list.on_selection_changed([](std::optional<std::size_t> row) { … });
```

**Attention aux captures par référence.** Un rappel dure autant que son widget, souvent
plus que la fonction qui l'installe. Capturer les widgets par valeur ; pour le reste,
garder l'objet capturé plus longtemps que la fenêtre, ou couper l'abonnement :

```cpp
nui::ScopedConnection saving_ = button.on_clicked([this] { save(); });
```

Une `ScopedConnection` s'arrête avec l'objet qui la contient. Une `Connection`
ordinaire peut être ignorée.

Un widget capturé dans son propre rappel ne fuit pas : il part avec son parent, ou avec
l'application.

## Erreurs et exceptions

Un appel refusé lève `nui::Error` : `what()` dit pourquoi, `code()` donne le
[code](contrat.md#erreurs).

```cpp
try {
    app.notify("Terminé", "Le calcul est fini.");
} catch (const nui::Error &e) {
    if (e.code() != NUI_ERROR_UNSUPPORTED) throw;   // ce système n'en a pas
}
```

Une exception qui sort d'un rappel ne traverse pas la bibliothèque : elle arrête la
boucle et **ressort de `app.run()`**, qui ne se relance pas. Pour la montrer et
continuer, la traiter dans la boucle :

```cpp
app.on_error([window](std::exception_ptr e) mutable {
    try { std::rethrow_exception(e); }
    catch (const std::exception &x) { window.toast(x.what(), nui::Tone::Error); }
});
```

## Threads

Tout se passe sur le thread qui a créé l'application, sauf `nui::post` :

```cpp
std::thread([progress] {
    for (int i = 1; i <= 10; i++) {
        work(i);
        nui::post([progress, i]() mutable { progress.set_value(i / 10.0); });
    }
}).detach();
```

Copier un objet NativeUI et détruire une copie sont permis dans n'importe quel thread ;
appeler ses fonctions, non (`NUI_ERROR_WRONG_THREAD`). `post` rend faux quand
l'application n'existe plus, et la fonction est détruite sans être appelée.

## Noms

Les noms sont ceux de l'interface C : `nui_label_set_text(label, …)` devient
`label.set_text(…)`, `NUI_EVENT_CLICKED` devient `on_clicked`,
`NUI_BUTTON_ACCENT` devient `nui::ButtonStyle::Accent`. Une valeur facultative est un
`std::optional`, un chemin un `std::filesystem::path`. `handle()` donne le handle C.

## Tester son application

`nui::test_application` crée une application sans affichage, avec une vraie boucle, et
`nui::test::click`, `type`, `answer_dialog`… simulent l'utilisateur. Exemple :
[`conformite.cpp`](../../bindings/cpp/tests/conformite.cpp).

## Téléphones

`NATIVEUI_MAIN(app)` lance la même application sous Android et iOS : [mobile.md](mobile.md).
