# NativeUI — Fiche technique d'évolution et exigences architecturales

> Document de référence rédigé par ib - IbraxTheKing (20 décembre 2026).
> Faite. La cible en cours est la [fiche technique](fiche-technique.md).
> L'avancement de chaque point est suivi dans [feuille-de-route.md](feuille-de-route.md).

- **Projet** : NativeUI
- **Objectif** : bibliothèque d'interfaces graphiques natives, multiplateforme et extensible
- **Technologie principale** : Rust
- **Plateformes cibles** : Windows, Linux, macOS, Android et iOS
- **Statut** : spécifications techniques et feuille de route

---

## 1. Vision et philosophie du projet

NativeUI doit être une bibliothèque permettant de développer des applications multiplateformes tout en conservant une intégration véritablement native avec chaque système d'exploitation.

L'objectif n'est pas de reproduire une interface identique partout, mais de fournir une API commune permettant de développer une application dont l'apparence et le comportement respectent les conventions de chaque plateforme.

### 1.1 Principes fondamentaux

**Native by default.** NativeUI doit privilégier les composants natifs du système d'exploitation.

- Windows : WinUI 3.
- Linux : GTK4 et libadwaita.
- macOS : AppKit.
- Android : composants natifs Android.
- iOS : UIKit.

Les composants ne doivent pas être artificiellement reproduits lorsque le système fournit déjà un équivalent natif pertinent.

**Platform-aware, not platform-dependent.** L'API commune doit rester portable, mais ne doit pas empêcher l'utilisation des fonctionnalités spécifiques à chaque plateforme. NativeUI doit permettre :

- l'utilisation d'une API commune ;
- la détection des fonctionnalités disponibles ;
- l'accès aux extensions natives ;
- l'adaptation du comportement selon le système.

**No silent degradation.** Une fonctionnalité indisponible sur une plateforme ne doit jamais être ignorée silencieusement. NativeUI doit explicitement signaler :

- les fonctionnalités prises en charge ;
- les fonctionnalités partiellement prises en charge ;
- les fonctionnalités non prises en charge ;
- les fonctionnalités nécessitant une implémentation spécifique.

**Performance first.** NativeUI doit privilégier :

- une faible consommation mémoire ;
- un démarrage rapide ;
- une gestion efficace des événements ;
- la virtualisation des composants volumineux ;
- une utilisation maîtrisée des allocations ;
- une communication efficace entre Rust et les API natives.

**Indépendance.** NativeUI doit rester totalement indépendante des applications qui l'utilisent, notamment ThermoBox et EuropaIDE. Aucune fonctionnalité propre à un produit ne doit être intégrée directement dans le cœur de NativeUI.

---

## 2. Architecture générale

L'architecture doit être organisée en plusieurs couches indépendantes.

### 2.1 NativeUI API

Couche publique destinée aux développeurs. Responsabilités : définition des widgets, gestion des layouts, des événements, des styles, des modèles de données, des interactions, définition des interfaces communes.

Les développeurs ne doivent pas avoir besoin de connaître les détails internes des backends pour développer une application classique.

### 2.2 NativeUI Core

Couche centrale indépendante des systèmes d'exploitation. Responsabilités : arbre de widgets, état des composants, événements, mutations, modèles de données, cycle de vie des composants, abstractions communes, coordination avec les backends.

Le Core ne doit pas dépendre directement de GTK, WinUI, AppKit, UIKit ou des API Android.

### 2.3 NativeUI Platform

Couche responsable de la communication entre le Core et les plateformes. Elle doit notamment gérer : la sélection du backend, les capacités des plateformes, les abstractions communes aux backends, les interfaces de communication, les extensions natives, les fonctionnalités spécifiques au système.

### 2.4 Backends

Chaque backend doit être indépendant et implémenter les contrats définis par NativeUI.

| Backend | Technologie |
|---|---|
| Windows | WinUI 3 |
| Linux | GTK4 / libadwaita |
| macOS | AppKit |
| Android | Android SDK / composants natifs |
| iOS | UIKit |

