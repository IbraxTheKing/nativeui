# Android et iOS sans Rust

Une application Android s'écrit en Java, Kotlin, C#, C ou C++ ; une application iOS en Swift,
C#, C ou C++. Mêmes widgets et mêmes noms que sur un ordinateur : seul le lancement change.

| | Android 11 et plus | iOS 17 et plus |
|---|---|---|
| Java, Kotlin | activité `NativeUiActivity` | non : iOS n'a pas de machine Java |
| C, C++ | `NUI_MAIN`, `NATIVEUI_MAIN` | `NUI_MAIN`, `NATIVEUI_MAIN` |
| Swift | non | `Application.run` |
| C# | activité `NativeUiActivity` | `Application.Launch` |
| Python | non : la liaison demande un Python de bureau | non |

**État.** Java, Kotlin, C et C++ sont essayés à chaque changement sur le framework
Android 15, dans une JVM ; Swift, C#, C et C++ dans le simulateur d'iPhone. Ces trois exemples Android et celui
en C# ont aussi tourné dans un émulateur Android 11. Aucun téléphone réel n'a encore servi.

## Ce qui change

Le système lance l'application, tient sa boucle et décide de sa fin.

- `run()` **rend la main tout de suite**, et la fonction de l'application se termine.
  L'application continue : `isRunning()` reste vrai.
- La fermer après `run()` est **sans effet**, donc `try`, `use` et le destructeur de C++
  s'écrivent comme sur un ordinateur. Elle est détruite avec l'activité.
- **Rien de ce qui sert ensuite ne doit être sur la pile.** En C++, capturer les widgets par
  valeur et partager le reste par `std::shared_ptr`.
- Android garde souvent le processus après la fin de l'activité : la fonction est alors
  appelée une **seconde fois**, dans le même processus. Ne rien garder de la première
  dans une variable globale.
- Une exception qui sort d'un rappel ne peut plus ressortir de `run()` : elle **arrête le
  programme**, sauf si `onError` la traite.
- Le contenu évite de lui-même les encoches, les barres du système et le clavier.
- Une seule fenêtre à la fois occupe l'écran.

## Android, en Java et en Kotlin

