# Publier une version

## Sur GitHub

Créer une release avec son étiquette (`1.0.0`, `1.1-rc.1`…), depuis `main`. Le reste se fait
tout seul ([release.yml](../.github/workflows/release.yml)) :

- les paquets, les sources et la documentation s'attachent à la release, à la version de
  l'étiquette ;
- au [journal](../CHANGELOG.md), « Non publié » prend le numéro et la date de la version, et
  son texte passe en tête des notes de la release, au-dessus de ce que vous y avez écrit ;
- `Cargo.toml` et le [guide de migration](guides/migration.md) reçoivent le numéro, dans un
  commit sur `main` ;
- le [wiki](https://github.com/IbraxTheKing/nativeui/wiki) est refait.

Avant :

- la CI de `main` est verte sur les cinq systèmes ;
- « Non publié » dit tout ce qu'un utilisateur doit savoir : relire surtout « Rupture » ;
- une rupture a son tableau « De … à la suivante » dans le guide de migration ;
- l'exception temporaire `auto_trait_impl_removed` de `crates/nativeui-core/Cargo.toml` est
  retirée une fois publiée la version qui contient le changement de `Receiver`.

Relancer pour une release déjà publiée : *Actions → Release → Run workflow*, avec son
étiquette. Les fichiers et les notes sont remplacés, sans doublon.

## Le wiki

Il est fabriqué par [`tools/wiki/generer.py`](../tools/wiki/generer.py) à chaque changement de
`main` : une page modifiée sur GitHub serait écrasée. Ce qu'il contient vient de :

| Dans le wiki | Dans le dépôt |
|---|---|
| guides, plateformes, architecture | `docs/` |
| fiches de l'API Rust | commentaires `///` des crates |
| présentation et exemples de chaque page Rust | `docs/wiki/rust/` |
| fiches des autres langages | commentaires de `nativeui.h`, `nativeui.hpp` et des liaisons |
| éléments `.nuiv`, propriétés `.nuis` | `crates/nativeui-tooling/src/components.json` |
| ordre des pages | `docs/wiki/sommaire.toml` |

Un élément public sans page, un document oublié ou un lien cassé font échouer la pull request.
Pour voir le résultat chez soi :

```sh
cargo test -p nativeui-wiki                    # les exemples
tools/wiki/generer.py --rustdoc                # les pages, dans target/wiki
```

La première fois seulement, sur GitHub : cocher *Settings → General → Features → Wikis*, puis
créer une page quelconque dans l'onglet *Wiki*. GitHub ne crée le dépôt du wiki qu'à ce
moment. Lancer ensuite *Actions → Wiki → Run workflow*.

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
