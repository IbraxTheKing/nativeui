# Simulateur d'iPhone

Essayer une application NativeUI comme sur un iPhone depuis Windows, Linux ou macOS, sans
Xcode. L'application tourne sur l'ordinateur ; une page web dessine l'appareil et renvoie
les gestes.

```sh
# Une application entière, avec son code
NATIVEUI_SIMULATOR=iphone cargo run --features nativeui/devtools

# Une seule vue, sans rien compiler ; la page suit chaque enregistrement
nativeui-tools simulate src/main_window.nuiv
```

PowerShell : `$env:NATIVEUI_SIMULATOR="iphone"; cargo run --features nativeui/devtools`.

| Variable | Effet |
|---|---|
| `NATIVEUI_SIMULATOR` | appareil : `iphone` (le premier), `iphone-17`, `iphone-17-pro-max`, `iphone-air`, `iphone-16e`, `iphone-se`, `ipad` |
| `NATIVEUI_SIMULATOR_PORT` | port local, sinon un port libre |
| `NATIVEUI_SIMULATOR_OPEN=0` | ne pas ouvrir le navigateur |

L'adresse est écrite sur la sortie standard : `NATIVEUI_SIMULATOR_URL=http://…`. Elle
contient un jeton et ne répond que sur la machine.

Autour de l'appareil, la page règle le modèle, l'orientation, le mode sombre, la taille du
texte, le contraste, les animations et le clavier. Elle met l'application en
arrière-plan, montre le contour des widgets et tient un journal des événements et des
propriétés qu'iOS n'applique pas.

## Ce qui est fidèle

| Sujet | D'où cela vient |
|---|---|
| Logique de l'application | c'est elle qui tourne |
| Mise en page | le code même du backend UIKit (`nativeui-backend-uikit::layout`) |
| Largeur des textes, retours à la ligne, hauteurs | avances de la police d'iOS, [relevées](../../crates/nativeui-devtools/releve/LISEZMOI.md) sur iOS 26 |
| Tailles des contrôles, couleurs, bords sûrs, clavier | le même relevé |
| Règles propres à iOS | celles du backend UIKit : dialogues en feuille, menus d'actions, propriétés refusées, `quit` sans effet |
| Capacités déclarées | proches de celles d'iOS : une application qui s'y adapte prend le même chemin |

La suite de conformité des backends passe sur le simulateur, page ouverte dans Chrome.

## Ce qui ne l'est pas

- **Le dessin.** La page imite UIKit, elle ne l'exécute pas. Les polices San Francisco et
  les SF Symbols appartiennent à Apple et ne sortent pas de ses systèmes : ailleurs que
  sur un Mac, les lettres sont en Inter (aux largeurs d'iOS) et les icônes sont celles de
  NativeUI. Le verre liquide est approché.
- **Le code réservé à iOS** : `cfg(target_os = "ios")`, vues natives d'UIKit, Swift,
  `Info.plist`, `cdylib`. L'application est compilée pour l'ordinateur.
- **Le matériel et le système** : capteurs, appareil photo, notifications distantes,
  mise en veille, mémoire, vitesse. Partage et impression sont simplifiés.
- **VoiceOver.** La page est accessible, mais ce n'est pas l'arbre d'UIKit.
- **La validation d'Apple** : signature, droits, App Store.

Il sert donc à travailler tous les jours. Avant de publier : un vrai iPhone, ou le
simulateur d'Apple sur un Mac (`cargo run --target aarch64-apple-ios-sim`, voir
[ios.md](ios.md)), y compris un Mac de CI.

## Fonctionnement

```
application ── Mutation ──▶ Simulator (Backend) ── JSON, flux SSE ──▶ page
            ◀── UiEvent ──   mise en page, règles  ◀──── POST ──────   dessin, gestes
```

`Simulator` est un backend comme un autre : il reçoit les mêmes mutations qu'UIKit,
calcule les places et n'envoie à la page que des cadres et des valeurs. Recharger la page,
ou en ouvrir une seconde, redonne l'état courant. Aucune bibliothèque extérieure : le
serveur HTTP ne tient que ce qu'il faut et refuse toute requête sans le jeton.

La feature `devtools` de `nativeui` est éteinte par défaut ; sans elle, rien de tout cela
n'entre dans l'application.
