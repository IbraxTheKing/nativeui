# Backend iOS et iPadOS

`nativeui-backend-uikit` : composants UIKit, iOS 17 ou plus récent, par les
crates `objc2`. Aucun fichier Swift ni Objective-C. Contrat commun :
[mobile.md](mobile.md).

**État : `Starts`.** Dans le simulateur d'iPhone, en CI : la suite de conformité
passe, et `demos/carnet` démarre et s'affiche. Personne ne l'a encore parcourue
à la main, et aucun iPhone ni iPad réel n'a servi. Sur un Mac avec Xcode :

```sh
rustup target add aarch64-apple-ios-sim
NATIVEUI_CONFORMANCE=1 cargo test -p nativeui-backend-uikit --target aarch64-apple-ios-sim --test conformite
cargo run -p carnet --target aarch64-apple-ios-sim
```

`tools/ios/simulateur.sh`, appelé par cargo, met le programme dans une
application, démarre un iPhone simulé au besoin, installe et lance.

## Organisation

| Fichier (`src/uikit/`) | Rôle |
|---|---|
| `app.rs` | `launch`, délégués d'application et de scène, clavier |
| `mod.rs` | état du backend, événements différés, pose des vues |
| `window.rs` | fenêtre, barre de navigation, volet, dialogue, bulle |
| `widgets.rs`, `props.rs`, `rows.rs` | création, propriétés, listes et arborescences |
| `canvas.rs`, `keys.rs` | surface de dessin, contacts bruts, clavier physique |
| `services.rs` | services du système, permissions |
| `../layout.rs` | mise en page, en Rust pur |

**Mise en page.** Auto Layout ne sait pas exprimer simplement les règles de
NativeUI (expansion, texte qui dépend de la largeur, colonnes partagées).
`layout.rs` calcule les cadres ; UIKit ne donne que la taille naturelle de
chaque contrôle (`sizeThatFits`).

**Boucle.** `UIApplicationMain` ne rend jamais la main.
`nativeui_mobile::launch(app)` le lance, et `app` est appelée quand la scène
est prête. `Application::exec` rend alors la main tout de suite.

**Scènes.** iOS peut détruire la scène d'une application en arrière-plan et en
recréer une : les fenêtres y sont rattachées, l'application n'est pas rappelée.

## Correspondances

| NativeUI | UIKit |
|---|---|
| Fenêtre | `UIWindow` + `UINavigationController` (titre, retour, actions, recherche) |
| Barre latérale | volet ; permanente à partir de 840 points |
| Barre de menus | bouton « … » de la barre, raccourcis `UIKeyCommand` |
| Dialogue | feuille ; ses boutons dans la barre |
| Bouton | `UIButtonConfiguration` ; Liquid Glass à partir d'iOS 26 |
| Case à cocher | bouton à symbole : iOS n'a pas de case |
| Liste déroulante | menu natif |
| `PopupMenu` demandé par le code | feuille d'actions : UIKit n'ouvre un menu que sous le doigt |

## Onglets et bord à bord

`AdaptiveTabs::use_system_bar(&window)` prend `UITabBarController` (`UITab` depuis
iOS 18, `UITabBarItem` avant). La page est **une** vue : elle passe d'un onglet à
l'autre, et `StackedWidget` garde l'état de chaque destination. La fenêtre a
alors la classe native `tabs` : le contenu occupe tout l'écran, les cartes sont
blanches sur fond groupé, et une `ScrollArea` de classe `edge-to-edge` reçoit
comme marge ce que la barre du haut et les onglets recouvrent d'elle (`bleed-top` en plus :
le contenu commence tout en haut de l'écran, pour une photo d'en-tête).

Le verre demande iOS 26 **et** un programme lié avec le SDK d'iOS 26 (Xcode 26) ;
sinon, le flou du système.

## Dans un projet Xcode

En Rust ; pour Swift, C#, C et C++, voir [docs/ffi/mobile.md](../ffi/mobile.md).

Compiler le binaire avec `cargo build --release --target aarch64-apple-ios`
dans une phase de script, et le copier comme exécutable de l'application.
L'`Info.plist` doit contenir `UIApplicationSceneManifest` et une phrase
d'explication par autorisation demandée : modèle dans `tools/ios/Info.plist`.
La signature et l'envoi à l'App Store restent l'affaire de Xcode.

## Limites

| Sujet | État |
|---|---|
| Composition IME dans un `Canvas` | `UITextInput` : seule la composition en cours est montrée au clavier, le texte reste à l'application. Essayée dans le simulateur, pas encore au doigt avec un vrai clavier japonais ou coréen |
| Dialogues de fichiers | ouverture d'une copie ; ni dossier ni enregistrement |
| `Application::quit` | sans effet : Apple refuse qu'une application se ferme elle-même |
| `DatePicker` | montre toujours une date, même quand la valeur est `None` |
| Plusieurs scènes (iPad) | une seule |
| Glisser-déposer | fichiers reçus (une **copie**) et envoyés ; pas les lignes d'une liste. Essayé dans le simulateur sans doigt |
| Corbeille | `Unsupported` |
