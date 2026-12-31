# Relevé d'iOS

Le simulateur d'iPhone (`nativeui-devtools`) ne devine pas les mesures d'UIKit : elles
viennent d'un vrai iOS.

- `galerie.rs` : un exemplaire de chaque contrôle, le même code pour UIKit et le simulateur ;
- `crates/nativeui-backend-uikit/tests/releve.rs` : la construit dans le simulateur d'Apple et
  écrit tailles, polices, couleurs et bords de l'écran ;
- `ios.json` : le dernier relevé, lu par le simulateur et par ses tests.

Pour une nouvelle version d'iOS : lancer le workflow « Relevé iOS » et remplacer `ios.json` par
le fichier qu'il produit, ou sur un Mac :

```sh
cargo test -p nativeui-backend-uikit --target aarch64-apple-ios-sim --test releve
```
