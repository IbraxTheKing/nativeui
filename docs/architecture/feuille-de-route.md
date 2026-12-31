# Feuille de route de NativeUI

Ordre des travaux de la [fiche technique](fiche-technique.md), qui donne l'état de
chaque point. ✅ fait · ◐ en partie · ☐ à faire.

## Phase 1 — Stabilisation de l'architecture

- ✅ Responsabilités des couches : [couches.md](couches.md), dépendances vérifiées en
  CI, parties facultatives de `nativeui`.
- ✅ Core et Platform consolidés : signaux et propriétés sans valeur périmée, canaux
  annulables, durées de vie explicites.
- ✅ Contrats des backends uniformes : fenêtre active sur les cinq systèmes, ordre et
  absence de ré-entrance vérifiés partout.
- ✅ Incohérences documentaires corrigées ; les tableaux de capacités et de conformité
  sont comparés au code en CI.
- ✅ Cycle de vie et threads : ordre de destruction, annulation, `Send` et `!Send`
  ([cycle-de-vie-et-threads.md](cycle-de-vie-et-threads.md)).
- ✅ Tests fondamentaux : destruction, concurrence, surcharge, erreurs, annulation ;
  24 cas de conformité à cette étape.

## Phase 2 — Extensibilité

- ✅ API des composants personnalisés : cycle de vie (`Component`), mesure, focus, vues
  natives ([guide](../guides/composants.md), [règles](mise-en-page.md)).
- ✅ Modules officiels : `nativeui-data`, `nativeui-charts`, `nativeui-workspace`.
- ✅ Services manquants : impression, raccourcis globaux, fichiers temporaires,
  partage, fichiers glissés vers une autre application, informations système
  ([guide](../guides/services.md)).
- ✅ Contrat des modules tiers ([guide](../guides/modules.md)).
- ✅ Thèmes distribuables, dimensions et couleurs propres aux composants
  ([guide](../guides/themes.md)).
- ✅ API déclarative en Rust : `view!`. Liaisons uniformes sur les widgets de saisie.

## Phase 3 — Multiplateforme et accessibilité

- ✅ Backends desktop consolidés : `unsafe` relu, fuites corrigées, performances mesurées.
- ✅ Android et iOS : cycle de vie, composition du texte dans un `Canvas`.
- ◐ Accessibilité renforcée : ✅ arbres produits relus en CI ; ☐ essais avec les lecteurs
  d'écran.
- ☐ Essais sur du matériel réel.

## Phase 4 — Écosystème public

- ◐ Crates : publication [prête et essayée à blanc](../publication.md) ; la décision reste à
  prendre.
- ✅ Documentation et exemples complets, guides de contribution.
- ✅ Modules et backends de la communauté : règles et conditions écrites.
- ✅ Compatibilité à long terme : [règles](stabilite-api.md) vérifiées en CI,
  [guide de migration](../guides/migration.md).

## Autres langages

NativeUI depuis C, C++, Python, Java, Kotlin, C# et Swift, sur un seul contrat C
([docs/ffi](../ffi/contrat.md)). Ces phases ont leur propre numérotation.

- ✅ 1, contrat FFI : handles, propriété, mémoire, chaînes, erreurs, rappels, threads,
  version de l'ABI ([contrat](../ffi/contrat.md), [versions](../ffi/versions.md)).
- ✅ 2, liaison C : `nativeui.h`, bibliothèques pour Linux, Windows et macOS, exemples,
  13 scénarios de conformité ([guide](../ffi/c.md)). ABI provisoire.
- ✅ 3, C++17 : `nativeui.hpp`, objets et destructeurs, exceptions, rappels typés, paquet
  CMake, mêmes scénarios de conformité ([guide](../ffi/cpp.md)).
- ✅ 4, Python : `ctypes`, propriétés, exceptions, asyncio, paquet essayé mais non publié
  ([guide](../ffi/python.md)). Java : JNI, `AutoCloseable`, exceptions, `Executor`, paquets
  Maven essayés mais non publiés ([guide](../ffi/java.md)). Kotlin : propriétés,
  constructeurs à bloc, coroutines ([guide](../ffi/kotlin.md)) ; Multiplatform étudié, pas
  commencé.
- ✅ 5, C# : P/Invoke et `SafeHandle`, événements, `async`, paquets NuGet essayés mais non
  publiés ([guide](../ffi/csharp.md)).
- ✅ Swift, hors de la numérotation : paquet SwiftPM, `@MainActor`, `async` sur la boucle de chaque
  système, paquets essayés ([guide](../ffi/swift.md)).
