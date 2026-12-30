# Publier une version

## Sur GitHub

Créer une release avec son étiquette (`1.0.0`, `1.1-rc.1`…). Les paquets, les sources et la
documentation s'y attachent tout seuls, à la version de l'étiquette.

Avant :

- la CI de `main` est verte sur les cinq systèmes ;
- au [journal](../CHANGELOG.md), « Non publié » devient le numéro de la version ;
- le tableau « De … à la suivante » du [guide de migration](guides/migration.md) porte ce
  numéro ;
- l'exception temporaire `auto_trait_impl_removed` de `crates/nativeui-core/Cargo.toml` est
  retirée une fois publiée la version qui contient le changement de `Receiver`.

## Sur crates.io

Jamais automatique : une version publiée **ne se remplace pas et ne se supprime pas**.
`cargo yank` empêche seulement de nouveaux projets de la choisir. Le nom des crates est
réservé pour de bon à la première publication.

### Une seule fois

1. Se connecter à [crates.io](https://crates.io) avec GitHub et vérifier son adresse e-mail.
2. Créer un jeton limité à la publication (*Account Settings → API Tokens*, droits
   `publish-new` et `publish-update`).
3. Dans le dépôt, *Settings → Environments*, créer `crates-io` avec soi-même comme
   *required reviewer*, et y ranger le jeton sous le nom `CARGO_REGISTRY_TOKEN`.

### À chaque version

1. Créer la release GitHub.
2. *Actions → Publier sur crates.io → Run workflow*, avec l'étiquette, sans cocher
   « publier » : tout est compilé depuis les paquets, rien n'est envoyé.
3. Recommencer en cochant « publier ».

crates.io limite le nombre de crates créées d'affilée. La première fois, la publication
peut donc s'arrêter en route : attendre le délai indiqué et relancer, ce qui est déjà
publié est sauté (`tools/publier.py`).

Treize crates partent : `nativeui`, `-platform`, `-core`, `-editor`, `-mobile`, les cinq
`-backend-…`, et les modules `-data`, `-charts`, `-workspace`, qui gardent leur propre
numéro : l'augmenter dans leur `Cargo.toml` quand ils changent. `nativeui-conformance` et `carnet` restent dans le dépôt.

Après la première publication, remplacer `--git …` par `cargo add nativeui` dans le
[README](../README.md) et le [guide de démarrage](guides/demarrage.md).
