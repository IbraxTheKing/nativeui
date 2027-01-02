# NativeUI

**Une seule description d'interface, les vrais contrôles de chaque système.**

[![Version](https://img.shields.io/github/v/release/IbraxTheKing/nativeui?include_prereleases&label=version)](https://github.com/IbraxTheKing/nativeui/releases)
[![CI](https://github.com/IbraxTheKing/nativeui/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/IbraxTheKing/nativeui/actions/workflows/ci.yml)
[![Licence](https://img.shields.io/badge/licence-MIT%20ou%20Apache%202.0-blue)](#licence)
[![Documentation](https://img.shields.io/badge/documentation-wiki-informational)](https://github.com/IbraxTheKing/nativeui/wiki)

NativeUI est une bibliothèque Rust pour écrire des applications de bureau et mobiles. Un
bouton est un bouton WinUI sous Windows, AppKit sous macOS, GTK sous Linux, UIKit sur iOS et
Android sur Android. Pas de navigateur embarqué, pas de contrôles redessinés. Elle
s'utilise aussi en C, C++, Python, Java, Kotlin, C# et Swift.

![Orbit, l'application d'exemple, sous GNOME](docs/screenshots/gnome-01-sidebar.png)

```rust,no_run
use nativeui::prelude::*;

fn main() {
    let app = Application::new("org.exemple.bonjour");

    let clicks = Property::new(0);
    let label = Label::new("");
    label.bind(&clicks, |n| format!("{n} clic(s)"));
    let button = PushButton::new("Cliquer");
    button.clicked().connect(move |_| clicks.update(|n| *n += 1));

    let page = VBoxLayout::with_spacing(12);
    page.set_padding(24);
    page.add_widget(&label);
    page.add_widget(&button);

    let window = MainWindow::new();
    window.set_window_title("Bonjour");
    window.set_central_widget(&page);
    window.show();
    app.exec();
}
```

**Sommaire** : [Pourquoi](#pourquoi-nativeui) · [Systèmes](#systèmes) ·
[Installer](#installer) · [Autres langages](#la-même-fenêtre-dans-votre-langage) ·
[Ce qu'elle contient](#ce-quelle-contient) · [Vues et styles](#décrire-linterface-dans-un-fichier) ·
[Documentation](#documentation) · [Contribuer](#contribuer)

## Pourquoi NativeUI

- **Native par défaut.** L'application prend l'allure, les polices, les animations et les
  réglages du système, et change avec lui.
- **Rien n'est ignoré en silence.** Ce qu'un système ne sait pas faire est déclaré avec sa
  raison, et un appel impossible rend une erreur.
- **Une interface qui suit les données.** `Property` et `ListModel` tiennent l'écran à jour ;
  les liaisons s'arrêtent avec leur widget.
- **Accessible.** Les contrôles natifs parlent aux lecteurs d'écran ; un dessin peut recevoir
  un rôle, un nom et un état.
- **Extensible.** Un composant à soi se place comme les autres, un contrôle du système aussi,
  et un module tiers utilise la même API publique que les modules officiels.
- **Vérifiée.** La même suite de conformité pilote les vrais contrôles des cinq systèmes à
  chaque changement.

## Systèmes

| Système | Contrôles | État |
|---|---|---|
| Linux | GTK 4.14 et libadwaita 1.5 | conformité en CI |
| Windows 10 (1809) et 11 | WinUI 3 | conformité en CI |
| macOS | AppKit | conformité en CI |
| Android 11 et plus | composants du système | essayé dans un émulateur, pas encore sur un téléphone |
| iOS 17 et plus | UIKit | essayé dans le simulateur, pas encore sur un iPhone |

La 1.0.0 est en préparation. Ce qui est promis, et ce qui peut encore bouger :
[stabilité de l'API](docs/architecture/stabilite-api.md). Ce que chaque version a changé :
[journal](CHANGELOG.md).

## Installer

### En Rust

```sh
cargo add nativeui --git https://github.com/IbraxTheKing/nativeui
```

Il faut Rust 1.85 ou plus récent, et :

| Système | À installer |
|---|---|
| Linux | `sudo apt install libgtk-4-dev libadwaita-1-dev librsvg2-common` ou `sudo dnf install gtk4-devel libadwaita-devel` |
| Windows | Rust en version MSVC, les Build Tools C++ de Visual Studio, le [Windows App Runtime 2.7](https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe) |
| macOS | `xcode-select --install` |
| Android, iOS | voir [Android](docs/architecture/android.md) et [iOS](docs/architecture/ios.md) |

Ajouter `--tag` et une [version publiée](https://github.com/IbraxTheKing/nativeui/releases)
pour ne pas suivre `main`. NativeUI n'est pas encore sur crates.io.

### Dans un autre langage

Aucun besoin de Rust. Les paquets sont joints à chaque
[release](https://github.com/IbraxTheKing/nativeui/releases) ; ils ne sont pas encore sur
PyPI, Maven Central ni NuGet.

| Langage | Paquet de la release | Guide |
|---|---|---|
| C, C++ | `nativeui-c-…` | [C](docs/ffi/c.md), [C++ et CMake](docs/ffi/cpp.md) |
| Python 3.9 et plus | `nativeui-….whl` | [Python](docs/ffi/python.md) |
| Java 11 et plus, Kotlin | `nativeui-jvm-…` | [Java](docs/ffi/java.md), [Kotlin](docs/ffi/kotlin.md) |
| C#, .NET 8 et plus | `nativeui-dotnet-…` | [C#](docs/ffi/csharp.md) |
| Swift 6 et plus | `nativeui-swift-…` | [Swift](docs/ffi/swift.md) |

## La même fenêtre dans votre langage

<details>
<summary><b>C</b></summary>

```c
#include <nativeui.h>

static void clicked(const NuiEvent *event, void *label) {
    (void)event;
    nui_label_set_text(label, "Merci !");
}

int main(void) {
    NuiApplication *app = nui_application_create("org.exemple.bonjour");
    if (!app) return 1;
    NuiLabel *label = nui_label_create("Bonjour !");
    NuiButton *button = nui_button_create("Appuyer");
    nui_object_connect(NUI_OBJECT(button), NUI_EVENT_CLICKED, clicked, label, NULL);

    NuiLayout *column = nui_layout_create(NUI_VERTICAL);
    nui_layout_add(column, NUI_WIDGET(label));
    nui_layout_add(column, NUI_WIDGET(button));

    NuiWindow *window = nui_window_create("Bonjour");
    nui_window_set_child(window, NUI_WIDGET(column));
    nui_window_show(window);
    nui_application_run(app);
    nui_object_destroy(NUI_OBJECT(app));
    return 0;
}
```

</details>

<details>
<summary><b>C++</b></summary>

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

</details>

<details>
<summary><b>Python</b></summary>

```python
from nativeui import Application, Button, Column, Label, Window

app = Application("org.exemple.bonjour")
label = Label("Bonjour !")
button = Button("Appuyer")

def pressed():
    label.text = "Merci !"

button.on_clicked(pressed)
Window("Bonjour", Column(label, button, spacing=12, margins=24)).show()
app.run()
```

</details>

<details>
<summary><b>Java</b></summary>

```java
import ax.ibr.nativeui.*;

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

</details>

<details>
<summary><b>Kotlin</b></summary>

```kotlin
import ax.ibr.nativeui.*
import ax.ibr.nativeui.kotlin.*

fun main() = application("org.exemple.bonjour") {
    val label = Label("Bonjour !")
    Window("Bonjour") {
        child = Column(
            label,
            Button("Appuyer") { onClicked { label.text = "Merci !" } },
        ) { spacing = 12 }
        show()
    }
}
```

</details>

<details>
<summary><b>C#</b></summary>

```csharp
using NativeUI;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using var app = new Application("org.exemple.bonjour");
        var label = new Label("Bonjour !");
        var button = new Button("Appuyer");
        button.Clicked += () => label.Text = "Merci !";
        new Window("Bonjour") { Child = new Column(label, button) { Spacing = 12 } }.Show();
        app.Run();
    }
}
```

</details>

<details>
<summary><b>Swift</b></summary>

```swift
import NativeUI

try Application.run(id: "org.exemple.bonjour") { _ in
    let label = Label("Bonjour !")
    let button = Button("Appuyer")
    button.onClicked { label.text = "Merci !" }
    Window("Bonjour").child(Column(label, button).spacing(12)).show()
}
```

</details>

Toutes passent par la même [interface C](docs/ffi/contrat.md), qui peut servir à relier un
autre langage. Elle ne couvre pas encore tout ce que propose Rust : les vues `.nuiv`, les
thèmes, l'éditeur de code et les listes virtualisées demandent Rust.

Sur téléphone, une application s'écrit aussi en Java, Kotlin, C#, C ou C++ sous Android, et en
Swift, C#, C ou C++ sur iOS ([guide](docs/ffi/mobile.md)).

## Ce qu'elle contient

| | |
|---|---|
| **Fenêtres** | pages et barre latérale, actions, recherche, menus, raccourcis, plusieurs fenêtres |
| **Dispositions** | colonne, ligne, grille, lignes repliées, volets, onglets, défilement |
| **Contrôles** | boutons, champs, cases, curseurs, nombres, dates, listes de choix, dialogues, bulles, bandeaux |
| **Texte** | styles du système, texte riche, Markdown, éditeur de code |
| **Grandes données** | listes et arbres virtualisés, un million de lignes |
| **Dessin** | tracés, dégradés, texte, souris, toucher, clavier, saisie |
| **Système** | presse-papiers, notifications, fichiers, impression, partage, glisser-déposer, raccourcis globaux |
| **Threads** | canaux vers l'interface, bornés ou non, sans moteur asynchrone imposé |
| **Tests** | un système simulé sans écran, sur n'importe quelle machine |

Des crates à part, à ajouter au besoin : `nativeui-data` (tableaux triés et filtrés),
`nativeui-charts` (graphiques), `nativeui-workspace` (documents et panneaux),
`nativeui-mobile` (écrans, gestes, zones sûres). On peut
[écrire la sienne](docs/guides/modules.md).

### Une description, trois conventions

```rust,ignore
window.add_page(NavItem::new("home", "Vue d'ensemble", StandardIcon::Dashboard), &home);
window.add_footer_page(NavItem::new("settings", "Paramètres", StandardIcon::Settings), &settings);
window.add_action(&Action::new("add", "Ajouter").with_icon(StandardIcon::Add));
window.enable_search("Rechercher…");
```

| | Windows 11 | macOS | GNOME |
|---|---|---|---|
| Barre latérale | `NavigationView`, repliée en icônes | liste source, masquée par la barre d'outils | `AdwOverlaySplitView` |
| Matériau | Mica | Liquid Glass (26) ou Vibrancy | aucun : GNOME n'en a pas |
| Actions | barre de titre | barre d'outils | barre d'en-tête |
| Recherche | `AutoSuggestBox` | `NSSearchToolbarItem` | loupe et Ctrl+F |

Tous les contrôles, un par un : [contrôles natifs par système](docs/architecture/controles-natifs.md).

## Décrire l'interface dans un fichier

Une vue `.nuiv` crée les mêmes contrôles natifs que le code ; un style `.nuis` règle leurs
propriétés. Les deux se rechargent sans recompiler avec `NATIVEUI_HOT_RELOAD=1`.

```xml
<VBox class="page">
    <Label text-style="title">Compte</Label>
    <LineEdit placeholder="Prénom" bind:text="user.name"/>
    <Button style="button-style: accent" on:click="save">Enregistrer</Button>
</VBox>
```

```css
.page { spacing: 12; padding: 24; }
@platform macos { .page { padding: 20; } }
```

`nativeui-tools` crée un projet, vérifie les vues, en dessine un aperçu et sert de serveur
de langage aux éditeurs. Voir [vues et styles](docs/vues-et-styles.md) et
[outils](docs/architecture/outils.md).

## Documentation

Le **[wiki](https://github.com/IbraxTheKing/nativeui/wiki)** explique toute l'API, élément par
élément, dans les sept langages. Il est fabriqué à partir de ce dépôt à chaque changement.

| Pour | Lire |
|---|---|
| commencer | [Démarrer](docs/guides/demarrage.md), [État et événements](docs/guides/etat-et-evenements.md) |
| aller plus loin | [Écrire un composant](docs/guides/composants.md), [Services du système](docs/guides/services.md), [Thèmes](docs/guides/themes.md) |
| viser un téléphone | [Couche mobile](docs/architecture/mobile.md), [Android](docs/architecture/android.md), [iOS](docs/architecture/ios.md), [sans Rust](docs/ffi/mobile.md) |
| connaître les limites | [Ce que chaque système sait faire](docs/architecture/capacites.md) |
| comprendre l'intérieur | [Couches](docs/architecture/couches.md), [Cycle de vie et threads](docs/architecture/cycle-de-vie-et-threads.md) |
| changer de version | [Guide de migration](docs/guides/migration.md), [Journal](CHANGELOG.md) |

Dans le dépôt, `cargo run -p nativeui --example <nom>` lance un exemple : `bonjour`,
`formulaire`, `fenetres`, `composant`, `grande_liste`, `editeur`, ou `orbit`, l'application
de la capture ci-dessus. `cargo run -p carnet` lance la démonstration mobile sur ordinateur.
Les exemples des autres langages sont dans [`examples/`](examples).

## Contribuer

Signaler un défaut, proposer un changement, vérifier chez soi : [CONTRIBUTING.md](CONTRIBUTING.md).
Pour une faille de sécurité : [SECURITY.md](SECURITY.md), jamais une issue publique.

## Licence

Au choix : [MIT](LICENSE-MIT) ou [Apache 2.0](LICENSE-APACHE). Sauf mention contraire, une
contribution est proposée sous ces deux licences.
