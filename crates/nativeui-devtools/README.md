# nativeui-devtools

Outils de développement de NativeUI, branchés par la feature `devtools` :

- **simulateur d'iPhone** : l'application tourne sur le poste et s'affiche dans une page
  web qui imite un iPhone, sans Xcode ni Mac
  ([ce qu'il reproduit, ce qu'il ne reproduit pas](../../docs/architecture/simulateur.md)) ;
- **inspecteur** : un outil extérieur lit l'arbre de widgets d'une application en marche et
  en change les propriétés ([protocole](../../docs/architecture/outils.md#inspecteur)).

```sh
NATIVEUI_SIMULATOR=iphone cargo run --features nativeui/devtools
NATIVEUI_INSPECT=0 cargo run --features nativeui/devtools
```

Ne pas laisser cette feature dans une application publiée.

La page emploie la police Inter (licence OFL, `src/simulator/web/Inter-OFL.txt`).