Les backends ne doivent pas dépendre les uns des autres.

---

## 3. Système de capacités multiplateformes — Priorité P0

Le système de capacités doit être amélioré pour éviter que l'API commune soit limitée au plus petit dénominateur commun des plateformes.

### 3.1 Trois catégories de fonctionnalités

- **Core capabilities** : fonctionnalités garanties par l'API commune et disponibles sur toutes les plateformes officiellement prises en charge (widgets de base, layouts fondamentaux, événements standards, modèles de données, gestion des états).
- **Platform capabilities** : fonctionnalités dont la disponibilité dépend du système ou du backend (matériaux de transparence, flou natif, effets de composition, navigation avancée, comportements particuliers de sidebar, notifications système).
- **Native extensions** : fonctionnalités accessibles directement via une API spécifique à une plateforme (Windows AppWindow, macOS NSWindow, Android Activity, iOS UIViewController).

### 3.2 Interrogation des capacités

Le développeur doit pouvoir interroger les capacités disponibles avant d'utiliser une fonctionnalité :

```rust
if app.capabilities().supports(Capability::NativeBlur) {
    // Utilisation du flou natif
}
```

Les capacités doivent être déterminées par le backend réellement actif et, lorsque nécessaire, par la version du système. Une fonctionnalité indisponible doit renvoyer un résultat explicite, par exemple `Unsupported`.

### 3.3 Gestion des méthodes non implémentées

Les méthodes du trait `Backend` ne doivent pas masquer les fonctionnalités manquantes avec des implémentations silencieuses de type no-op. Privilégier : des erreurs explicites, des résultats `Unsupported`, des capacités déclarées, des contrats de conformité pour les backends.

Une implémentation par défaut reste acceptable uniquement lorsque son comportement est réellement neutre, documenté et sans ambiguïté.

---

## 4. Virtualisation des composants — Priorité P1

Les composants affichant de grandes quantités de données doivent utiliser une véritable virtualisation.

### 4.1 Problème actuel de ListView

L'implémentation actuelle de `ListView` crée un widget pour chaque élément du modèle : toutes les lignes existent simultanément, y compris celles qui ne sont pas visibles. Cela peut devenir coûteux avec les explorateurs de fichiers, résultats de recherche, listes de symboles, historiques volumineux, arbres de projets, listes de diagnostics.

### 4.2 Architecture attendue

La vue doit séparer : (1) le modèle de données, (2) le délégué responsable de construire une ligne, (3) le système de virtualisation, (4) le conteneur d'affichage. Seuls les éléments visibles, avec une petite marge de préchargement, doivent nécessiter des widgets actifs.

### 4.3 Fonctionnalités requises

Création différée des widgets, recyclage des widgets existants, défilement fluide, chargement progressif, gestion efficace des insertions et suppressions, mise à jour incrémentale, préservation de la sélection, gestion des changements de modèle, prise en charge des grandes collections.

Un événement `Reset` ne devrait pas entraîner systématiquement la destruction et la recréation de l'intégralité des composants si une mise à jour plus efficace est possible. Le même principe devra être appliqué à `TreeView` et aux futures vues de données.

---

## 5. Communication et gestion des événements — Priorité P1

### 5.1 Problème des canaux non bornés

Le système de communication actuel utilise `std::sync::mpsc::channel()`, non borné. Une production massive d'événements peut entraîner une accumulation de messages en mémoire et surcharger le thread UI (diagnostics d'un IDE, événements de compilation, mises à jour de modèles volumineux, événements de fichiers, flux continus).

### 5.2 Types de canaux à prévoir

| Type | Utilisation |
|---|---|
| `UnboundedChannel` | Flux classiques sans limite de capacité |
| `BoundedChannel` | Flux avec capacité maximale |
| `LatestChannel` | Conservation de la dernière valeur uniquement |
| `BatchChannel` | Regroupement de plusieurs événements |

### 5.3 Exigences

