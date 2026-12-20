# Canaux et grandes listes (phase 2)

Fiche d'évolution, § 4 (virtualisation) et § 5 (communication).

## Canaux vers le thread UI

| Fonction | Type (fiche § 5.2) | Capacité | Canal plein | Livraison |
|---|---|---|---|---|
| `channel()` | UnboundedChannel | illimitée | — | chaque valeur, dans l'ordre |
| `bounded_channel(cap)` | BoundedChannel | `cap` | `send` attend (backpressure) ; `try_send` → `TrySendError::Full` | chaque valeur, dans l'ordre |
| `latest_channel()` | LatestChannel | 1 | la valeur non lue est remplacée | la dernière seulement |
| `batch_channel()` + `attach_batch(max, f)` | BatchChannel | illimitée | — | par lots de `max` au plus, dans l'ordre |

`attach_batch` fonctionne aussi sur un canal borné : c'est la combinaison
conseillée pour les diagnostics d'un IDE (backpressure + une mise à jour
d'interface par tour de boucle).

### Garanties

- Le closure attaché s'exécute toujours sur le thread UI.
- Ordre FIFO : par `Sender`, et globalement dans l'ordre d'entrée dans le canal.
- Toute valeur acceptée est livrée (sauf `latest_channel`, qui écrase, et
  un `Receiver` libéré sans `attach`).
- Un seul réveil en attente par canal : mille envois rapides ne postent
  qu'une closure dans la file du système (avant : une par envoi).
- Le thread UI n'est jamais monopolisé : au plus `MAX_PER_WAKE` (256)
  valeurs ou un lot par réveil, la suite au tour de boucle suivant.
- `send` sur un canal borné plein bloque l'appelant : jamais depuis le
  thread UI (utiliser `try_send`).
- Séparer les flux : un canal par nature d'événement (critique, ordinaire
  ou regroupable), pour qu'un flux massif ne retarde pas un événement
  critique.

## Modèles de liste

`ListModel` émet un seul changement par opération groupée :
`insert_many`, `extend`, `remove_range`, `truncate`, et `retain` (un
`Removed` par bloc d'éléments consécutifs).

## `VirtualListView` : véritable virtualisation

Les quatre rôles de la fiche (§ 4.2) :

| Rôle | Dans NativeUI |
|---|---|
| Modèle | `ListModel<T>` |
| Délégué | `create() -> W` (ligne vide) + `bind(&W, &T, RowState)` |
| Virtualiseur | `VirtualListView` : lignes visibles + `overscan` (8 par défaut) |
| Conteneur | `ScrollArea` native : `[espace haut, lignes…, espace bas]` |

Fonctionnement :

- Le backend signale la partie visible (`Prop::ReportViewport` →
  `UiEvent::ViewportChanged { offset, height }`, capacité
  `ViewportEvents`) : GTK (`GtkAdjustment`), WinUI (`ScrollViewer.ViewChanged`
  et `SizeChanged`), AppKit (notifications de la `NSClipView`).
- Seules les lignes visibles et préchargées ont un widget ; elles sont
  créées à la demande, puis **recyclées** : au défilement, aucune n'est
  créée ni détruite, seules les liaisons changent.
- Changements du modèle : `Changed` relie une seule ligne (rien si elle
  est hors écran) ; `Inserted`, `Removed` et `Reset` relient seulement les
  lignes visibles. Jamais de destruction de toute la liste.
- Sélection : décalée par les insertions et suppressions, effacée si
  l'élément disparaît, retrouvée après un `Reset` grâce à `set_key`.
  `set_selected` fait défiler jusqu'à la ligne (`Prop::ScrollOffset`).
- Grandes collections : testé avec 100 000 éléments (tests) et 1 000 000
  (exemple `grande_liste` : 37 widgets de ligne sous GTK).
- Sans `ViewportEvents`, la liste crée toutes ses lignes et le signale
  (`report_unsupported_capability`) : pas de dégradation silencieuse.

Contrainte : hauteur de ligne uniforme (`row_height`), comme
`QListView::setUniformItemSizes`.

`ListView` reste disponible pour les listes courtes à hauteurs libres et
animées. Avec `ListView::with_binder`, un `Changed` ou un `Reset` relie les
lignes existantes au lieu de les recréer.

## Préparation de `TreeView`

Même principe que `VirtualListView`, sur un arbre **aplati** :

1. un modèle d'arbre (nœuds, enfants chargés à la demande) ;
2. une liste des lignes visibles `(nœud, profondeur, déplié)` tenue à jour
   de façon incrémentale : déplier un nœud = `insert_many` de ses
   descendants visibles juste après lui, replier = `remove_range` ;
3. cette liste alimente un `VirtualListView` dont le délégué dessine
   l'indentation et le chevron.

Les arbres natifs actuels (`WidgetKind::Tree`, `Prop::TreeItems`) et les
`ItemList` (`Prop::ListItems`) reçoivent encore toutes leurs lignes à
chaque mise à jour : leur version incrémentale et virtualisée est la suite
de cette phase.