- ◐ 6, composants personnalisés depuis les autres langages : protocole étudié et essayé
  dans les sept langages, limites par langage ([composants](../ffi/composants.md)). Reste à
  l'éprouver sur un vrai composant.

- ◐ Applications Android et iOS sans Rust ([guide](../ffi/mobile.md)) : ✅ Java, Kotlin, C et C++
  sous Android, C et C++ sur iOS ; ☐ Swift sur iOS, C# sur les deux, téléphones réels.

## Version 1.0

- ✅ API figée et versionnée : règles, dépréciations, énumérations extensibles ([stabilite-api.md](stabilite-api.md)).
- ✅ Chaque élément public documenté, vérifié en CI.
- ✅ Compatibilité de l'API vérifiée en CI (`tools/verifier_api.sh`), ainsi que Rust 1.85.
- ✅ Guides : [démarrer](../guides/demarrage.md), [composants](../guides/composants.md), [écrire un backend](../guides/ecrire-un-backend.md) ; [journal des changements](../../CHANGELOG.md).
- ◐ 1.0.0-rc.1 à 1.0.0-rc.4 ; 1.0.0 à venir. Les ruptures de la phase 1 ci-dessus
  sont faites avant.
- ☐ Publication sur crates.io (phase 4).

## Déjà fait : la fiche d'évolution

