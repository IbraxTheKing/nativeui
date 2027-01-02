# Stabilité de l'API

NativeUI suit le [versionnage sémantique](https://semver.org/lang/fr/) à partir
de la version 1.0. Les versions **1.0.0-rc** préparent la 1.0.0 : leur API est
celle de la 1.0, sauf défaut trouvé d'ici là, noté « rupture » au
[journal](../../CHANGELOG.md).

| Version | Peut contenir |
|---|---|
| corrective, 1.0.**x** | des corrections |
| mineure, 1.**x**.0 | des ajouts, des éléments dépréciés |
| majeure, **x**.0.0 | des changements incompatibles |

## Ce qui est garanti

| Partie | Niveau |
|---|---|
| `nativeui` et son `prelude` : widgets, dispositions, fenêtres, `Property`, `Signal`, modèles, canaux, vues `.nuiv`, styles `.nuis` | **Stable** : toute la 1.x |
| `nativeui-mobile` : navigation, gestes, zones sûres | **Stable** ; pas encore essayé sur un appareil réel |
| `Capability`, `Support`, `PlatformError`, cycle de vie | **Stable** |
| [`Backend`, `Mutation`, `Prop`, `UiEvent`, `WidgetKind`](#contrat-des-backends), `nativeui_core::Context` | **Contrat des backends** : règle à part |
| `CodeEditorView`, `nativeui::editor` | **Expérimental** : peut changer dans une version mineure, noté au journal |
| `nativeui::native` | **Expérimental** : suit les versions des toolkits (`gtk4`, `objc2`, `windows`, `jni`) |
| `nativeui.h`, bibliothèque `nativeui_c` | **Provisoire** (ABI 0.x) : versionnée à part, voir [versions.md](../ffi/versions.md) |
| `nativeui_core::testing`, `nativeui-conformance`, éléments `#[doc(hidden)]` | **Interne** : aucune garantie |

Le comportement compte aussi : ce que décrit la documentation d'un élément
stable ne change pas dans la 1.x. L'apparence, elle, suit le système.

## Ce qui n'est pas une rupture

- Une nouvelle variante dans une énumération `#[non_exhaustive]` (`Key`,
  `StandardIcon`, `DrawOp`, `Capability`…) : prévoir une branche `_`.
- Un nouveau champ dans une structure de réglages qui implémente `Default`
  (`Appearance`, `AccessibleState`, `Look`, `GestureSettings`…) : la construire
  avec `..Default::default()`.
- Une nouvelle méthode sur un type ou sur `WidgetExt`.
- Une nouvelle [fonctionnalité Cargo](couches.md#fondamental-et-facultatif).
- Une capacité qui passe de `Unsupported` à `Supported`.
- Une version de Rust plus récente exigée, dans une version mineure seulement,
  et publiée depuis au moins six mois. Aujourd'hui : **1.85**.
- Une version de système plus récente exigée, dans une version mineure
  seulement, quand son éditeur ne maintient plus l'ancienne.

## Dépréciation

Un élément stable n'est jamais retiré dans la 1.x. Il est d'abord marqué
`#[deprecated]`, avec le nom qui le remplace, et continue de fonctionner jusqu'à
la version majeure suivante.

## Contrat des backends

`Mutation`, `Prop`, `WidgetKind` et `UiEvent` sont volontairement exhaustives :
quand une version ajoute un widget, le compilateur montre à l'auteur d'un backend
ce qu'il doit traiter, au lieu de le laisser l'ignorer.

- Une version **mineure** peut ajouter une variante, un champ, ou une méthode de
  `Backend` pourvue d'une version par défaut.
- Une version **corrective** n'y touche pas.
- Le contrat est versionné avec `nativeui-platform` : la version de cette crate
  est celle du contrat.

Un backend tiers dépend donc de `nativeui-platform = "~1.0"` (dès la 1.0.0 ;
`"=1.0.0-rc.5"` d'ici là), et une application
qui n'utilise que `nativeui` n'est pas concernée. Voir
[Écrire un backend](../guides/ecrire-un-backend.md).

## Vérification

`tools/verifier_api.sh` compare l'API à une version de référence avec
`cargo-semver-checks`. La CI le lance sur chaque pull request : une rupture sans
nouveau numéro majeur bloque. Elle vérifie aussi que chaque élément public est
documenté et que tout compile avec Rust 1.85.

## Contrat des modèles

1. Un `ListChange` est émis **après** la modification : le modèle contient déjà
   son nouveau contenu.
2. Rejouer les changements dans l'ordre sur une copie redonne le modèle
   (`crates/nativeui-core/tests/modele.rs`, 2 000 opérations aléatoires).
3. Ajouter ou retirer zéro élément, ou viser un index absent, n'émet rien.
   `set` et `update` émettent toujours : le modèle ne compare pas les valeurs.
4. `ListChange` est `#[non_exhaustive]` : traiter une variante inconnue comme
   `Reset`.

## Contrat des vues

1. **Même vocabulaire partout** : `model()` ou `rows()`, `selected()`,
   `set_selected(Option<…>)`, `selection_changed()`, `scroll_to(index)`.
   `ListWidget` garde les noms de Qt (`current_row`).
2. La sélection suit son élément quand le modèle change, pas sa position. Un
   `Reset` ne la garde que si `set_key` donne une identité aux éléments.
3. Le délégué ne doit pas supposer combien de fois il est appelé, ni pour quel
   élément une ligne a servi avant : une ligne est recyclée.
4. `RowState` et `TreeRowState` sont `#[non_exhaustive]` : NativeUI les
   construit, l'application les lit.

Les changements incompatibles faits avant la 1.0 sont dans le
[journal](../../CHANGELOG.md).
