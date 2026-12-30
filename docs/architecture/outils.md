# Outils de développement

`nativeui-tooling` réunit ce qu'un éditeur ou un concepteur graphique doit savoir de
NativeUI. Elle dépend de `nativeui-core`, de `nativeui-platform` et, pour l'aperçu, de la
mise en page en Rust pur de `nativeui-backend-uikit` : ni fenêtre, ni toolkit. NativeUI
ne dépend pas d'elle.

```
Europa nUI (EuropaIDE)      autre éditeur, CI
        │                        │
        └──── nativeui-tools ────┘     LSP + requêtes nativeui/…, ou ligne de commande
                    │
             nativeui-tooling
   registre · vues · vérification · projets · aperçu
                    │
        nativeui-core, nativeui-platform
```

| Service de la spécification d'Europa nUI | Où |
|---|---|
| Component Registry | `registry`, `nativeui/components` |
| UI Description Service | `document`, `edit`, `check`, `nativeui/view`, `nativeui/edit` |
| Module Manager | `project` (lecture seulement) |
| Preview Engine | `preview`, `nativeui/preview` |
| Platform Profiles | `preview::profile`, `nativeui/profiles` |
| Inspector Protocol, Environment Manager, Debug Integration | à venir |

## Format des interfaces

La description d'une interface est la vue [`.nuiv`](../vues-et-styles.md) que NativeUI
charge déjà. Le concepteur modifie donc le fichier que l'application utilise : il n'y a
pas de second format à convertir, ni de code généré.

| Besoin | Dans la vue |
|---|---|
| Hiérarchie, propriétés, dispositions | éléments et attributs |
| Fenêtre | racine `<Window>` |
| Liaisons de données | `bind:text="user.name"` |
| Évènements | `on:click="save"` |
| Composants d'un module | élément à son nom |
| Réglages du concepteur | `design:…`, ignorés par l'application |
| Partie construite par le code | `<Slot id="…"/>` |
| Images | par le code pour l'instant : `<Image>` n'a pas encore de source |

## Ne rien écraser

- Une modification est un petit ensemble de **retouches de texte**. Commentaires,
  mise en forme et attributs inconnus restent tels quels.
- Elle porte la **version** du document qu'elle a lu. Si le texte a changé entre-temps,
  elle est refusée (`-32801`) : l'outil relit la vue et recommence.
- Une vue qui a une faute de syntaxe se lit, mais ne se modifie pas.
- Le résultat est relu avant d'être rendu.
- C'est l'éditeur qui applique les retouches, dans son propre historique.

## Composants d'un module

Un module décrit ses composants dans un fichier JSON, nommé dans son `Cargo.toml` :

```toml
[package.metadata.nativeui]
components = "nativeui-components.json"
```

```json
{
  "formatVersion": 1,
  "categories": [{ "id": "charts", "title": "Graphiques" }],
  "components": [
    {
      "name": "Rating",
      "category": "input",
      "icon": "star",
      "description": "Note de zéro à cinq.",
      "template": "<Rating max=\"5\"/>",
      "properties": [
        { "name": "max", "type": "integer", "group": "behavior", "description": "Meilleure note.", "default": "5", "min": 1 }
      ]
    }
  ]
}
```

- `type` : `text`, `bool`, `integer`, `number`, `enum` (avec `values`), `icon`, `color`.
- `group` : `identity`, `content`, `size`, `spacing`, `layout`, `appearance`,
  `behavior`, `accessibility`.
- `platforms` : systèmes où la propriété a un effet ; absent, tous.
- Le module enregistre les mêmes éléments avec `markup::register_element`. Une
  application fait de même pour ses propres composants.

Un nom déjà pris, une catégorie inconnue ou un autre `formatVersion` font refuser le
fichier entier ; le projet s'ouvre quand même, et l'erreur est dans `modules[].error`.

## Aperçu

`preview` dessine une vue comme sur un système et un appareil donnés, sans fenêtre, sans
toolkit et **sans exécuter l'application**. Ce n'est pas un backend : rien ne peut s'en
servir pour livrer une application.

| Partie | D'où elle vient |
|---|---|
| Widgets et propriétés | mêmes créations que `nativeui::markup`, comparées par un test sur chaque composant et chaque valeur du registre |
| Styles `.nuis`, `@platform`, `@scheme`, matériaux | `nativeui-core`, le code de l'application |
| Mise en page | celle du backend UIKit, aux règles communes à tous les backends |
| Mesures, couleurs, formes des contrôles | profil de la plateforme : valeurs **indicatives** |
| Texte | mesuré en Inter, quel que soit le système |

Le niveau de fidélité est donc toujours « simulé » (`fidelity`). Le niveau « natif »
demande de lancer l'application sur le système.

Profils : `windows`, `linux`, `macos`, `android-phone`, `android-small`,
`android-tablet`, `iphone`, `iphone-se`, `ipad`.

