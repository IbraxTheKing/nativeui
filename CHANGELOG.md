# Journal des changements

Les règles de version sont dans
[docs/architecture/stabilite-api.md](docs/architecture/stabilite-api.md).

## Non publié

### Ajouté

- Simulateur d'iPhone dans une page web, pour Windows, Linux et macOS, sans Xcode : feature
  `devtools` et `NATIVEUI_SIMULATOR=iphone`, ou `nativeui-tools simulate` pour une seule vue
  ([ce qu'il reproduit](docs/architecture/simulateur.md)).
- Inspecteur d'une application en marche : `NATIVEUI_INSPECT` et `nativeui-tools inspect`
  ([protocole](docs/architecture/outils.md#inspecteur)).
- Interface C, pour se servir de NativeUI sans Rust : `nativeui.h`, bibliothèque
  `nativeui_c` pour Linux, Windows et macOS, exemples ([guide](docs/ffi/c.md)). Elle est
  la base des autres langages ([contrat](docs/ffi/contrat.md)). ABI 0.2, provisoire.
- C++17 au-dessus de l'interface C : `nativeui.hpp`, configuration CMake, exemples
  ([guide](docs/ffi/cpp.md)).
- Python 3.9 et plus : paquet `nativeui` sans dépendance, typé, avec propriétés,
  exceptions et asyncio ([guide](docs/ffi/python.md)). Pas encore sur PyPI.
- Java 11 et plus : classes `ax.ibr.nativeui`, exceptions, `Executor` de l'interface, paquets
  Maven ([guide](docs/ffi/java.md)). Pas encore sur Maven Central.
- Kotlin : propriétés, constructeurs à bloc, absences vérifiées, coroutines dans un paquet
  à part ([guide](docs/ffi/kotlin.md)).
- C# et .NET 8 : propriétés, événements, `async`, paquets NuGet
  ([guide](docs/ffi/csharp.md)). Pas encore sur nuget.org.
- Composants écrits en C, C++, Python, Java, Kotlin ou C# : `Canvas`, `Drawing`, événements de souris
  et de clavier ([guide](docs/ffi/composants.md)). À l'essai.
- `Application::try_new` : rend une erreur quand l'interface du système est indisponible,
  là où `new` panique.
- Vues `.nuiv` : évènements `on:click="save"` (`View::on`, `event_triggered`),
  liaisons `bind:text="user.name"` (`View::bind`, `View::bindings`), racine
  `<Window title width height>` (`View::create_window`) et attributs `design:…`
  réservés aux outils.
- `markup::register_element` : un module ou une application ajoute ses composants
  aux vues ; `View::custom` les rend avec leur type.
- `markup::elements` : ce que chaque élément d'une vue accepte.
- Crate `nativeui-tooling` et programme `nativeui-tools` : registre des composants,
  lecture et modification des vues sans perte, vérification, projets, serveur de
  langage ([docs/architecture/outils.md](docs/architecture/outils.md)).
- `nativeui-tools preview` et requête `nativeui/preview` : aperçu simulé d'une vue sur neuf
  profils (Windows, GNOME, macOS, téléphones et tablettes Android, iPhone, iPad), avec
  gestes et limites annoncées ([docs](docs/architecture/outils.md#aperçu)).
- `Component` : composants assemblés avec un état partagé, des abonnements sans boucle
  de références et une fin de vie claire.
- `WidgetExt` : `on_focus_changed`, `has_focus`, `set_focusable`, `on_destroy`,
  `is_alive`. Capacité `FocusEvents`.
- `Canvas::on_measure` et `update_measure` : la hauteur d'une vue dessinée peut suivre
  sa largeur.
- `nativeui::native::…::embed` : placer un contrôle du système dans l'interface, sur les
  cinq plateformes.
- `nativeui::print` : documents dessinés comme un `Canvas`, dialogue d'impression du
  système, export en PDF.
- `nativeui::system` : `share`, `info`, `GlobalShortcut`, `TempFile`, `TempDir`.
- `WidgetExt::set_drag_files` : glisser des fichiers vers une autre application.
- Android et iOS : fichiers glissés vers une autre application et reçus d'elle. Android :
  `system::share` accepte des fichiers (fournisseur `SharedFiles` à déclarer).
- Windows : `system::share` ouvre la feuille de partage du système (texte, adresse,
  fichiers et dossiers).
- Modules `nativeui-data`, `nativeui-charts` et `nativeui-workspace` (0.1.0), et le
  [contrat des modules tiers](docs/guides/modules.md).
- `Theme` : thèmes distribuables, un fichier `.nuis` avec un bloc `@theme`, appliqués et
  retirés à chaud ([guide](docs/guides/themes.md)). `theme::style_changed`.
- `view!`, `Container` et `WidgetExt::configure` : écrire un arbre de widgets comme il se
  lit.
- Liaisons dans les deux sens sur tous les widgets de saisie : `bind_checked`,
  `bind_text`, `bind_plain_text`, `bind_value`, `bind_current_index`, `bind_date`,
  `bind_expanded`.
- `Card::set_widget`, `StackedWidget::remove_widget`, `VirtualListView::set_row_height`.
- Styles : `@platform android` et `@platform ios`.
- `WidgetExt::accessible_info` : ce qu'un lecteur d'écran lira vraiment, pour les tests
  d'une application. Capacité `AccessibilityInspection`.
- iOS : composition du texte (japonais, chinois, coréen) dans un `Canvas`.
- Guides : [état et événements](docs/guides/etat-et-evenements.md),
  [changer de version](docs/guides/migration.md). Exemples `fenetres` (plusieurs fenêtres)
  et `mesures` (performances).
- [Contribuer](CONTRIBUTING.md), [politique de sécurité](SECURITY.md),
  [backends officiels et communautaires](docs/architecture/backends.md).
- Capacités `Printing`, `Share`, `GlobalShortcuts`, `FileDrag`.

### Modifié

- Android : les classes Java sont dans `ax.ibr.nativeui`, au lieu de `org.nativeui`. Dans le
  manifeste d'une application, remplacer `org.nativeui.NativeUiActivity` et
  `org.nativeui.library`.
- **Rupture, avant la 1.0.0** : `Receiver` n'est plus `Send`. Branché sur un autre
  thread, il ne recevait rien.
- **Rupture, avant la 1.0.0** : `Receiver::attach` et `attach_batch` rendent une
  `Connection`, à ignorer ou à garder pour annuler la réception.
- `Sender::send` sur un canal plein depuis le thread de l'interface panique avec un
  message clair, au lieu de figer l'application pour toujours.
- L'éditeur, le Markdown et les vues `.nuiv` sont des fonctionnalités Cargo de
  `nativeui` (`editor`, `markdown`, `views`), activées par défaut.
- `Application::instance` rend la même application que `Application::new`, signaux
  et identifiant compris.

### Corrigé

- Windows : l'application s'arrêtait avec sa dernière fenêtre, même après
  `set_quit_on_last_window_closed(false)`.
- Une `Property` changée par l'un de ses abonnés envoyait l'ancienne valeur aux
  suivants, après la nouvelle.
- Un abonné retiré pendant l'émission d'un signal était quand même appelé.
- `Property::observe` paniquait si la fonction changeait la propriété tout de suite.
- `Property::map` et `zip` : une source durable gardait pour toujours les propriétés
  dérivées dont plus personne ne se servait.
- GNOME : une fonction confiée au `Dispatcher` depuis le thread de l'interface
  s'exécutait au milieu du code appelant.
- `Switch::bind_checked`, `Slider::bind_value` et `NumberField::bind_value` : la valeur lue
  sur le widget ne suivait pas la propriété liée.
- `ScrollArea::set_widget` et `Expander::set_widget` ajoutaient un deuxième contenu au
  lieu de remplacer le premier.
- Une feuille de style surveillée continuait de l'être après son remplacement.
- Windows : un volet masqué dans un `Splitter` laissait un vide à sa place.
- Windows : le Narrateur lisait « bouton » sans le texte du bouton, et des lignes de liste sans nom.
- GNOME : un widget caché aux lecteurs d'écran avant son affichage restait lu.
- Windows, macOS et iOS : les états d'une vue dessinée (occupé, invalide, coché…) et son
  rôle n'étaient pas tous annoncés.
- macOS : une zone défilante, un `FlowBox`, un popover ou une fenêtre à raccourcis
  restaient en mémoire après leur destruction, et les raccourcis d'une fenêtre détruite
  pouvaient encore répondre.
- Windows : lire un texte du presse-papiers sans zéro final, posé par une autre
  application, pouvait lire au-delà de sa fin.
- macOS : la position d'un `Splitter` donnée avant son affichage pouvait être perdue.
- macOS : changer la taille d'un volet masqué pouvait le faire réapparaître.
- Windows : `bounds()` d'un texte ignorait sa taille minimale.
- macOS et Android : un changement demandé par le code (taille, défilement)
  renvoyait son événement au milieu de ce code ; il arrive au tour suivant.
- macOS : la molette et le pavé tactile au-dessus d'un `Canvas` vectoriel
  (graphique, cadran) font défiler la page, comme sur les autres systèmes.
- macOS : le contenu d'une fenêtre sans navigation (`set_navigation`) gardait une
  taille nulle à l'affichage ; il remplit la fenêtre.
- GNOME : l'accent choisi par l'application s'éclaircit dans les textes et les
  boutons tonals en thème sombre, où il était illisible.
- GNOME : les bulles d'aide des boutons de la fenêtre suivent la langue du
  système.
- Android : un `Canvas` prenait toute la place restante d'un dialogue ou d'une
  zone défilante courte, au lieu de sa taille minimale.

### Ajouté

- `MainWindow::active_changed` : la fenêtre devient ou cesse d'être active.
  `WindowFocusEvents` est maintenant déclarée par les cinq backends.
- `Connection::scoped` (déconnexion en fin de portée), `Connection::new` (libérer une
  ressource avec un widget).
- `SendError` et `TrySendError` implémentent `Error` ; `TrySendError::into_inner`.
- Exemple `bas_niveau` : le Core et un backend, sans la façade.
- `Label::set_elided` : une ligne coupée par « … », sans largeur propre, pour des
  colonnes alignées quel que soit leur contenu (tous les systèmes).
- `ScrollArea::scroll_to` ; icône `StandardIcon::Cloud`.
- Windows : `tools/windows/autonome.py` livre WinUI à côté de l'application, réduit
  à ce dont NativeUI se sert : plus de Windows App Runtime à installer.
- iOS : `AdaptiveTabs::use_system_bar`, la barre d'onglets du système : en verre
  et flottante depuis iOS 26, en haut d'un iPad depuis iOS 18, avec un bouton de
  recherche à part (`set_search`). Retoucher l'onglet affiché ramène à son
  premier écran. Le contenu passe sous les barres : classe native `edge-to-edge`
  d'une `ScrollArea`, et `SafeArea::sides`.
- iOS : classe native `cover` d'une image (remplit sa place sans s'étirer),
  `group-first|middle|last` d'une carte, coins à courbure continue, et teinte
  d'une carte en verre.
- **Balayage à deux doigts sur le pavé tactile** pour revenir ou avancer d'une
  page : `MainWindow::set_swipe_pages` et `swiped` (aussi sur
  `StackedWidget`), capacité `SwipeNavigation`. La page suit les doigts sous
  GNOME (`AdwSwipeTracker`) et macOS (`trackSwipeEvent`), une flèche sort du
  bord sous Windows, comme dans Edge ; le geste s'annule en revenant sur ses
  pas. Les boutons « précédent » et « suivant » d'une souris font de même
  (GNOME, Windows).
- Transitions entre pages propres à chaque système : la page de détail recouvre
  la précédente (GNOME, macOS), glissement Fluent (Windows) ; repli animé de la
  barre latérale sur macOS ; fond des cartes cliquables au survol et à l'appui
  (Windows). Rien ne bouge si l'utilisateur a réduit les animations.
- `WidgetExt::set_background` : la couleur du fond d'un widget, comme
  `set_foreground` pour le texte.
- Android : les mouvements de Material 3. Une carte ou une ligne touchée
  s'agrandit jusqu'à devenir la page qu'elle ouvre, et y rentre au retour ;
  sinon axe partagé, et fondu entre onglets. Rien ne bouge si l'utilisateur a
  coupé les animations.
- Android : **Material 3 Expressive**, avec
  `window.add_native_class("expressive")` : coins qui se resserrent sous le
  doigt, titres gras, groupes de boutons liés, listes groupées, barre de
  navigation flottante. Classes `medium` (bouton de 56 dp), `headline` (grand
  titre qui défile, repris par la barre du haut), `shape-tl|tr|bl|br` et
  `group-first|middle|last` (coins d'une boîte).
- `MainWindow::set_actions` et `disable_search` : barre d'outils propre à
  chaque écran.

## 1.0.0-rc.2

### Modifié

- **Android : Material 3.** Couleurs de l'utilisateur (Android 12 et plus
  récent) réparties en rôles, sinon palette calculée depuis l'accent ; échelle
  de texte ; boutons pleins, tonals, à contour et de texte de 40 dp ; champs à
  contour ; interrupteurs, curseurs, listes, cartes et dialogues aux mesures de
  Material ; messages brefs en « snackbar ». `AdaptiveTabs` devient une barre
  de navigation de 80 dp. Toujours sans dépendance.

### Corrigé

- Android : `on_click` d'un `Canvas` n'était jamais appelé au toucher.
- `AdaptiveTabs` reste en bas sur un téléphone en paysage : la colonne y cachait
  les dernières destinations.

### Ajouté

- Android : la classe native `fab` fait d'un `PushButton` un bouton flottant.

## 1.0.0-rc.1

Première version candidate. Avant elle, NativeUI était en 0.1.0 et se prenait
directement depuis le dépôt.

### Ajouté

- Cinq systèmes avec le même code : Linux (GTK 4), Windows (WinUI 3), macOS
  (AppKit), Android et iOS (UIKit).
- `WidgetExt::set_focus`, `set_maximum_width`, `add_native_class` ;
  `TreeView::set_selected` et `selected`.
- `nativeui_platform::report_unhandled` : un backend signale une variante qu'il
  ne connaît pas encore.
- Guides : démarrer, écrire un composant, écrire un backend. Exemples
  `bonjour`, `formulaire`, `composant`, `arriere_plan`.
- Documentation de tous les éléments publics.
- Licence MIT, au choix avec Apache 2.0 (déjà annoncée dans `Cargo.toml`, le
  texte manquait).
- Paquets joints automatiquement à chaque release GitHub.
- Version minimale de Rust déclarée : 1.85.

### Corrigé

- Linux : `Application::locale()` rend « fr-FR », comme ailleurs, et non
  « fr_FR.UTF-8 ».

### Déprécié

Les anciens noms fonctionnent jusqu'à la 2.0.

| Avant | Après | Raison |
|---|---|---|
| `grab_focus()` | `set_focus()` | même nom que `Canvas` et `CodeEditorView` |
| `set_max_width()` | `set_maximum_width()` | même forme que `set_minimum_size` |
| `add_style_class()` | `add_native_class()` | à ne pas confondre avec `add_class`, qui vise les feuilles `.nuis` |
| `TreeView::select()` | `TreeView::set_selected()` | même vocabulaire que les autres vues |
| `KeyCode` | `Key` | un seul nom |

### Incompatible

Ces énumérations sont maintenant `#[non_exhaustive]` : un `match` doit avoir une
branche `_`. C'est ce qui permettra d'y ajouter des variantes dans la 1.x.

`StandardIcon`, `Key`, `DrawOp`, `Paint`, `TextStyle`, `ButtonStyle`, `Tone`,
`GlassStyle`, `VibrancyKind`, `NativeMaterial`, `FontFamily`, `FontWeight`,
`CursorShape`, `MouseButton`, `StackTransition`, `Easing`, `MenuEntry`,
`PlatformError`, `Material`, `StyleValue`, `AnyWidget`, `markdown::Block`,
`nativeui_mobile::Gesture`, `editor::Motion`, `editor::TokenKind`.

Changements des phases précédentes : [phase 1](docs/architecture/feuille-de-route.md#changements-incompatibles-phase-1).
En phase 4, `ListChange`, `RowState` et `TreeRowState` sont devenus
`#[non_exhaustive]` et `UiEvent` a reçu `TextPreedit`.
