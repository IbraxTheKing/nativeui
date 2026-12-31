# Contribuer à NativeUI

Merci de votre aide. Un défaut bien décrit vaut déjà beaucoup.

## Signaler un défaut

Ouvrir une [issue](https://github.com/IbraxTheKing/nativeui/issues) avec le système et sa
version, la version de NativeUI, et le plus petit programme qui montre le problème. Pour
une faille de sécurité : [SECURITY.md](SECURITY.md), jamais une issue publique.

## Proposer un changement

Pour une nouvelle API ou un changement de comportement, ouvrir d'abord une issue : on se
met d'accord sur la forme avant que vous n'écriviez. Une correction peut arriver
directement en pull request.

1. Partir de `main`, sur une branche nommée `feature/<sujet>` ou `fix/<sujet>`.
2. Ajouter un test qui échoue sans votre changement.
3. Mettre à jour la documentation et la section « Non publié » de
   [CHANGELOG.md](CHANGELOG.md). Un nouvel élément public a son commentaire `///` et sa place
   dans [`docs/wiki/sommaire.toml`](docs/wiki/sommaire.toml) : le
   [wiki](docs/publication.md#le-wiki) en est fabriqué.
4. Garder la branche à jour avec `main`.

Votre contribution est placée sous la licence du projet, MIT ou Apache 2.0 au choix.

## Les principes

- **Natif d'abord.** Un contrôle du système avant un dessin.
- **Rien n'est ignoré en silence.** Ce qu'un système ne sait pas faire est déclaré, avec sa
  raison : [capacites.md](docs/architecture/capacites.md).
- **Un seul contrat.** Un comportement commun a un cas de
  [conformité](docs/architecture/conformite.md), qui passe sur les cinq systèmes.
- **Le Core ignore les toolkits.** Qui dépend de qui :
  [couches.md](docs/architecture/couches.md).
- **L'API publique est une promesse.** [stabilite-api.md](docs/architecture/stabilite-api.md) ;
  une variante nouvelle va à la fin de son énumération.
- **Pas de `unsafe` hors des backends**, et chaque bloc y est expliqué :
  [unsafe.md](docs/architecture/unsafe.md).
- La documentation et les commentaires sont en français, les noms du code en anglais.

## Vérifier chez soi

Installer d'abord [ce qu'il faut pour votre système](docs/guides/demarrage.md).

```sh
cargo test --workspace --exclude nativeui-backend-winui --exclude nativeui-backend-appkit   # Linux
tools/verifier_couches.py
tools/journal.py verifier         # forme du CHANGELOG
tools/verifier_unsafe.sh          # demande les cibles : rustup target add …
tools/verifier_api.sh             # demande cargo-semver-checks
```

Sous Linux, la conformité du vrai backend, sans écran :

```sh
NATIVEUI_CONFORMANCE=1 xvfb-run -a dbus-run-session -- \
  cargo test -p nativeui-backend-gtk --test conformite -- --nocapture
```

Vous n'avez pas les cinq systèmes ? Personne ne les a. La CI les essaie tous ; dites dans la
pull request ce que vous avez vu tourner et ce que vous n'avez pas pu essayer.

Vérifier un backend sans son système : `cargo check -p nativeui-backend-appkit --features
gnustep-typecheck`, ou `cargo check -p nativeui --examples --target x86_64-pc-windows-msvc`.

Capturer la première fenêtre de n'importe quelle application NativeUI après 3 s :
`NATIVEUI_AUTO_SCREENSHOT=capture.png`. `tools/present.py` pose la capture sur un fond neutre.

`cargo fmt` n'est pas appliqué au dépôt : suivre la mise en forme du fichier modifié.

## Étendre sans passer par ce dépôt

- [Écrire un module](docs/guides/modules.md)
- [Écrire un backend](docs/guides/ecrire-un-backend.md), et ce qui le rend
  [officiel](docs/architecture/backends.md)
- [Distribuer un thème](docs/guides/themes.md)