Les gestes marchent sur l'image : cliquer, cocher, choisir, taper, défiler, tirer un
curseur ou une poignée. Un évènement est **annoncé** (`on:click="save"`), pas exécuté.
Deux éléments liés à la même donnée changent ensemble. Ce que les gestes ont changé
reste après une modification du code, sauf là où le code a changé la valeur.

Chaque image vient avec ses remarques (`notes`) :

| `kind` | Sens |
|---|---|
| `preview` | l'aperçu ne peut pas le montrer : contenu créé par le code, composant d'un module, liaison, transparence… |
| `platform` | ce système ne le fait pas, ou autrement |
| `layout` | défaut probable sur cet appareil : texte coupé, contenu trop haut, cible trop petite, champ sous le clavier |

Ne sont pas simulés : les animations, le contraste élevé, la taille de texte choisie par
l'utilisateur, l'écriture de droite à gauche, la sélection et le curseur au milieu d'un
texte, le calendrier.

## Ligne de commande

`nativeui-tools preview vue.nuiv --profile iphone --dark --output vue.svg` dessine une
vue avec les styles de son application ; les remarques vont sur la sortie d'erreur.

`nativeui-tools --help` donne la liste. `check` rend 1 s'il y a une erreur, et écrit
`fichier:ligne:colonne: erreur: message`.

## Protocole

`nativeui-tools lsp` parle [LSP](https://microsoft.github.io/language-server-protocol/)
sur l'entrée et la sortie standard : diagnostics, complétion, survol, plan du document.
Le texte des documents ouverts vient de l'éditeur, pas du disque.

| Requête | Paramètres | Réponse |
|---|---|---|
| `nativeui/components` | `{uri?}` | registre, avec les modules du projet de ce fichier |
| `nativeui/project` | `{uri, reload?}` | `{project, error}` ; `project` est `null` hors d'un projet NativeUI |
| `nativeui/view` | `{textDocument}` | `{version, valid, root}` ; un élément : `{path, type, id, text, known, range, attributes, children}` |
| `nativeui/properties` | `{textDocument, path}` | `{version, component, properties}` : ce que l'inspecteur montre |
| `nativeui/edit` | `{textDocument, version, edit}` | `{version, edits}` : `TextEdit[]` de LSP |
| `nativeui/profiles` | `{}` | `{profiles, host}` ; un profil : `{id, title, form, width, height}`, `form` : `desktop`, `phone` ou `tablet` |
| `nativeui/preview` | `{textDocument, profile?, dark?, landscape?, width?, height?, styles?, input?, reset?}` | `{version, fidelity, scene, notes, events}` |

`styles` est la liste des **textes** des feuilles, de la plus faible à la plus forte.
`input` est un geste sur l'image précédente, appliqué avant de redessiner : `{type, x, y}`
avec `down`, `move` ou `up`, `{type: "scroll", x, y, dy}`, `{type: "text", text}`,
`{type: "key", key}` (`Backspace`, `Enter`, `Tab`, `Escape`, `Space`). `reset` oublie les
gestes. Un évènement : `{path, element, event, handler, value}`.

`scene` vaut `{width, height, ops}`. Les tracés vont du fond vers l'avant, les couleurs
sont en `#rrggbb` ou `#rrggbbaa`, `rect` vaut `[x, y, largeur, hauteur]` :

| `op` | Champs |
|---|---|
| `rect` | `rect`, `radius`, `fill?`, `stroke?`, `strokeWidth?` (contour à l'intérieur), `dashed?` |
| `text` | `x`, `y` (milieu de la ligne), `text`, `size`, `bold`, `mono`, `color`, `align` (0 : commence en `x`, 1 : finit en `x`) |
| `icon` | `rect`, `icon` (nom d'icône standard), `color` |
| `clip`, `unclip` | `rect` : limite la suite, jusqu'au `unclip` correspondant |

Un **chemin** désigne un élément par ses places successives : `[]` la racine, `[0, 2]`
le troisième enfant de son premier enfant.

| `edit.op` | Champs |
|---|---|
| `setAttribute` | `path`, `name`, `value` (`null` : retirer) |
| `setText` | `path`, `text` |
| `insert` | `parent`, `index`, `markup` ; un `id` déjà pris reçoit un numéro |
| `remove` | `paths` |
| `move` | `paths`, `parent`, `index` (place avant le déplacement) |
| `duplicate` | `paths` |
| `wrap` | `paths` du même parent, `element` |

Le projet est relu quand `Cargo.toml`, `Cargo.lock` ou un fichier de composants est
enregistré (`textDocument/didSave`, `workspace/didChangeWatchedFiles`).

## Garder les outils et NativeUI d'accord

`crates/nativeui-tooling/tests/registre.rs` construit avec la vraie bibliothèque chaque
composant du registre, avec chacun de ses attributs et de ses valeurs, et vérifie que
les deux lecteurs refusent les mêmes vues. `tests/apercu.rs` compare de même les widgets
de l'aperçu à ceux de la bibliothèque. Ajouter un élément à `nativeui::markup` sans
l'ajouter à `components.json` fait échouer ce test.
