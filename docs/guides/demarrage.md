# Démarrer avec NativeUI

## 1. Installer

Il faut Rust 1.85 ou plus récent ([rustup.rs](https://rustup.rs)), puis selon
le système :

| Système | Versions | À installer |
|---|---|---|
| Linux | GTK 4.14 et libadwaita 1.5 ou plus récents (Ubuntu 24.04, Fedora 40…) | `sudo apt install libgtk-4-dev libadwaita-1-dev librsvg2-common` ou `sudo dnf install gtk4-devel libadwaita-devel` |
| Windows | Windows 10 (1809) ou 11 | Rust en version MSVC, les Build Tools C++ de Visual Studio, le [Windows App Runtime 2.7](https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe) |
| macOS | essayé sur les versions récentes ; les plus anciennes n'ont pas été vérifiées | les outils de développement : `xcode-select --install` |
| Android, iOS | Android 11, iOS 17 | voir [android.md](../architecture/android.md) et [ios.md](../architecture/ios.md) |

## 2. Créer un projet

```sh
cargo new bonjour && cd bonjour
cargo add nativeui --git https://github.com/IbraxTheKing/nativeui
```

`src/main.rs` :

```rust
use nativeui::prelude::*;

fn main() {
    let app = Application::new("org.exemple.bonjour");
    let window = MainWindow::new();
    window.set_window_title("Bonjour");

    let clicks = Property::new(0);
    let label = Label::new("");
    label.bind(&clicks, |n| format!("{n} clic(s)"));
    let button = PushButton::new("Cliquer");
    button.clicked().connect(move |_| clicks.update(|n| *n += 1));

    let page = VBoxLayout::with_spacing(12);
    page.set_padding(24);
    page.add_widget(&label);
    page.add_widget(&button);
    window.set_central_widget(&page);

    window.show();
    app.exec();
}
```

Puis `cargo run`. Le même code ouvre une fenêtre GTK, WinUI ou AppKit.

Pour distribuer sous Windows, livrer
`Microsoft.WindowsAppRuntime.Bootstrap.dll` à côté de l'exécutable : la
compilation l'y copie déjà.

## 3. Les idées à connaître

**Une poignée, pas un objet.** `Label`, `PushButton`… sont de petites poignées :
les cloner ne copie pas le widget, c'est ainsi qu'on les donne à une fermeture.
`Application::new` vient avant tout widget.

**Des dispositions, pas de coordonnées.** `VBoxLayout`, `HBoxLayout`,
`GridLayout` et `FlowLayout` placent leurs enfants. Un enfant prend la place
libre avec `set_hexpand(true)` ou `set_vexpand(true)`, et s'y range avec
`set_alignment`.

**Des signaux.** `button.clicked().connect(…)` s'abonne. La connexion dure
autant que le widget ; garder le `Connection` rendu et appeler `disconnect()`
pour l'arrêter avant.

**Des propriétés.** Une `Property<T>` prévient quand elle change. Les méthodes
`bind…` lient un widget à une propriété ; `map` et `zip` en calculent d'autres.
C'est le moyen le plus court de garder l'interface à jour.

**Des modèles.** Une `ListModel<T>` alimente `ListView` (quelques dizaines de
lignes) ou `VirtualListView` (des milliers). Modifier le modèle suffit.

**Un seul thread pour l'interface.** Un calcul long part dans un
`thread::spawn` et répond par un `channel()` ; `widget.own(rx.attach(…))` arrête
l'écoute quand le widget disparaît. Le compilateur refuse qu'un widget
change de thread.

**Le système décide de l'apparence.** On demande une intention
(`ButtonStyle::Accent`, `TextStyle::Title`, `Material::Sidebar`), pas une couleur
ni une taille. `set_look` sert quand l'application veut ses propres polices et
icônes.

**Rien n'est ignoré en silence.** Un service absent renvoie
`PlatformError::Unsupported`, et `app.capabilities().supports(…)` répond avant
d'essayer. Pendant le développement, `NATIVEUI_STRICT=1` fait échouer
l'application dès qu'une propriété n'a pas d'effet.

## 4. Exemples

`cargo run -p nativeui --example <nom>` dans le dépôt :

| Exemple | Montre |
|---|---|
| `bonjour` | la plus petite application |
| `formulaire` | champs, validation, dialogue, message éphémère |
| `arriere_plan` | calcul dans un thread, progression, annulation |
| `fenetres` | plusieurs fenêtres, un état partagé, « Enregistrer avant de fermer ? » |
| `composant` | un widget à soi, dessiné dans un `Canvas` |
| `grande_liste`, `grand_arbre` | un million de lignes ; un arbre chargé à la demande |
| `editeur` | `CodeEditorView` |
| `orbit` | une application complète : barre latérale, pages, recherche, matériaux |

`cargo run -p carnet` lance l'application de démonstration mobile sur le poste.

## 5. Limites par système

Chaque backend déclare ses limites : `app.capabilities().support(…)` donne la
raison exacte. Les principales :

| Système | Limites |
|---|---|
| Linux | aucun matériau translucide : tout reste en apparence Adwaita |
| Windows | saisie chinoise, japonaise et coréenne pas encore reliée dans un `Canvas` ; la couleur d'accent de l'utilisateur n'est jamais remplacée |
| macOS | pas de restriction connue dans l'API commune ; Liquid Glass demande macOS 26, sinon Vibrancy |
| Android | testé dans un émulateur, pas encore sur un téléphone |
| iOS | testé dans le simulateur, pas encore sur un iPhone |

## Aller plus loin

- [Vues `.nuiv` et styles `.nuis`](../vues-et-styles.md) : décrire l'interface
  dans des fichiers, avec rechargement à chaud.
- [État et événements](etat-et-evenements.md).
- [Composants personnalisés](composants.md).
- [Changer de version](migration.md).
- [Threads, canaux et grandes listes](../architecture/canaux-et-listes.md).
- [Accessibilité](../architecture/accessibilite.md).
- [Accès aux objets natifs](../architecture/extensions-natives.md).
- [Écrire un backend](ecrire-un-backend.md).
- [Ce que la version 1.x garantit](../architecture/stabilite-api.md).