Les six phases de la [fiche d'évolution](fiche-evolution.md) du 20 décembre 2026.

### Phase 1 — Stabilisation architecturale (priorité absolue)

- ✅ Revoir le système de capacités : `Capability` (Core / Platform / Native),
  `Support` (Supported, Partial, Unsupported, NativeOnly), déclarations par
  backend, `supports` / `support` / `require` / `missing_core`.
  Voir [capacites.md](capacites.md).
- ✅ Gestion explicite des fonctionnalités non supportées : `PlatformError`
  (`Unsupported` / `Failed`) renvoyé par tous les services du système ;
  propriétés inapplicables signalées (`report_unsupported_prop`,
  `NATIVEUI_STRICT=1`).
- ✅ Méthodes par défaut du trait `Backend` : plus aucun no-op silencieux ;
  `appearance` devient obligatoire ; seule `locale` garde un défaut neutre
  et documenté.
- ✅ Stabiliser les contrats entre Core et Platform : contrat écrit dans la
  documentation du trait `Backend`, testé (`crates/nativeui/tests/contrat.rs`)
  et versionné ([stabilite-api.md](stabilite-api.md#contrat-des-backends)).
- ✅ Métadonnées : URL du dépôt dans `Cargo.toml`, héritée par chaque crate.
- ✅ Garanties de cycle de vie et de thread : [cycle-de-vie-et-threads.md](cycle-de-vie-et-threads.md),
  `LifecycleEvent`, `Application::lifecycle()` ; `Platform::Android` et
  `Platform::IOS` réservés ; `Validation` (§ 12.1) déclarée par chaque backend.

### Phase 2 — Performance et robustesse

Détails : [canaux-et-listes.md](canaux-et-listes.md).

- ✅ Véritable virtualisation : `VirtualListView` (modèle / délégué / virtualiseur / conteneur), lignes créées à la demande et recyclées, sélection préservée, `scroll_to`. Défilement signalé par les trois backends (`ViewportChanged`, `ScrollOffset`).
- ✅ Virtualisation de `TreeView` : `VirtualTreeView` (arbre aplati sur `VirtualListView`), enfants chargés au premier dépliage, état déplié et sélection retenus par clé.
- ✅ Traitement des événements : un seul réveil en attente par canal, au plus 256 valeurs par réveil.
- ✅ Canaux bornés (backpressure, `try_send`), « dernière valeur » et par lots ; garanties d'ordre et de livraison documentées.
- ✅ Grandes collections : `ListModel` groupe ses changements (`insert_many`, `extend`, `remove_range`, `retain` par blocs).
- ✅ Mises à jour incrémentales : `Reset` et `Changed` ne relient que le nécessaire (`VirtualListView`, `ListView::with_binder`) ; `ListWidget` n'envoie que la différence (`Prop::ListItemsSplice`, capacité `IncrementalLists`) et les arbres natifs GTK et WinUI ne recréent que les lignes changées.

### Phase 3 — Qualité multiplateforme

Détails : [accessibilite.md](accessibilite.md), [conformite.md](conformite.md).

- ✅ Modulariser les gros fichiers des backends : GTK et AppKit (`lib.rs` → `widgets/create.rs`, `widgets/props.rs`, `layouts.rs`, `platform.rs`, `menus.rs`, `accessibility.rs`), WinUI (`widgets.rs` → `widgets/{create,props,lists,layout}.rs`). Restent au-dessus de 800 lignes : `extra.rs` WinUI, `more.rs` AppKit, `widgets/props.rs` GTK.
- ✅ Contrats d'accessibilité (rôle, nom, description, étiquette, caché, états, régions vivantes, annonces) et ponts natifs AT-SPI, UI Automation, NSAccessibility (WinUI et AppKit : `Partial`, limites documentées).
- ✅ Suite de conformité commune `nativeui-conformance` (15 cas à l'époque), lancée sur les trois backends.
- ✅ Validation réelle par la CI sur chaque système : la suite passe sur GTK, WinUI et AppKit, `WidgetBounds` compris ; les trois déclarent `Conformance`. Reste `RealHardware` : essais sur les versions annoncées.
- ✅ CI multiplateforme : Linux, Windows, macOS (`.github/workflows/ci.yml`).

### Phase 4 — Extensions et composants avancés

- ✅ API des extensions natives : `nativeui::native::{gtk, winui, appkit}`, `Backend::native`, `Capability::NativeHandles` déclarée par les trois backends et vérifiée par la suite de conformité.
- ✅ Améliorer `Canvas` : composition IME (`preedit_changed`). Il reste une surface générique. La composition est reliée sous GTK et AppKit (`NSTextInputClient`) ; WinUI reste `Partial`.
- ✅ `CodeEditorView` indépendant de `Canvas`, sur la crate `nativeui-editor` (sans toolkit). Fait, partiel et absent : [editeur-de-code.md](editeur-de-code.md).
- ✅ Stabiliser les API de modèles et de vues : niveaux, contrats et changements incompatibles dans [stabilite-api.md](stabilite-api.md).
- ✅ Documenter les extensions natives : [extensions-natives.md](extensions-natives.md).

### Phase 5 — Préparation mobile

Détails et reste à faire : [mobile.md](mobile.md). Rien n'a encore tourné sur un appareil.

- ✅ Abstractions de navigation, de cycle de vie mobile, d'interactions tactiles : crate `nativeui-mobile` (`Navigator`, `Screen`, `GestureDetector`, `SizeClass`, `AdaptiveTabs`, `ListDetail`).
- ✅ Clavier virtuel, IME, safe areas : `ScreenMetrics`, `SafeArea`, `Backend::set_soft_keyboard`, `LineEdit::set_keyboard`.
- ✅ Contrats d'intégration Android et iOS : cinq capacités, événements et services du backend, correspondances natives. Confirmés par les backends de la phase 6.

### Phase 6 — Développement mobile

Détails : [android.md](android.md), [ios.md](ios.md).

- ✅ Contrat : `Backend::has_external_loop`, point d'entrée commun (`nativeui_mobile::entry_point!`, `launch`).
- ✅ `nativeui-backend-android` : composants du framework, JNI. Suite de conformité et 8 essais de bout en bout, dans une JVM sur le framework Android 15 ; Carnet parcourue dans un émulateur Android 11.
- ◐ `nativeui-backend-uikit` : suite de conformité dans le simulateur d'iPhone, en CI ; Carnet y démarre.
- ✅ `demos/carnet` : application de démonstration, projet Gradle, lancement dans le simulateur iOS.
- ☐ Validation sur appareils réels : téléphone et tablette Android ; iPhone et iPad ; TalkBack et VoiceOver.

### Changements incompatibles de l'ancienne phase 1

Pour les applications (EuropaIDE, ThermoBox) :

| Avant | Après |
|---|---|
| `system::move_to_trash`, `reveal_in_file_manager`, `Application::open_url`, `MainWindow::grab` → `Result<(), String>` | `PlatformResult<()>` (`PlatformError` implémente `Display` et `Error`) |
| `system::show_dialog`, `show_file_dialog`, `ask_text`, `confirm`, `Application::pick_file`, `save_file` → `()` | `PlatformResult<()>` ; en cas d'`Err`, le callback n'est jamais appelé |
| `clipboard::set_text`, `clipboard::request_text`, `Application::set_clipboard_text`, `Application::notify` → `()` | `PlatformResult<()>` |
| `Widget::bounds()` → `Option<Rect>` | `PlatformResult<Option<Rect>>` |
| `Capabilities { … }` (littéral) | deux champs en plus (`features`, `validation`) ; préférer `Capabilities::new(…).with(…)` |
| Backends tiers : `Backend::appearance` avait un défaut | obligatoire ; les services renvoient `PlatformResult` |
