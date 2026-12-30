# NativeUI en Kotlin

Les [classes Java](java.md) de NativeUI, avec des propriétés, des constructeurs à bloc et
des coroutines. Kotlin 2.1 ou plus récent, Java 11 ou plus récent.

## Installer

Comme [en Java](java.md#installer), avec deux paquets de plus :

```kotlin
dependencies {
    implementation("io.github.ibraxtheking:nativeui-kotlin:<version>")
    implementation("io.github.ibraxtheking:nativeui-kotlin-coroutines:<version>") // au besoin
    runtimeOnly("io.github.ibraxtheking:nativeui:<version>:natives-linux-x86_64")
}
```

Sous macOS, Java se lance avec `-XstartOnFirstThread`. Pas encore sur Maven Central.

## Première fenêtre

```kotlin
import org.nativeui.*
import org.nativeui.kotlin.*

fun main() = application("org.exemple.bonjour") {
    val label = Label("Bonjour !") { style = TextStyle.TITLE }
    Window("Bonjour") {
        child = Column(
            label,
            Button("Appuyer") { onClicked { label.text = "Merci !" } },
        ) { spacing = 12 }
        show()
    }
}
```

`application` crée l'application, fait tourner la boucle et ferme, même en cas d'erreur.
Exemple complet : [`Taches.kt`](../../examples/kotlin/Taches.kt).

## Constructeurs à bloc

Chaque constructeur accepte un bloc qui règle l'objet créé. Les enfants se donnent avant,
dans l'ordre où ils s'affichent. Sans bloc, c'est le constructeur Java.

Dans des blocs imbriqués, seul l'objet le plus proche se règle sans le nommer : pour un
autre, écrire `this@Window` ou lui donner un nom.

Les menus :

```kotlin
val file = Menu("Fichier") {
    item("file.save", "Enregistrer", icon = "save", shortcut = "Primary+S")
    separator()
    submenu("Récents") { item("recent.1", "notes.txt") }
}
```

## Propriétés

`setX(valeur)` devient `x = valeur`. Seule une valeur que l'utilisateur peut changer se
relit, comme `entry.text`, `box.isChecked` ou `slider.value` ; lire une autre est une
**erreur de compilation**, qui le dit.

## Absence

Ce qui peut manquer est de type `T?`, et le compilateur le vérifie, classes Java
comprises. `selectedIndex` vaut `null` quand rien n'est choisi, là où `current` vaut `-1`.

## Durée de vie et erreurs

Les règles sont celles [de Java](java.md#durée-de-vie). `Window`, `Dialog`, `Timer` et
`Connection` vont avec `use`. Les exceptions sont les mêmes.

## Coroutines

`nativeui-kotlin` n'en dépend pas : elles sont dans `nativeui-kotlin-coroutines`.

```kotlin
import org.nativeui.kotlin.coroutines.*

val scope = app.uiScope()
button.onClicked {
    scope.launch {
        val name = promptText(window, "Nom du fichier", "Créer", "Annuler") ?: return@launch
        label.text = withContext(Dispatchers.IO) { create(name) }
    }
}
```

- `uiScope()` est annulée quand la boucle s'arrête : les blocs `finally` voient encore les
  widgets. L'erreur d'une coroutine suit le chemin de celles des rappels.
- `Dispatchers.NativeUI` est le thread de l'interface ; `.immediate` n'attend pas le tour
  suivant quand on y est déjà.
- `showMessage`, `promptText`, `chooseFiles` et `readClipboardText` attendent la réponse
  sans bloquer.

`Dispatchers.Main` n'est pas NativeUI : il appartient à Swing, JavaFX ou Android.

## Avec Java

Un même projet peut mélanger les deux : les objets sont les mêmes. Les extensions de
Kotlin s'appellent mal depuis Java, qui a déjà les siennes.

## Kotlin Multiplatform

Cette liaison ne sert que la **JVM** : elle passe par JNI. Pour les autres cibles :

| Cible | Chemin possible | Ce qui manque |
|---|---|---|
| JVM de bureau | cette liaison | rien |
| Android | les mêmes classes, par JNI | un point d'entrée mobile dans l'interface C ; `Cleaner` demande Android 13 |
| Kotlin/Native sur Linux, macOS, Windows | `cinterop` sur `nativeui.h` | une liaison à écrire |
| iOS | `cinterop` | une liaison, et le point d'entrée mobile |
| JS, Wasm | aucun | NativeUI ne vise pas le web |

Un module commun déclarerait ces classes en `expect` ; les constructeurs et propriétés
d'ici se partageraient, pas le passage vers la bibliothèque. Rien n'est commencé.