Éviter les blocages du thread UI et les accumulations incontrôlées ; permettre le regroupement des événements ; gérer la saturation ; prévoir une stratégie de backpressure ; séparer les événements critiques des événements regroupables ; documenter les garanties de livraison et d'ordre. Les événements UI doivent être traités sur le thread approprié au backend.

---

## 6. Accessibilité — Priorité P1

NativeUI doit intégrer l'accessibilité dès la conception de son API. Les composants natifs conservent autant que possible les mécanismes de leur toolkit ; les composants personnalisés exposent une interface sémantique.

### 6.1 Informations accessibles

Rôle, nom accessible, description, état, relations avec d'autres composants, actions disponibles, informations de sélection, changements pertinents.

### 6.2 Exigences

Compatibilité avec les lecteurs d'écran, navigation clavier, gestion du focus, annonces des changements dynamiques, respect des préférences d'accessibilité du système, support des composants personnalisés, adaptation aux interfaces tactiles. Les backends assurent la correspondance avec les technologies d'accessibilité de chaque plateforme.

---

## 7. Canvas et moteur d'édition de code — Priorité P2

`Canvas` ne doit pas devenir un éditeur de code par ajouts ponctuels : il reste un composant générique de dessin (dessin, graphiques, visualisations, rendus personnalisés, interfaces spécifiques).

### 7.2 CodeEditorView

Un futur composant `CodeEditorView` sera développé indépendamment : virtualisation des lignes, rendu incrémental, sélection avancée, multi-curseurs, IME complet, ligatures, shaping du texte, diagnostics, annotations, numérotation des lignes, scroll performant, grandes quantités de texte, thèmes syntaxiques, navigation clavier avancée.

Le moteur d'édition doit être indépendant du backend graphique autant que possible et utilisable avec les backends desktop sans implémentation spécifique à un OS.

---

## 8. Modularisation des backends — Priorité P1

Les fichiers de backend trop volumineux (AppKit, GTK, bindings WinUI) doivent être progressivement découpés, par exemple :

```
nativeui-backend-gtk/
└── src/
    ├── lib.rs
    ├── application/
    ├── window/
    ├── widgets/
    ├── layouts/
    ├── events/
    ├── input/
    ├── rendering/
    ├── accessibility/
    └── platform/
```

Objectifs : séparation des responsabilités, maintenance, réduction des dépendances internes, tests, ajout de fonctionnalités, intégration de nouveaux développeurs. La modularisation reste fonctionnelle : pas d'abstractions inutiles.

---

## 9. Architecture mobile : Android et iOS — Priorité P2 (préparation dès maintenant)

NativeUI doit pouvoir accueillir Android et iOS sans remettre en cause son architecture centrale. Les backends mobiles viendront après la stabilisation des backends desktop.

- **Android** — `nativeui-backend-android` : Rust, Android NDK, JNI, Kotlin/Java. Activity, cycle de vie, composants natifs, tactile, clavier virtuel, permissions, orientation, fenêtres et surfaces.
- **iOS** — `nativeui-backend-uikit` : Rust, UIKit, Swift/Objective-C, FFI. UIView/UIViewController, écrans, cycle de vie, gestes, clavier virtuel, safe areas, orientations, permissions, services iOS.
- **Couche commune** — `nativeui-mobile` : navigation, écrans, cycle de vie, gestes, clavier virtuel, safe areas, orientation, suspension/reprise. Elle n'impose pas une interface identique entre Android et iOS.

| Desktop | Mobile |
|---|---|
| Window | Screen |
| Menu bar | Actions et menus contextuels |
| Clic droit | Appui long |
| Hover | Interaction tactile |
| Sidebar permanente | Navigation adaptative |
| Drag & Drop | Gestes tactiles |
| Clavier physique | Clavier virtuel |

Le mobile n'est pas un simple écran desktop de petite taille.

---

## 10. Gestion des extensions natives