Les paquets sont dans `nativeui-android-<version>.zip`, joint aux
[releases](https://github.com/IbraxTheKing/nativeui/releases) à partir de la prochaine version,
ou se fabriquent avec `tools/empaqueter_android.py <dossier>`. Pas encore sur Maven Central.

```kotlin
// settings.gradle.kts
dependencyResolutionManagement {
    repositories {
        maven(url = uri("nativeui-android-<version>/depot"))
        google()
        mavenCentral()
    }
}

// build.gradle.kts de l'application, avec minSdk = 30 et Java 11
dependencies {
    implementation("ax.ibr:nativeui-android:<version>")
    implementation("ax.ibr:nativeui-kotlin:<version>")            // en Kotlin
    implementation("ax.ibr:nativeui-kotlin-coroutines:<version>") // au besoin
}
```

L'activité de l'application hérite de `NativeUiActivity` et écrit `main` :

```java
public final class Accueil extends NativeUiActivity {
    @Override
    protected void main() {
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

```kotlin
class Accueil : NativeUiActivity() {
    override fun main() = application("org.exemple.bonjour") {
        Window("Bonjour") {
            child = Label("Bonjour !")
            show()
        }
    }
}
```

Dans le manifeste, `configChanges` évite de recréer l'activité à chaque rotation :

```xml
<activity
    android:name=".Accueil"
    android:configChanges="orientation|screenSize|smallestScreenSize|screenLayout|density|fontScale|uiMode|locale|layoutDirection|keyboard|keyboardHidden|navigation"
    android:enableOnBackInvokedCallback="true"
    android:exported="true"
    android:launchMode="singleTop">
```

Le thème doit être celui du système (`@android:style/Theme.DeviceDefault.DayNight`) :
NativeUI n'utilise ni AndroidX ni Material Components. Une activité NativeUI cohabite avec
les autres écrans de l'application ; il n'y en a qu'**une** à la fois.

`uiScope()` des coroutines dure autant que l'activité. `Dispatchers.NativeUI` et
`Dispatchers.Main` désignent le même thread.

## Android, en C et en C++

Le même paquet contient l'en-tête et la bibliothèque, que CMake trouve par *prefab* :

```groovy
// build.gradle de l'application
android {
    defaultConfig { externalNativeBuild { cmake { arguments '-DANDROID_STL=c++_shared' } } }
    buildFeatures { prefab true }
    externalNativeBuild { cmake { path 'CMakeLists.txt' } }
}
```

```cmake
find_package(nativeui REQUIRED CONFIG)
add_library(bonjour SHARED bonjour.cpp)
target_link_libraries(bonjour PRIVATE nativeui::nativeui)
```

```cpp
#include <nativeui.hpp>

void app() {
    nui::Application application("org.exemple.bonjour");
    nui::Label label("Bonjour !");
    nui::Button button("Appuyer");
    button.on_clicked([label]() mutable { label.set_text("Merci !"); });

    nui::Window window("Bonjour");
    window.set_child(nui::Column{label, button});
    window.show();
    application.run();
}

NATIVEUI_MAIN(app);
```

Aucune ligne de Java. Le manifeste prend l'activité de NativeUI et nomme la bibliothèque :

```xml
<activity android:name="ax.ibr.nativeui.NativeUiActivity" …>
    <meta-data android:name="ax.ibr.nativeui.library" android:value="bonjour" />
```

En C, la fonction est `void app(void *user_data)` et la macro `NUI_MAIN(app);`.

## Android et iOS, en C#

Il faut .NET 10 et `dotnet workload install android`, ou `ios` sur un Mac. Les paquets NuGet
sont dans `nativeui-dotnet-<version>-android.zip` et `nativeui-dotnet-<version>-ios.zip`, joints aux
releases à partir de la prochaine version, ou se fabriquent avec
`tools/empaqueter_csharp_mobile.py`. Chaque archive est une source NuGet :

```sh
dotnet nuget add source <dossier de l'archive> --name nativeui-android
dotnet add package ax.ibr.NativeUI.Android --version <version>   # ou ax.ibr.NativeUI.iOS
```

L'application est la même fonction partout ; seul son appel change :

```csharp
using NativeUI;

internal static class Bonjour
{
    internal static void Start()
    {
        using var app = new Application("org.exemple.bonjour");
        var button = new Button("Appuyer");
        button.Clicked += () => button.Text = "Merci !";
        new Window("Bonjour") { Child = button }.Show();
        app.Run();
    }
}
```

```csharp
// Android : le manifeste est écrit par .NET à partir de l'attribut.
[Activity(MainLauncher = true, Exported = true, Theme = "@android:style/Theme.DeviceDefault.DayNight")]
public class MainActivity : NativeUiActivity
{
    protected override void Main() => Bonjour.Start();
}

// iOS, et aussi un ordinateur : Main.
Application.Launch(Bonjour.Start);
```

- Dans le projet, `SupportedOSPlatformVersion` vaut au moins `30` pour Android et `17.0` pour iOS.
- Sous Android, compléter l'attribut avec les `ConfigurationChanges` de
  [l'exemple](../../examples/mobile/csharp/Android/MainActivity.cs). Le paquet retire les `using` implicites
  d'`Android.App` et d'`Android.Widget`, qui ont aussi un `Application` et un `Button` ;
  `<NativeUIKeepAndroidUsings>true</NativeUIKeepAndroidUsings>` les garde.
- Sous iOS, reprendre `UIApplicationSceneManifest` et `UILaunchScreen` de
  [`Info.plist`](../../examples/mobile/csharp/iOS/Info.plist).
- `await` revient dans l'interface comme ailleurs. Une exception sortie d'un rappel arrête le
  programme si `UnhandledException` n'a pas d'abonné.
- Android note dans son journal « Shared library 'nativeui_c' not loaded » au premier appel de
  chaque fonction : sans conséquence, la bibliothèque y porte un autre nom.

## iOS, en Swift

`nativeui-ios-<version>.zip` est joint aux releases à partir de la prochaine version, ou se
fabrique sur un Mac avec `tools/empaqueter_ios.py <dossier>`. Il contient un paquet SwiftPM,
`NativeUI/`, avec l'interface C compilée.

1. Créer une application iOS dans Xcode, et remplacer son code par un `main.swift`.
2. *Add Package Dependencies…*, *Add Local…*, puis le dossier `NativeUI`.
3. Reprendre `UIApplicationSceneManifest` et `UILaunchScreen` du modèle
   [`Info.plist`](../../tools/ios/Info.plist).

```swift
import NativeUI

try Application.run(id: "org.exemple.bonjour") { _ in
    let label = Label("Bonjour !")
    let button = Button("Appuyer")
    button.onClicked { label.text = "Merci !" }
    Window("Bonjour").child(Column(label, button)).show()
}
```

C'est le même programme que sous macOS. `Application.run` n'y rend jamais la main : rien de ce
qui la suit ne s'exécute. `await` et `Application.task` marchent comme ailleurs.

Le paquet pour iOS et [celui de macOS](swift.md#installer) sont deux dossiers différents : un
projet qui vise les deux choisit l'un ou l'autre par cible.

## iOS, en C et en C++

La même archive convient.

1. Créer une application iOS dans Xcode, sans storyboard, et retirer son `main` et ses
   délégués.
2. Y glisser `NativeUI/NativeUI.xcframework`.
3. Ajouter le même `bonjour.cpp` que pour Android : `NATIVEUI_MAIN` écrit le `main`.
4. Reprendre `UIApplicationSceneManifest` et `UILaunchScreen` du modèle
   [`Info.plist`](../../tools/ios/Info.plist).

La bibliothèque est statique : rien à signer à part. Si les modules de Clang sont coupés, le
`LISEZMOI.md` de l'archive donne les frameworks à lier.

Les processeurs couverts sont l'iPhone, l'iPad et le simulateur des Mac Apple Silicon.

## Une application, tous les systèmes

En C et en C++, `NUI_MAIN` et `NATIVEUI_MAIN` conviennent aussi à un ordinateur : la même
source se compile partout, à condition de suivre [les règles du mobile](#ce-qui-change).
En Java et en Kotlin, garder le contenu dans une fonction commune et l'appeler depuis
`main(String[])` d'un côté, `NativeUiActivity.main()` de l'autre.

Pour le code qui dépend du système, `Application.platform()` répond `ANDROID` ou `IOS`.

## Exemples

[`examples/android`](../../examples/android) contient une liste de courses en Java, en
Kotlin et en C++ ; la version C++ est [une seule source](../../examples/mobile/courses.cpp)
pour Android et iOS. La [version C#](../../examples/mobile/csharp) est aussi un seul projet pour les deux ;
la [version Swift](../../examples/mobile/swift/main.swift) est pour iOS.

```sh
tools/empaqueter_android.py /tmp/release && unzip -d /tmp /tmp/release/nativeui-android-*.zip
gradle -p examples/android :kotlin:installDebug -PnativeuiVersion=<version> -Pdepot=/tmp/nativeui-android-<version>/depot
```

## Écrire le lancement d'une liaison

- Sur iOS, `nui_launch(fonction, données)` depuis `main`, sur le thread principal. Elle ne
  rend jamais la main ; les données doivent rester valables.
- Sous Android, l'activité charge la bibliothèque nommée par `ax.ibr.nativeui.library`, puis
  appelle `Java_ax_ibr_nativeui_Native_start`, que la liaison exporte et qui appelle
  `nui_android_start(env, host, fonction, données)`.
- Après `nui_application_run`, `nui_application_is_running` dit si le système tient la
  boucle : la liaison garde alors ses rappels et ne détruit rien.

## Pas encore couvert

Ce que [`nativeui-mobile`](../architecture/mobile.md) offre en Rust n'est pas dans
l'interface C : pile d'écrans et bouton retour, gestes, onglets adaptatifs, demandes
d'autorisation, contenu bord à bord. Le retour du système quitte
donc l'application.
