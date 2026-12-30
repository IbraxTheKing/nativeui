# NativeUI en Java

Des classes Java au-dessus de l'[interface C](contrat.md), par JNI. Java 11 ou plus
récent. [Kotlin](kotlin.md) a ses propres façons d'écrire au-dessus.

## Installer

Les paquets ne sont pas encore sur Maven Central. Un dépôt Maven, avec la bibliothèque
native de chaque système, est joint aux releases, ou se fabrique avec
`tools/empaqueter_jvm.py <dossier>` :

```kotlin
repositories {
    maven(url = uri("nativeui-jvm-<version>-<système>/depot"))
    mavenCentral()
}
dependencies {
    implementation("io.github.ibraxtheking:nativeui:<version>")
    runtimeOnly("io.github.ibraxtheking:nativeui:<version>:natives-linux-x86_64")
}
```

Une ligne `natives-…` par système à livrer. Restent à installer : sous Linux, GTK 4.14 et
libadwaita 1.5 (Ubuntu 24.04 : `libgtk-4-1 libadwaita-1-0`) ; sous Windows, le
[Windows App Runtime 2.7](https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe).

**Sous macOS, lancer Java avec `-XstartOnFirstThread`** : AppKit veut le premier thread
du processus, que Java n'utilise pas sinon.

La bibliothèque est copiée du paquet dans un dossier temporaire au premier usage.
`-Dnativeui.library=<fichier>` en désigne une autre.

## Première fenêtre

```java
import org.nativeui.*;

public final class Bonjour {
    public static void main(String[] args) {
        try (Application app = new Application("org.exemple.bonjour")) {
            Label label = new Label("Bonjour !");
            Button button = new Button("Appuyer");
            button.onClicked(() -> label.setText("Merci !"));

            Window window = new Window("Bonjour");
            window.setChild(new Column(label, button));
            window.show();
            app.run();
        }
    }
}
```

Exemple complet : [`Taches.java`](../../examples/java/Taches.java).

## Durée de vie

Un objet Java tient son widget. Quand Java l'oublie, le widget vit **tant que quelque
chose le tient** : son parent, l'écran pour une fenêtre ou un dialogue affiché, sa marche
pour un minuteur. Il n'y a donc rien à garder et rien à fermer.

`AutoCloseable` est réservé à ce qui a une fin : `Application`, `Window`, `Dialog`,
`Timer`, `Connection`. Les autres ont `destroy()`, rarement utile. Le ramasse-miettes
rend le reste (`Cleaner`).

À l'inverse, garder l'objet n'empêche pas un widget de partir avec sa fenêtre : s'en
servir ensuite lève `DestroyedException`, `isAlive()` le dit d'avance.

Une fonction donnée à `on…` est tenue jusqu'à la destruction du widget, ou jusqu'à
`Connection.disconnect()`. Un widget pris dans son propre rappel part avec son parent.

## Erreurs

Toutes dérivent de `NativeUIException`, une `RuntimeException` qui porte le
[code](contrat.md#erreurs) :

| Exception | Quand |
|---|---|
| `InvalidArgumentException` | valeur refusée ; rien n'a changé |
| `DestroyedException` | l'objet n'existe plus |
| `UiThreadException` | appel hors du thread de l'interface |
| `InvalidStateException` | pas maintenant |
| `UnsupportedException` | ce système ne sait pas le faire |
| `PlatformException` | le système a refusé |

Une exception qui sort d'un rappel arrête la boucle et **ressort de `app.run()`**, qui ne
se relance pas. Pour la montrer et continuer :

```java
app.setOnError(e -> window.toast(String.valueOf(e.getMessage()), Tone.ERROR));
```

## Threads

Tout s'appelle depuis le thread qui a créé l'application, sauf `Application.post`.
`Application.executor()` en fait un `Executor`, ce qu'attend `CompletableFuture` :

```java
CompletableFuture.supplyAsync(this::load)
    .thenAcceptAsync(label::setText, Application.executor());
```

Swing, AWT et JavaFX ont leur propre boucle et ne se mélangent pas avec NativeUI.

## Noms

Les noms sont ceux de l'interface C : `nui_label_set_text(label, …)` devient
`label.setText(…)`, `NUI_EVENT_CLICKED` devient `onClicked`, `NUI_BUTTON_ACCENT` devient
`ButtonStyle.ACCENT`. Deux exceptions, pour ne pas gêner `java.util` et `Object` : la
liste s'appelle `ListView`, l'objet de base `NativeObject`. Une position absente est `-1`,
une date ou un texte absents `null`. `java.util.Timer` et `org.nativeui.Timer` se
distinguent par un import explicite.

`setX` sans `getX` : seule une valeur que l'utilisateur peut changer se relit.

`tools/liaisons.py` écrit les méthodes natives et les énumérations depuis `nativeui.h`.

## Tester son application

`HeadlessApplication` est une application sans affichage, avec une vraie boucle ;
`click`, `type`, `answerDialog`… simulent l'utilisateur. Exemple :
[`Conformite.java`](../../bindings/jvm/java/src/test/java/Conformite.java).

## Mobile

Le passage par JNI conviendra à Android, mais l'interface C n'a pas encore de point
d'entrée mobile : ces classes servent au bureau pour l'instant.
