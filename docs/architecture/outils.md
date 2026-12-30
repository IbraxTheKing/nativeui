# Outils de développement

`nativeui-tooling` réunit ce qu'un éditeur ou un concepteur graphique doit savoir de
NativeUI. Elle ne dépend que de `nativeui-core` et de `nativeui-platform` : ni fenêtre,
ni toolkit. NativeUI ne dépend pas d'elle.

```
Europa nUI (EuropaIDE)      autre éditeur, CI
        │                        │
        └──── nativeui-tools ────┘     LSP + requêtes nativeui/…, ou ligne de commande
                    │
             nativeui-tooling
   registre · vues · vérification · projets
                    │
        nativeui-core, nativeui-platform
```

| Service de la spécification d'Europa nUI | Où |
|---|---|
| Component Registry | `registry`, `nativeui/components` |
| UI Description Service | `document`, `edit`, `check`, `nativeui/view`, `nativeui/edit` |
| Module Manager | `project` (lecture seulement) |
| Preview Engine, Platform Profiles, Inspector Protocol, Environment Manager, Debug Integration | à venir |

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

## Ligne de commande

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
les deux lecteurs refusent les mêmes vues. Ajouter un élément à `nativeui::markup` sans
l'ajouter à `components.json` fait échouer ce test.
