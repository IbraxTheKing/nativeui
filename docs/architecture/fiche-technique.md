# NativeUI — Fiche technique

> Cible technique rédigée par ib - IbraxTheKing (30 décembre 2026). Elle succède à
> la [fiche d'évolution](fiche-evolution.md) du 20 décembre, dont les six phases
> sont faites. L'ordre des travaux est dans [feuille-de-route.md](feuille-de-route.md).

**Objectif** : un framework graphique natif, modulaire, extensible et indépendant,
utilisable par n'importe quel développeur pour des applications Windows, Linux,
macOS, Android et iOS. Pas seulement des widgets : un écosystème, avec une
architecture cohérente, des contrats stables et des possibilités d'extension.

Chaque point porte son état au 30 décembre 2026 : ✅ fait · ◐ en partie · ☐ à faire.
Un point ◐ ou ☐ dit ce qui manque et la phase qui s'en charge.

## Principes

1. **Native by default** : privilégier les composants et comportements natifs.
2. **Modular by design** : garder le framework modulaire, sans dépendance inutile.
3. **Developer first** : une API cohérente, documentée, agréable.
4. **Platform aware** : reconnaître les différences entre les systèmes.
5. **Predictable by contract** : un comportement documenté et prévisible.
6. **No silent degradation** : ne jamais masquer une fonctionnalité absente ou
   partielle.
7. **Extensible by design** : étendre le framework sans modifier son cœur.

## 1. Architecture générale — critique

Couches, règles et vérification : [couches.md](couches.md).

- ✅ Responsabilités de chaque couche.
- ✅ Fondamental séparé du facultatif : fonctionnalités Cargo `markdown`, `views`,
  `editor`.
- ✅ Pas de dépendance circulaire, vérifié en CI (`tools/verifier_couches.py`).
- ✅ Contrats entre le framework et les backends : trait `Backend`,
  [cycle de vie et threads](cycle-de-vie-et-threads.md), suite de conformité.
- ✅ Couches basses utilisables sans la façade : exemple `bas_niveau`.
- ✅ Architecture simple : règle écrite pour justifier une nouvelle crate.

## 2. Core — critique

- ✅ État et propriétés réactives : `Property`, `Signal`, `ListModel`, mêmes règles de
  notification.
- ✅ Signaux et événements : ordre, ré-émission, abonné retiré ou ajouté pendant une
  émission.
- ✅ Cycle de vie des composants, création et destruction des ressources :
  `Context::own`, `Connection::new`, `Connection::scoped`.
- ✅ Sécurité entre threads, règles `Send` et `!Send`.
- ✅ Fermeture, annulation, destruction pendant une opération : tableau et tests.
- ✅ Canaux : usage de chacun, surcharge, canal plein, fermeture, annulation,
  blocage, synchronisation : [canaux-et-listes.md](canaux-et-listes.md).
- ✅ Performances des notifications : `cargo bench -p nativeui-core`.

## 3. Framework et composants — critique

- ✅ Destruction correcte, gestion cohérente des erreurs (`PlatformResult`).
- ✅ API des widgets uniformes : même vocabulaire pour les valeurs, les signaux, les
  liaisons et les contenus ([règles](../guides/composants.md#vocabulaire)).
- ✅ Règles de mesure et de disposition : [mise-en-page.md](mise-en-page.md).
- ✅ Focus et clavier : `set_focus`, `has_focus`, `on_focus_changed` et `set_focusable`
  sur tous les widgets ; l'ordre de tabulation est celui de l'arbre.
- ✅ Différences entre widgets natifs, composés et dessinés :
  [tableau](mise-en-page.md#widgets-natifs-composés-et-dessinés).

**Composants personnalisés**, trois niveaux :

- ✅ Composites : `Component` pour l'initialisation, l'état et la destruction
  ([guide](../guides/composants.md)).
- ✅ Widgets personnalisés : `Canvas` avec mesure, événements, focus et accessibilité.
- ✅ Intégrations natives : accès à l'objet du toolkit, et `embed` pour placer une vue
  native quelconque ([extensions-natives.md](extensions-natives.md)).

## 4. Services système — élevée

- ✅ Presse-papiers (texte), ouverture et enregistrement de fichiers, sélecteurs,
  notifications, ouverture d'adresse, corbeille.
- ✅ Permissions (mobile).
- ✅ Asynchrones par rappel, sans imposer Tokio ni un autre moteur.
- ✅ Impression, fichiers temporaires, informations sur le système (nom, modèle,
  mémoire, écrans) : [guide](../guides/services.md).
- ◐ Raccourcis globaux sur ordinateur ; sous Linux, seulement les bureaux qui ont le
  portail prévu pour cela.
- ✅ Partage : macOS, iOS, Android et Windows, sauf Windows Server. Les bureaux Linux
  n'ont pas de feuille de partage.
- ◐ Glisser-déposer : fichiers reçus et envoyés, partout ; lignes d'une liste, sur
  ordinateur seulement.

## 5. Backends — critique

- ✅ Contrat strict, obligatoire séparé du facultatif, erreurs uniformes, cycle de vie
  des ressources natives.
- ✅ Mêmes contrats partout : 27 cas de [conformité](conformite.md) sur les cinq
  systèmes, en CI.
- ✅ Capacités `Supported`, `Partial`, `Unsupported`, `NativeOnly`, et différences
  par système : [capacites.md](capacites.md), tableau vérifié en CI.
- ✅ *No silent degradation* : `Unsupported` explicite, `NATIVEUI_STRICT=1`.
- ✅ Backends communautaires : [guide](../guides/ecrire-un-backend.md), contrat
  publiable, suite réutilisable, règle de version `~1.0`.
- ✅ Backends officiels et communautaires, conditions d'intégration :
  [backends.md](backends.md).

## 6. Mobile — critique

- ✅ `Navigator`, `Screen`, `GestureDetector`, `AdaptiveTabs`, `ListDetail`,
  `SafeArea` : [mobile.md](mobile.md).
- ✅ Suspension et reprise, gestes, zones sûres, clavier virtuel, permissions,
  tailles et orientation.
- ✅ IME : composition dans un `Canvas` sous Android et iOS.
- ☐ Essais sur appareils physiques.

## 7. Accessibilité — critique

- ✅ Modèle commun : rôles, libellés, descriptions, états, annonces
  ([accessibilite.md](accessibilite.md)), sur les cinq systèmes.
- ✅ États et rôles des vues dessinées sur les cinq systèmes. Sous Windows, coché et
  déplié se lisent en texte, sans les motifs d'automatisation.
- ✅ Navigation au clavier : ordre de l'arbre, `set_focusable`.
- ✅ Tests des arbres d'accessibilité produits : relus auprès du système en CI, par le
  bus AT-SPI sous Linux.
- ☐ Essais avec Orca, Narrateur, VoiceOver et TalkBack, sur de vraies machines.
- ✅ Étude d'AccessKit : [pas retenu pour l'instant](accessibilite.md).

## 8. Modules — élevée

- ✅ Modules fondamentaux séparés des facultatifs ([couches.md](couches.md)).
- ✅ Modules officiels : éditeur, Markdown, texte enrichi, `Canvas`, animations,
  navigation, virtualisation ; données et tableaux (`nativeui-data`), graphiques
  (`nativeui-charts`), espace de travail (`nativeui-workspace`).
- ✅ Modules tiers : contrat, nommage, règle de version, tests
  ([guide](../guides/modules.md)). Les trois crates ci-dessus le suivent sans accès
  privilégié, vérifié en CI.

Pas de greffons chargés à l'exécution : des crates Cargo, plus simples à maintenir et
à sécuriser.

## 9. Modèle de programmation — élevée

- ✅ API impérative, un seul moteur de widgets, un seul modèle d'état, API de bas
  niveau accessibles.
- ✅ API déclarative : vues `.nuiv` et macro `view!`, sur le même moteur de widgets.
  `view!` ne fait qu'écrire les appels : pas d'arbre virtuel ni de comparaison, ce qui
  change passe par les `Property`.

## 10. Thèmes et styles — élevée

- ✅ Clair, sombre, détection du système, accent, polices, icônes, styles `.nuis`.
- ✅ Dimensions et styles propres aux composants : propriétés `--nom`.
- ✅ Thèmes distribuables par la communauté : `Theme`, un fichier `.nuis`
  ([guide](../guides/themes.md)).

## 11. Tests, conformité, performances — critique

- ✅ Core, composants, cycle de vie, destruction, concurrence, surcharge, erreurs et
  annulations.
- ✅ Suite de conformité : création et destruction, événements, focus, dimensions,
  capacités, erreurs, services, accessibilité.
- ✅ Tableaux, tests lancés et documentation comparés en CI.
- ✅ Backend sans écran : `nativeui_core::testing::RecordingBackend`.
- ✅ Mesures de performances : Core, démarrage, grande liste, widgets :
  [performances.md](performances.md).
- ✅ Accessibilité : propriétés transmises et arbre produit.
- ☐ Appareils physiques.

## 12. Documentation — critique

- ✅ Démarrer, installation, première application, composants personnalisés, threads,
  backends, Android et iOS, accessibilité, référence complète de l'API.
- ✅ Exemples : application simple, navigation, liste virtualisée, composant
  personnalisé, mobile, module facultatif, bas niveau.
- ◐ Expérience Cargo : `nativeui` seul suffit, trois parties facultatives ; pas encore
  sur crates.io.
- ✅ Guides : [état et événements](../guides/etat-et-evenements.md),
  [services](../guides/services.md), [modules](../guides/modules.md),
  [migration](../guides/migration.md) ; exemple `fenetres`.

## 13. Qualité et maintenance — élevée

- ✅ SemVer et compatibilité vérifiés en CI, Rust 1.85 annoncé et testé, API publique
  documentée, politique de dépréciation, politique des API expérimentales
  ([stabilite-api.md](stabilite-api.md)).
- ✅ CI pour chaque backend, dépendances minimales, fonctionnalités Cargo.
- ✅ Audit des blocs `unsafe` : [unsafe.md](unsafe.md), tenu à jour par la CI.
- ✅ [Guide de contribution](../../CONTRIBUTING.md), [politique de sécurité](../../SECURITY.md).
- ◐ Publication des crates : [prête et essayée à blanc](../publication.md), pas faite.
