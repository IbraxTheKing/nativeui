# NativeUI

Librairie Rust pour créer des fenêtres **100 % natives** (pas de web, pas
de rendu maison) à partir d'**une seule** description d'interface, via une
API inspirée de Qt. Chaque fenêtre suit automatiquement les **codes de
design de son système**.

| OS      | Toolkit                       | État |
|---------|-------------------------------|------|
| Linux   | GTK 4 + libadwaita            | ✅ suite de conformité en CI, captures ci-dessous |
| Windows | WinUI 3 (App SDK 2.7)         | ✅ suite de conformité en CI |
| macOS   | AppKit                        | ✅ suite de conformité en CI |
| Android | composants du framework (11+) | 🧪 testé dans un émulateur, pas encore sur un téléphone |
| iOS     | UIKit (17+)                   | 🧪 suite de conformité dans le simulateur, pas encore sur un iPhone |

Version **1.0.0-rc.2** : l'API est figée, [ce qu'elle garantit est écrit](docs/architecture/stabilite-api.md).
Changements : [CHANGELOG.md](CHANGELOG.md).

## Commencer

```sh
cargo add nativeui --git https://github.com/IbraxTheKing/nativeui
```

Ajouter `--tag <étiquette>` pour rester sur une
[version publiée](https://github.com/IbraxTheKing/nativeui/releases).

```rust
use nativeui::prelude::*;

fn main() {
    let app = Application::new("org.exemple.bonjour");
    let window = MainWindow::new();
    window.set_window_title("Bonjour");
    window.set_central_widget(&Label::styled("Bonjour !", TextStyle::Title));
    window.show();
    app.exec();
}
```

- [Démarrer](docs/guides/demarrage.md) : installation par système, idées à
  connaître, exemples, limites.
- [État et événements](docs/guides/etat-et-evenements.md) ·
  [Écrire un composant](docs/guides/composants.md) ·
  [Services du système](docs/guides/services.md) ·
  [Écrire un module](docs/guides/modules.md) ·
  [Thèmes](docs/guides/themes.md) ·
  [Écrire un backend](docs/guides/ecrire-un-backend.md) ·
  [Changer de version](docs/guides/migration.md) ·
  [Vues et styles](docs/vues-et-styles.md) ·
  [Architecture](docs/architecture/)
- Sans Rust : NativeUI en [C](docs/ffi/c.md), en [C++](docs/ffi/cpp.md), en [Python](docs/ffi/python.md), en [Java](docs/ffi/java.md), en [Kotlin](docs/ffi/kotlin.md) et en [C#](docs/ffi/csharp.md), ses propres [composants](docs/ffi/composants.md) sans Rust, et le [contrat](docs/ffi/contrat.md) pour les
  autres langages.
- [Contribuer](CONTRIBUTING.md) · [Signaler une faille](SECURITY.md)
- Référence de l'API : `cargo doc --open -p nativeui`.

![GNOME — barre latérale](docs/screenshots/gnome-01-sidebar.png)
![GNOME — barre latérale masquée](docs/screenshots/gnome-02-sidebar-masquee.png)

## Une description, trois conventions

```rust
window.add_page(NavItem::new("overview", "Vue d'ensemble", StandardIcon::Dashboard), &overview);
window.add_footer_page(NavItem::new("settings", "Paramètres", StandardIcon::Settings), &settings);
window.add_action(&Action::new("add", "Ajouter").with_icon(StandardIcon::Add));
window.enable_search("Rechercher…");
```

| Élément            | Windows 11 (WinUI 3)                       | macOS (AppKit)                                     | GNOME (libadwaita)                         |
|--------------------|--------------------------------------------|----------------------------------------------------|--------------------------------------------|
| Barre latérale     | `NavigationView`                           | `NSSplitViewController` + source list              | `AdwOverlaySplitView` + `.navigation-sidebar` |
| Bouton de bascule  | ☰ dans la barre de titre → mode **compact** (icônes) | `toggleSidebar` dans la toolbar → **masquée** | `sidebar-show` dans la header bar → **masquée** |
| Matériau sidebar   | Mica Alt                                   | Liquid Glass flottant (26) / Vibrancy (≤ 15)       | aucun (fond Adwaita)                        |
| Titre de page      | en-tête de `NavigationView`                | titre de fenêtre + sous-titre                      | titre de la header bar du contenu           |
| Actions            | barre de titre / `CommandBar`              | `NSToolbarItem` à droite                           | boutons de header bar                       |
| Recherche          | `AutoSuggestBox` dans la barre de titre    | `NSSearchToolbarItem`                              | loupe + `GtkSearchBar` (Ctrl+F)             |
| Fenêtre étroite    | pane en superposition                      | sidebar repliée                                    | superposition sous 600 sp                   |
| Couleur d'accent   | celle du système                           | celle de l'utilisateur (jamais forcée)             | personnalisable par l'app                   |

## Matériaux : uniquement ceux qui existent

On exprime une intention ; la couche métier choisit le matériau **réel**
de la plateforme. Rien n'est émulé : sous GNOME, qui n'a pas de matériau
système, tout reste en apparence Adwaita.

| Intention    | macOS 26           | macOS ≤ 15         | Windows 11 | Windows 10 | GNOME |
|--------------|--------------------|--------------------|------------|------------|-------|
| `Glass`      | Liquid Glass       | Vibrancy           | Acrylic    | Acrylic    | Solid |
| `ClearGlass` | Liquid Glass Clear | Vibrancy HUD       | Acrylic    | Acrylic    | Solid |
| `Surface`    | Solid              | Solid              | Mica       | Solid      | Solid |
| `Sidebar`    | Liquid Glass       | Vibrancy Sidebar   | Mica Alt   | Acrylic    | Solid |

Règle commune aux trois guides de style : le verre est réservé à la couche
**navigation / flottante** (barres, panneaux posés sur le contenu). Les
cartes de contenu (`Card::new()`) prennent le style standard de l'OS.

## Architecture N-Tier

```
nativeui                 API façon Qt : Application, MainWindow, Action, layouts, widgets, ListView<T>, Timer
   │
nativeui-core            Métier : Signal / Property / ListModel, arbre de widgets, routage d'événements,
   │                     résolution des matériaux, pages & navigation — aucune ligne spécifique à un OS
   │
nativeui-platform        Contrats : Mutation, Prop, UiEvent, NavItem, ToolbarAction, Capabilities, trait Backend
   │
nativeui-backend-gtk  │  nativeui-backend-appkit  │  nativeui-backend-winui  │  nativeui-backend-android  │  nativeui-backend-uikit
```

Le métier émet des `Mutation`, les backends les appliquent sur les vrais
widgets et remontent des `UiEvent`. Un backend ne connaît que les contrats.
Un événement natif émis *pendant* l'application d'une mutation est différé
à la boucle suivante : jamais de ré-entrance dans la couche métier.

### Grandes listes et canaux

`VirtualListView` n'a de widgets que pour les lignes visibles et les recycle
au défilement (1 000 000 d'éléments, quelques dizaines de widgets : exemple
`grande_liste`) ; `VirtualTreeView` fait de même pour un arbre dont les
enfants sont chargés au premier dépliage (exemple `grand_arbre`).
`ListWidget` et `TreeView` natifs ne reconstruisent que les lignes qui
changent. Les canaux vers le thread UI existent en version non
bornée, bornée (backpressure), « dernière valeur » et par lots ; ils
s'arrêtent avec le widget qui les écoute. Voir
[docs/architecture/canaux-et-listes.md](docs/architecture/canaux-et-listes.md).

### Accessibilité, conformité, CI

Rôle, nom, description, étiquette, états, régions vivantes et annonces
(`set_accessible_name`, `set_accessible_role`, `app.announce(…)`), traduits
vers AT-SPI, UI Automation et NSAccessibility. Une suite de conformité
commune (`nativeui-conformance`) pilote chaque backend réel ; la CI la lance
sur les cinq systèmes. Voir
[accessibilite.md](docs/architecture/accessibilite.md) et
[conformite.md](docs/architecture/conformite.md).

### Éditeur de code et extensions natives

`CodeEditorView` : lignes virtualisées, plusieurs curseurs, annulation,
coloration, diagnostics, annotations (exemple `editeur`). Son moteur,
`nativeui-editor`, ne dépend d'aucun toolkit. `nativeui::native` donne accès
aux objets GTK, WinUI, AppKit, Android ou UIKit derrière un widget. Voir
[editeur-de-code.md](docs/architecture/editeur-de-code.md),
[extensions-natives.md](docs/architecture/extensions-natives.md) et
[stabilite-api.md](docs/architecture/stabilite-api.md).

### Mobile

`nativeui-mobile` : pile d'écrans, onglets adaptatifs, gestes, zones sûres,
clavier virtuel, point d'entrée commun. `demos/carnet` tourne avec le même code
sur Android, iOS et desktop : `cargo run -p carnet`. Voir
[mobile.md](docs/architecture/mobile.md), [android.md](docs/architecture/android.md)
et [ios.md](docs/architecture/ios.md).

### Capacités, erreurs explicites, cycle de vie

Aucune fonctionnalité indisponible n'est ignorée en silence : chaque backend
déclare ses capacités (`app.capabilities().supports(Capability::NativeBlur)`),
les services du système renvoient `PlatformResult` (`Unsupported` ou
`Failed`), et une propriété inapplicable est signalée
(`NATIVEUI_STRICT=1` pour en faire une erreur). Voir
[docs/architecture](docs/architecture/) : [couches](docs/architecture/couches.md),
[fiche technique](docs/architecture/fiche-technique.md),
[feuille de route](docs/architecture/feuille-de-route.md), capacités, cycle de vie
et threads.

## Vues `.nuiv` et styles `.nuis`

Une interface peut aussi se décrire en fichiers : une **vue** `.nuiv`
(balisage des widgets natifs, comme XAML ou un `.ui` de Qt) et une **feuille
de style** `.nuis` qui règle leurs propriétés natives (marges, typographie et
tons du système, matériau…), avec blocs `@platform` / `@scheme dark`, thèmes
en couches et rechargement à chaud (`NATIVEUI_HOT_RELOAD=1`). Rien n'est
dessiné par NativeUI : chaque élément reste un contrôle de l'OS.

```xml
<HBox id="status-bar"><Label id="branch"/><Spacer/><Label id="position" class="dim"/></HBox>
```

```css
#status-bar { spacing: 12; margin: 0 8; }
#status-bar Label { text-style: caption; }
.dim { tone: dim; }
```

```rust
let view = View::from_source(nativeui::include_ui!("ui/status.nuiv"))?;
let branch: Label = view.get("branch");
```

Référence complète : [docs/vues-et-styles.md](docs/vues-et-styles.md).

## Widgets

`Label`, `Badge`, `PushButton`, `LineEdit` (normal, `password()`,
`search()`), `TextEdit`, `Switch`, `ProgressBar`, `ComboBox`,
`SegmentedControl`, `ListWidget`, `ImageView`, `Icon`, `Separator`,
`Card`, `ScrollArea`, `StackedWidget`, `VBoxLayout`, `HBoxLayout`,
`GridLayout`, `ListView<T>`, `MainWindow` (+ `Action`, pages, recherche).

### Texte riche et Markdown (sans moteur web)

`RichText` : paragraphe en lecture seule, sélectionnable, avec gras,
italique, barré, code en ligne et liens (`TextSpan`). `Markdown` : texte
Markdown dessiné avec ces paragraphes, des cartes pour les blocs de code
(bouton Copier et actions de l'application), des grilles pour les tableaux.
Les mises à jour en flux (réponse d'un modèle) ne recréent que le dernier
bloc. La police du code vient de `Look::mono_font`.

| Contrôle   | Windows 11 (WinUI 3)                          | macOS (AppKit)                                | GNOME (libadwaita)            |
|------------|-----------------------------------------------|-----------------------------------------------|-------------------------------|
| `RichText` | `TextBlock` + `Inlines` (`Bold`, `Italic`, `Hyperlink`), sélection native | `NSTextField` à texte attribué, sélectionnable | `GtkLabel` à balisage Pango, sélectionnable |

### Atelier (IDE, éditeurs)

| Élément         | Windows 11 (WinUI 3)                         | macOS (AppKit)                                  | GNOME (libadwaita)                         |
|-----------------|----------------------------------------------|-------------------------------------------------|--------------------------------------------|
| `Splitter`      | `Grid` + poignée déplaçable (curseur ↔/↕)    | `NSSplitView` (séparateur fin)                  | `GtkPaned`                                 |
| `TabWidget`     | `TabView`                                    | barre d'onglets « recessed » + `NSTabView`      | `AdwTabBar` + `AdwTabView`                 |
| `Menu` + raccourcis | `MenuBar` sous la barre de titre, `KeyboardAccelerator` | barre de menus, `keyEquivalent` (⌘)   | menu principal ☰, `GtkShortcutController` |
| `Canvas`        | `UserControl` + `Canvas` XAML (`TextBlock` DirectWrite, éléments recyclés) | `NSView` dessinée (Core Text)   | widget GSK + Pango, `GtkIMMulticontext` |
| `clipboard`     | presse-papiers Win32 (texte Unicode)         | `NSPasteboard`                                  | `GdkClipboard`                             |

```rust
let save = Action::new("file.save", "Enregistrer").with_shortcut("Primary+S"); // Ctrl / ⌘
window.set_menu_bar(&[Menu::new("Fichier").action(&save)]);

let split = Splitter::new(Orientation::Horizontal);
split.set_start(&explorer);
split.set_end(&editors);
split.set_position(280);          // largeur du volet gardé (début par défaut)

let editors = TabWidget::new();
let i = editors.add_tab(&editor, "main.rs");
editors.set_tab_modified(i, true);
editors.close_requested().connect(move |i| { /* proposer d'enregistrer, puis remove_tab */ });

// Vue dessinée par l'application (éditeur de code, terminal) : rendu et
// saisie natifs, dessin décrit par une liste d'opérations.
let canvas = Canvas::new();
canvas.set_font(CanvasFont { family: FontFamily::Monospace, size: 14.0 });
canvas.capture_shortcuts(&["Primary+Z", "Primary+Left"]); // les autres vont aux menus
canvas.text_input().connect(move |text| { /* insérer */ });
canvas.draw(vec![DrawOp::Text { x: 8.0, y: 0.0, text: "fn main() {}".into(), color, bold: false, italic: false }]);
```

Le `Canvas` remonte la taille, les dimensions de la police (`CanvasMetrics`),
le thème sombre/clair et l'accent du système, souris (nombre de clics de
l'OS), molette en pixels, touches et texte saisi (accents, AltGr, touches
mortes). Limite actuelle : la composition des méthodes de saisie CJK n'est
reliée que sous GNOME et macOS, pas encore sous Windows.

### Modules

Des crates à part, à ajouter selon les besoins :

- `nativeui-data` : `Table` (colonnes, tri, sélection, virtualisée), `SortFilter`, `Resource` ;
- `nativeui-charts` : `Chart` en lignes, aires, barres et barres empilées, au clavier et aux
  lecteurs d'écran aussi ;
- `nativeui-workspace` : `Workspace`, documents en onglets, panneaux, disposition enregistrée.

[Écrire le sien](docs/guides/modules.md).

### Formulaires, retours, bulles

| Widget          | Windows 11 (WinUI 3)                         | macOS (AppKit)                                  | GNOME (libadwaita)                         |
|-----------------|----------------------------------------------|-------------------------------------------------|--------------------------------------------|
| `Slider`        | `Slider`                                     | `NSSlider`                                      | `GtkScale`                                 |
| `NumberField`   | `NumberBox` (flèches en ligne)               | `NSTextField` + `NSStepper`                     | `GtkSpinButton`                            |
| `CheckBox`      | `CheckBox`                                   | `NSButton` case à cocher                        | `GtkCheckButton`                           |
| `DatePicker`    | `CalendarDatePicker`                         | `NSDatePicker`                                  | bouton + `GtkCalendar` en bulle            |
| `Expander`      | `Expander`                                   | triangle de divulgation                         | `AdwExpanderRow`                           |
| `TreeView`      | `ListView` en retrait, chevrons, glisser-déposer | `NSTableView` en retrait, glisser-déposer   | `GtkListView` + `GtkTreeListModel`         |
| `FlowLayout`    | `Grid` disposée en lignes repliées           | lignes `NSStackView` refaites à la largeur      | `GtkFlowBox`                               |
| `Overlay`       | `Grid` à une cellule                         | `NSView` superposée                             | `GtkOverlay`                               |
| `InfoBar`       | `InfoBar`                                    | `NSBox` teintée                                 | `AdwBanner` / bandeau                      |
| `Spinner`       | `ProgressRing`                               | `NSProgressIndicator` tournant                  | `AdwSpinner`                               |
| `Dialog`        | `ContentDialog` à contenu libre              | feuille (`beginSheet`)                          | `AdwDialog`                                |
| `Popover`       | `Flyout`                                     | `NSPopover`                                     | `GtkPopover`                               |
| message éphémère (`MainWindow::toast`) | `InfoBar` en bas de fenêtre | bandeau en bas de fenêtre                 | `AdwToast`                                 |
| menus contextuels, boutons à menu | `MenuFlyout` (icônes, coches, rouge) | `NSMenu`                                  | `GtkPopoverMenu`                           |

`Canvas` dessine aussi des tracés vectoriels (`Drawing` : chemins, arcs,
dégradés linéaires, tirets, découpes, texte aligné) : `XamlReader` +
`Path` sous WinUI, `NSBezierPath` / `NSGradient` sous AppKit, Cairo sous
GTK. `MainWindow` gagne le bouton Retour, les raccourcis de fenêtre, les
entrées de navigation à menu (compte) avec sous-titre et avatar. Les
services `Application::appearance()` (thème, accent, animations réduites,
contraste élevé), `open_url`, `notify` (centre de notifications) et
`locale` sont fournis par chaque système.

Sous Windows, les interfaces absentes des liaisons générées (`Slider`,
`NumberBox`, `CalendarDatePicker`, `Expander`, `InfoBar`, `Flyout`,
notifications…) sont décrites à la main dans `src/bindings_ext.rs`, au
même format minimal, par `tools/handbind/gen.py` (IID et ordre des tables
virtuelles repris des métadonnées publiées).

## Animations

Chaque backend garde les transitions de son système, et toutes se coupent
quand l'utilisateur réduit les animations :

| Transition              | Windows (WinUI 3)                        | macOS (AppKit)                         | GNOME (libadwaita)              |
|-------------------------|------------------------------------------|----------------------------------------|---------------------------------|
| Changement de page      | entrée Fluent (fondu + glissement)       | immédiat, comme les apps Apple         | fondu enchaîné (`GtkStack`)     |
| Barre latérale          | `NavigationView`                         | `NSSplitView`                          | `AdwOverlaySplitView`           |
| Liste vivante (`ListView<T>`) | ajout/retrait + glissement des voisins | fondu + voisins qui glissent           | fondu                           |
| Interrupteurs, boutons… | natifs                                   | natifs                                 | natifs                          |

## Contenu dynamique

* `Property<T>` (`bind`, `map`, `zip`), `ListModel<T>` + `ListView<T>`
  (mises à jour ligne par ligne, filtre), `Timer`, `channel()` pour les
  threads de travail. Les liaisons meurent avec leur widget.

## Travailler sur NativeUI

```sh
# Linux
sudo apt install libgtk-4-dev libadwaita-1-dev librsvg2-common
cargo run -p nativeui --example orbit

# macOS (Xcode Command Line Tools)
cargo run -p nativeui --example orbit
ORBIT_SIDEBAR=hidden cargo run -p nativeui --example orbit

# Windows 10 1809+ / 11 (Rust MSVC + Windows App Runtime 2.7, voir
# crates/nativeui-backend-winui/README.md)
cargo run -p nativeui --example orbit

cargo test
# Vérifier le backend AppKit depuis Linux :
cargo check -p nativeui-backend-appkit --features gnustep-typecheck
# Vérifier le backend WinUI depuis Linux :
rustup target add x86_64-pc-windows-msvc
cargo check -p nativeui --examples --target x86_64-pc-windows-msvc
```

Capture de n'importe quelle application NativeUI :
`NATIVEUI_AUTO_SCREENSHOT=capture.png` (première fenêtre, après 3 s).

Capture d'Orbit : `NATIVEUI_SCREENSHOT=capture.png` (variables `ORBIT_PAGE`,
`ORBIT_SIDEBAR=hidden`). `tools/present.py` pose la capture sur un fond
neutre (coins arrondis, ombre) sans toucher au contenu de la fenêtre.

Avant une pull request :

```sh
cargo test --workspace --exclude nativeui-backend-winui --exclude nativeui-backend-appkit
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p nativeui -p nativeui-mobile  # tout élément public est documenté
tools/verifier_api.sh   # aucune rupture de l'API (cargo install cargo-semver-checks)
```

### Publier une version

Créer une release sur GitHub, depuis `main`, avec la version comme étiquette :
`1.1.0`, `v1.1.0` ou `1.1-rc.1` (trois nombres au plus, un zéro remplace ceux qui
manquent). Le workflow [Release](.github/workflows/release.yml) y joint les
sources à cette version, les crates, la documentation de l'API et les sommes de
contrôle. Reporter ensuite la version dans `Cargo.toml` si elle a changé : c'est
elle que voit une dépendance `git`.

## Licence

Au choix : [MIT](LICENSE-MIT) ou [Apache 2.0](LICENSE-APACHE). Sauf mention
contraire, une contribution est proposée sous ces deux licences.
