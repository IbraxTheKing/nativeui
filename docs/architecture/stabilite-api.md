# Stabilité de l'API

NativeUI est en 0.1 : une version peut encore casser l'API, mais pas sans le
dire. Chaque partie a un niveau, et tout changement incompatible est noté dans
la [feuille de route](feuille-de-route.md#changements-incompatibles-phase-1).

| Niveau | Engagement |
|---|---|
| **Stable** | Pas de changement incompatible avant la version suivante majeure (0.x → 0.x+1), et seulement après une version où l'ancien nom est déprécié. |
| **En cours** | La forme générale est fixée ; des signatures peuvent changer d'une version à l'autre, notées. |
| **Expérimental** | Peut changer ou disparaître. |

## Modèles et vues

| Type | Niveau |
|---|---|
| `Property`, `Signal` | Stable |
| `ListModel`, `ListChange` | Stable |
| `ListView` (`new`, `with_binder`, `set_filter`) | Stable |
| `VirtualListView`, `RowState` | Stable |
| `VirtualTreeView`, `TreeRow`, `TreeRowState` | Stable |
| `ListWidget`, `TreeView` (listes et arbres natifs) | Stable |
| Canaux (`channel`, `bounded_channel`, `latest_channel`, `batch_channel`) | Stable |
| `Canvas`, `DrawOp` | En cours |
| `CodeEditorView`, `nativeui::editor` | Expérimental |
| `nativeui::native` | Expérimental (suit les toolkits) |
| `Backend`, `Mutation`, `Prop`, `UiEvent` (auteurs de backends) | En cours, jusqu'au contrat `Backend` 1.0 |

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
   `set_selected(Option<usize>)`, `selection_changed()`, `scroll_to(index)`.
   `ListWidget` garde les noms de Qt (`current_row`).
2. La sélection suit son élément quand le modèle change, pas sa position. Un
   `Reset` ne la garde que si `set_key` donne une identité aux éléments.
3. Le délégué ne doit pas supposer combien de fois il est appelé, ni pour quel
   élément une ligne a servi avant : une ligne est recyclée.
4. `RowState` et `TreeRowState` sont `#[non_exhaustive]` : NativeUI les
   construit, l'application les lit.

## Changements incompatibles (phase 4)

| Avant | Après |
|---|---|
| `match` exhaustif sur `ListChange` | ajouter `_ => …` (comme `Reset`) |
| `RowState { … }`, `TreeRowState { … }` construits ou destructurés sans `..` hors de NativeUI | lire les champs |
| `match` exhaustif sur `UiEvent` (backends tiers, tests) | nouvelle variante `TextPreedit` |
