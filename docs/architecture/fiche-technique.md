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
- ◐ API des widgets uniformes : même vocabulaire pour les listes et les liaisons ;
  il reste une revue de tous les widgets (phase 2).
- ◐ Règles de mesure et de disposition : appliquées par chaque toolkit, pas encore
  décrites (phase 2).
- ◐ Focus et clavier : `set_focus` partout ; ordre de tabulation explicite et
  événement de focus hors `Canvas` à faire (phase 2).
- ☐ Différences entre widgets natifs et spécialisés documentées (phase 2).

**Composants personnalisés**, trois niveaux :

- ◐ Composites : possibles, [guide](../guides/composants.md) ; pas de trait commun
  pour l'initialisation, la destruction et l'état (phase 2).
- ◐ Widgets personnalisés : `Canvas` avec événements, focus et accessibilité ; la
  mesure se limite à une taille minimale (phase 2).
- ◐ Intégrations natives : `nativeui::native` donne accès à l'objet du toolkit ;
  insérer une vue native quelconque comme widget reste à faire (phase 2).

## 4. Services système — élevée

- ✅ Presse-papiers (texte), ouverture et enregistrement de fichiers, sélecteurs,
  notifications, ouverture d'adresse, corbeille.
- ✅ Permissions (mobile).
- ✅ Asynchrones par rappel, sans imposer Tokio ni un autre moteur.
- ◐ Glisser-déposer : fichiers reçus et lignes d'une liste ; rien vers une autre
  application, rien sur mobile (phase 2).
- ◐ Informations sur le système : plateforme, version, langue, apparence, écran sur
  mobile (phase 2).
- ☐ Impression, raccourcis globaux, fichiers temporaires, partage sur mobile
  (phase 2).

## 5. Backends — critique

- ✅ Contrat strict, obligatoire séparé du facultatif, erreurs uniformes, cycle de vie
  des ressources natives.
- ✅ Mêmes contrats partout : 24 cas de [conformité](conformite.md) sur les cinq
  systèmes, en CI.
- ✅ Capacités `Supported`, `Partial`, `Unsupported`, `NativeOnly`, et différences
  par système : [capacites.md](capacites.md), tableau vérifié en CI.
- ✅ *No silent degradation* : `Unsupported` explicite, `NATIVEUI_STRICT=1`.
- ✅ Backends communautaires : [guide](../guides/ecrire-un-backend.md), contrat
  publiable, suite réutilisable, règle de version `~1.0`.
- ☐ Distinction entre backends officiels et communautaires, conditions d'intégration
  (phase 4).

## 6. Mobile — critique

- ✅ `Navigator`, `Screen`, `GestureDetector`, `AdaptiveTabs`, `ListDetail`,
  `SafeArea` : [mobile.md](mobile.md).
- ✅ Suspension et reprise, gestes, zones sûres, clavier virtuel, permissions,
  tailles et orientation.
- ◐ IME : composition dans un `Canvas` absente sous iOS (phase 3).
- ☐ Essais sur appareils physiques (phase 3).

## 7. Accessibilité — critique

- ✅ Modèle commun : rôles, libellés, descriptions, états, annonces
  ([accessibilite.md](accessibilite.md)), sur les cinq systèmes.
- ◐ États et rôles des vues dessinées sous Windows, macOS et iOS (phase 3).
- ◐ Navigation au clavier : celle des widgets natifs ; ordre explicite à faire
  (phase 3).
- ☐ Tests des arbres d'accessibilité produits, essais avec les lecteurs d'écran
  (phase 3).
- ☐ Étude d'AccessKit pour les vues dessinées (phase 3).

## 8. Modules — élevée

- ✅ Modules fondamentaux séparés des facultatifs ([couches.md](couches.md)).
- ◐ Modules officiels : éditeur, Markdown, texte enrichi, `Canvas`, animations,
  navigation, virtualisation existent ; données, tableaux, graphiques et espace de
  travail manquent (phase 2).
- ◐ Modules tiers : une crate qui dépend de `nativeui` suffit déjà ; contrat,
  documentation, exemple et règle de version à écrire (phase 2).

Pas de greffons chargés à l'exécution : des crates Cargo, plus simples à maintenir et
à sécuriser.

## 9. Modèle de programmation — élevée

- ✅ API impérative, un seul moteur de widgets, un seul modèle d'état, API de bas
  niveau accessibles.
- ◐ API déclarative : vues `.nuiv` ; une macro `view!` sur le même moteur reste à
  étudier (phase 2).

## 10. Thèmes et styles — élevée

- ✅ Clair, sombre, détection du système, accent, polices, icônes, styles `.nuis`.
- ◐ Dimensions et styles propres aux composants (phase 2).
- ☐ Thèmes distribuables par la communauté (phase 2).

## 11. Tests, conformité, performances — critique

- ✅ Core, composants, cycle de vie, destruction, concurrence, surcharge, erreurs et
  annulations.
- ✅ Suite de conformité : création et destruction, événements, focus, dimensions,
  capacités, erreurs, services, accessibilité.
- ✅ Tableaux, tests lancés et documentation comparés en CI.
- ✅ Backend sans écran : `nativeui_core::testing::RecordingBackend`.
- ◐ Mesures de performances : notifications du Core ; listes et démarrage à faire
  (phase 3).
- ◐ Accessibilité : propriétés transmises, arbre produit pas encore lu (phase 3).
- ☐ Appareils physiques (phase 3).

## 12. Documentation — critique

- ✅ Démarrer, installation, première application, composants personnalisés, threads,
  backends, Android et iOS, accessibilité, référence complète de l'API.
- ✅ Exemples : application simple, navigation, liste virtualisée, composant
  personnalisé, mobile, module facultatif, bas niveau.
- ◐ Expérience Cargo : `nativeui` seul suffit, trois parties facultatives ; pas encore
  sur crates.io (phase 4).
- ☐ Guides : état, événements, services, modules, migration entre versions ; exemple à
  plusieurs fenêtres (phase 4).

## 13. Qualité et maintenance — élevée

- ✅ SemVer et compatibilité vérifiés en CI, Rust 1.85 annoncé et testé, API publique
  documentée, politique de dépréciation, politique des API expérimentales
  ([stabilite-api.md](stabilite-api.md)).
- ✅ CI pour chaque backend, dépendances minimales, fonctionnalités Cargo.
- ☐ Audit des blocs `unsafe` (phase 3).
- ☐ Guide de contribution, politique de sécurité (phase 4).
- ☐ Publication des crates (phase 4).