NativeUI doit permettre d'accéder aux fonctionnalités spécifiques d'un système (Win32/WinUI, Cocoa/AppKit, GTK/GLib, Android, UIKit) par des interfaces explicites. Les extensions natives doivent : être identifiables comme spécifiques à une plateforme, ne pas polluer l'API commune, respecter le cycle de vie et les contraintes de thread, éviter les références invalides vers les objets natifs, être documentées et testées.

---

## 11. Gestion du cycle de vie — P1 pour le mobile, P2 pour l'unification

Cycle de vie clair des applications, fenêtres et composants. Événements conceptuels : `ApplicationStarted`, `ApplicationSuspended`, `ApplicationResumed`, `ApplicationClosing`, `WindowCreated`, `WindowResized`, `WindowFocused`, `WindowUnfocused`, `ViewAppeared`, `ViewDisappeared`. Leur sémantique est documentée même s'ils diffèrent selon la plateforme. Les ressources natives sont détruites et la mémoire libérée correctement.

---

## 12. Tests et validation multiplateforme — Priorité P0

Un backend qui compile n'est pas nécessairement fonctionnel.

### 12.1 États de validation

1. Compilation vérifiée.
2. Démarrage vérifié.
3. Fonctionnalités principales vérifiées.
4. Tests de conformité réussis.
5. Validation sur matériel réel.

Un backend n'est pas annoncé stable simplement parce qu'il compile.

### 12.2 Tests communs

Suite de conformité commune : création et destruction des widgets, événements, focus, layouts, mise à jour des propriétés, modèles, erreurs, respect du thread UI, cycle de vie.

### 12.3 Tests spécifiques

Linux (GTK4, libadwaita, Wayland/X11), Windows (WinUI 3, fenêtres, intégration système), macOS (AppKit, fenêtres, comportements natifs), Android (versions, tailles, densités, cycle de vie, gestes, clavier), iOS (versions, iPhone/iPad, safe areas, rotation, cycle de vie, clavier, accessibilité).

### 12.4 CI/CD

CI multiplateforme : compiler les backends, exécuter les tests, vérifier les contrats communs, détecter les régressions, générer les artefacts, séparer compilation et validation sur appareils réels. Les tests graphiques ou sur appareil tournent sur des runners adaptés.

---

## 13. Documentation et stabilité de l'API — Priorité P1

Documentation : architecture interne, API publique, widgets, layouts, styles, événements, modèles, capacités, extensions natives, cycle de vie, installation, compilation, développement de backends et de composants personnalisés.

- **13.1 Stabilité** : stabiliser les contrats fondamentaux avant de multiplier backends et fonctionnalités ; documenter les changements incompatibles ; identifier les fonctionnalités expérimentales.
- **13.2 Limitations** : chaque backend documente fonctionnalités disponibles et absentes, différences de comportement, limitations connues, versions minimales du système, prérequis de compilation.

---

## 14. Feuille de route recommandée

Voir [feuille-de-route.md](feuille-de-route.md), qui reprend les six phases et leur avancement.

---

## 15. Critères de qualité

- **Architecture** : le Core ne dépend d'aucun backend ; les backends sont indépendants ; les extensions natives ne contaminent pas l'API commune ; les capacités sont explicites ; rien n'est ignoré silencieusement.
- **Performance** : grandes listes virtualisées ; pas d'accumulation incontrôlée d'événements ; thread UI réactif ; mises à jour incrémentales.
- **Qualité** : composants testés ; suite de conformité commune ; plateformes testées sur de vrais environnements ; accessibilité intégrée ; limitations documentées.
- **Multiplateforme** : conventions natives respectées ; API commune portable ; extensions spécifiques possibles ; différences desktop/mobile prises en compte.

---

## 16. Philosophie finale

> Une API commune ne signifie pas une implémentation commune.

Le Core fournit les abstractions communes, les backends fournissent les implémentations natives et les extensions permettent d'accéder aux possibilités spécifiques de chaque système. NativeUI doit être native par conception, multiplateforme par architecture et extensible par philosophie.
