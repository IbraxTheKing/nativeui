# Conformité des liaisons

Chaque langage rejoue les mêmes scénarios, sous les mêmes noms. Le programme de
référence est [`conformite.c`](../../crates/nativeui-ffi/tests/c/conformite.c) ; le C++ a
[le sien](../../bindings/cpp/tests/conformite.cpp), Python
[aussi](../../bindings/python/tests/conformite.py), comme
[Java](../../bindings/jvm/java/src/test/java/Conformite.java),
[Kotlin](../../bindings/jvm/kotlin/src/test/kotlin/Conformite.kt),
[C#](../../bindings/csharp/Conformite/Program.cs) et
[Swift](../../bindings/swift/Conformite/Sources/Conformite/main.swift).

| Scénario | Vérifie |
|---|---|
| `sans-application` | versions ; appels avant la création ; `destroy` appelée quand même |
| `fenetres` | création, contenu, affichage ; fermer détruit le contenu |
| `fermeture` | confirmation avant de fermer ; la dernière fenêtre arrête la boucle |
| `widgets` | valeurs lues et écrites, bornes, texte non latin, styles, accessibilité |
| `evenements` | bon type, bonne source, bonnes données ; le programme n'en émet pas |
| `commandes` | barres d'outils, menus, sous-menus, raccourcis, pages, menus contextuels |
| `erreurs` | chaque code ; mauvais type ; UTF-8 invalide ; panique arrêtée ; capacités |
| `propriete` | parents, déplacement, cycles refusés, rendre et détruire, handles périmés |
| `rappels` | détruire l'objet ou sa fenêtre pendant son rappel ; se désabonner ; minuteurs |
| `threads` | appels refusés, 500 tâches confiées, boucle réveillée, objet rendu d'ailleurs |
| `services` | messages, saisie, fichiers, presse-papiers, apparence |
| `dialogues` | boutons, refermé par l'utilisateur, réaffiché, rendu pendant qu'il est ouvert |
| `composants` | widget dessiné : même dessin partout, souris, clavier, taille, fin de vie |
| `arret` | fermer avec un minuteur, une tâche et un dialogue en attente ; chaque `destroy` une fois |

## Deux façons de les lancer

**Sans affichage**, avec `nui_test_application_create` : une vraie boucle, des dialogues
et un presse-papiers simulés. Tourne partout, tout de suite.

```sh
cargo test -p nativeui-ffi
```

**Avec l'interface du système**, pour vérifier la chaîne entière jusqu'au toolkit. Le
scénario `services` n'y tourne pas : personne ne répondrait aux dialogues.
Tout tient dans une seule boucle, puisqu'elle [ne se relance pas](contrat.md#boucle) :
un scénario est découpé en étapes, une par battement d'un minuteur.

```sh
NATIVEUI_CONFORMANCE=1 cargo test -p nativeui-ffi --test conformite            # écran nécessaire
NATIVEUI_CONFORMANCE=1 xvfb-run -a dbus-run-session -- cargo test -p nativeui-ffi --test conformite
```

Pour Java et Kotlin, la bibliothèque se construit d'abord, puis Gradle lance les deux :

```sh
cargo build -p nativeui-jni
NATIVEUI_JNI=$PWD/target/debug/libnativeui_jni.so gradle -p bindings/jvm conformite conformiteNative
```

Pour C#, avec `cargo build -p nativeui-ffi` :

```sh
export NATIVEUI_LIBRARY=$PWD/target/debug/libnativeui_c.so
dotnet run --project bindings/csharp/Conformite          # puis : -- natif
```

Pour Swift, après `tools/empaqueter_swift.py --sur-place` :

```sh
swift run --package-path bindings/swift/Conformite Conformite          # puis : natif
```

La CI lance les deux sous Linux, Windows et macOS.

## Simuler l'utilisateur

`nui_test_click`, `nui_test_type`, `nui_test_action`, `nui_test_close`,
`nui_test_answer_dialog`… font passer un geste par le même chemin qu'un vrai. Elles sont
dans la bibliothèque livrée, pour que les liaisons et les applications testent sans
Rust, mais hors de l'[ABI garantie](versions.md).

## Sous Android et iOS

Le système tient la boucle, donc ces programmes n'y tournent pas tels quels.
[`mobile.c`](../../crates/nativeui-ffi/tests/c/mobile.c) vérifie ce qui y change : retour
immédiat, fermeture sans effet, minuteur, tâche venue d'un thread, seconde activité. Sous
Android, les exemples Java, Kotlin et C++ sont en plus manipulés comme par un utilisateur
([essais](../../crates/nativeui-backend-android/essais/LISEZMOI.md)) ; pour iOS,
`tools/empaqueter_ios.py --essai` lance `mobile.c` et [son équivalent
Swift](../../bindings/swift/ios/essai/main.swift) dans le simulateur, et
`tools/empaqueter_csharp_mobile.py ios --essai` [celui en C#](../../bindings/csharp/EssaiMobile.cs).
