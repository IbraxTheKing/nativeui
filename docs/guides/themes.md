# Thèmes

Un thème est un fichier `.nuis` avec un bloc `@theme`. C'est du texte : on le copie, on
l'envoie, on le publie dans une crate. Il règle des couleurs, des dimensions et des
propriétés natives ; il n'exécute rien.

```css
@theme { name: "Nuit bleue"; author: "Ada"; version: "1.0"; scheme: dark; accent: #4a6fd0; }

$panneau: #1f2335;
Card { background: $panneau; corner-radius: 14; }
Table { --row-height: 26; }
```

| Dans `@theme` | |
|---|---|
| `name` | obligatoire, montré à l'utilisateur |
| `author`, `version` | facultatifs |
| `scheme` | `dark` ou `light`, si le thème n'est fait que pour l'un des deux |
| `accent` | couleur d'accent `#rrggbb` |

Un nom inconnu dans ce bloc est ignoré : un thème plus récent se lit encore. Le reste du
fichier suit la [référence des styles](../vues-et-styles.md#styles-nuis), blocs
`@platform` et `@scheme` compris.

## Proposer des thèmes

```rust
use nativeui::{theme, Theme};

let night = Theme::parse(include_str!("themes/nuit.nuis"))?;   // embarqué
let (installed, errors) = Theme::list(&folder);                // déposés par l'utilisateur

night.apply();     // tout de suite, fenêtres ouvertes comprises
theme::reset();    // retour à l'apparence de l'application
theme::current();  // Property : à relier à un menu
```

- Le thème passe **après** toutes les feuilles de l'application, quel que soit l'ordre où on
  les charge. Un seul est actif à la fois.
- Une propriété réglée par le code (`label.set_tone(…)`) l'emporte sur le thème, comme
  sur tout style.
- Retiré ou remplacé, il ne laisse rien : son schéma et son accent redeviennent ceux du
  système. Un choix fait par l'application avec `set_color_scheme` est à refaire ensuite.
- Un thème lu dans un fichier suit les modifications du fichier : pratique pour en écrire un.
- L'application garde le choix de l'utilisateur dans ses réglages, par exemple `info().name`.

Exemple complet, avec deux thèmes : `cargo run -p nativeui-charts --example themes`.

## Rendre une application réglable

Un thème ne peut changer que ce qui est nommé. Mettre les couleurs et dimensions de
l'application dans des variables, et documenter lesquelles :

```css
// app.nuis
$panneau: #f7f8fa;
@scheme dark { $panneau: #2b2d30; }
#sidebar { background: $panneau; }
```

Le thème redéfinit `$panneau`, et tout ce qui s'en sert suit.

## Rendre un composant réglable

Un composant dessiné lit ses réglages dans des propriétés `--nom`, avec une valeur par
défaut, et se redessine quand le style change :

```rust
let color = canvas.style_color("--gauge-fill").unwrap_or(default);
let size = canvas.style_number("--gauge-width").unwrap_or(6.0);
me.on(&nativeui::theme::style_changed(), |me, _| me.canvas.update());
```

Elles se cherchent sur le widget puis sur ses ancêtres. Les préfixer du nom du composant,
et en donner la liste. Celles des modules officiels :

| Propriété | Composant |
|---|---|
| `--chart-1` … `--chart-8` | séries d'un `Chart`, dans l'ordre |
| `--chart-text`, `--chart-dim`, `--chart-grid`, `--chart-surface` | textes, axes, grille et bulle d'un `Chart` |
| `--row-height` | hauteur des lignes d'une `Table` |

Une couleur donnée par le code (`Series::with_color`) l'emporte. L'impression garde les
couleurs d'origine, faites pour du papier blanc.

## Avant de partager un thème

- Le lire en clair **et** en sombre, ou fixer `scheme`.
- Texte et fond : un contraste d'au moins 4,5 pour 1 ; 3 pour 1 pour les grands titres.
- Ne pas désactiver le contraste élevé : mettre les couleurs dures dans
  `@high-contrast off { … }`.
- Dans une crate, rendre le texte plutôt que l'appliquer :
  `pub const NIGHT: &str = include_str!("night.nuis");`. L'application choisit.
