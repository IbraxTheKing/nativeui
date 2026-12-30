# Canaux et grandes listes

Fiche d'évolution, § 4 (virtualisation) et § 5 (communication).

## Canaux vers le thread UI

Lequel choisir :

| Besoin | Canal |
|---|---|
| le cas général : quelques messages, tous importants | `channel()` |
| un producteur plus rapide que l'interface, rien à perdre | `bounded_channel(cap)` |
| une progression, une position, un état : seule la dernière valeur compte | `latest_channel()` |
| beaucoup de petites valeurs pour une même vue | `batch_channel()` + `attach_batch` |
| exécuter une fonction, une fois, sans valeur | `Context::dispatcher()` |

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
- `send` sur un canal borné plein bloque le thread de travail qui l'appelle.
  Depuis le thread UI, seul à vider le canal, l'attente n'aurait pas de fin :
  `send` y panique avec un message clair. Utiliser `try_send`.
- Séparer les flux : un canal par nature d'événement (critique, ordinaire
  ou regroupable), pour qu'un flux massif ne retarde pas un événement
  critique.

### Fermer et annuler

`attach` et `attach_batch` rendent une `Connection` :

```rust
let (tx, rx) = channel::<Resultat>();
// La réception s'arrête avec la page qui affiche les résultats.
page.own(rx.attach(move |r| liste.push(r)));

std::thread::spawn(move || {
    for dossier in dossiers {
        // `Err` : la page n'existe plus, inutile de continuer.
        if tx.send(analyser(dossier)).is_err() {
            return;
        }
    }
});
```

- **Côté interface** : défaire la connexion abandonne les valeurs en attente,
  réveille un `send` bloqué, et fait échouer tous les suivants.
- **Côté travail** : libérer tous les `Sender` termine le canal après la livraison
  des dernières valeurs.
- Ignorer la `Connection` garde la réception jusqu'à la fin des `Sender`.
- `SendError` et `TrySendError` implémentent `std::error::Error` et rendent la
  valeur qui n'est pas partie.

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

## `VirtualTreeView` : arborescence virtualisée

Même principe que `VirtualListView`, sur un arbre **aplati** :

1. l'arbre est décrit par trois fonctions : `key` (identifiant stable),
   `has_children` (dépliable, sans charger les enfants) et `children`
   (enfants d'un nœud, ou racines pour `None`) ; les enfants sont chargés
   **au premier dépliage** ;
2. une liste des lignes visibles `TreeRow { item, depth, expanded,
   has_children }` est tenue à jour de façon incrémentale : `expand` =
   un `insert_many` des descendants visibles juste après le nœud,
   `collapse` = un `remove_range` de son sous-arbre ;
3. cette liste alimente un `VirtualListView` dont le délégué reçoit
   `TreeRowState { index, depth, expanded, has_children, selected }` pour
   dessiner l'indentation et le chevron.

L'état déplié est retenu par clé : il survit au repli du parent et à
`reload()` ; la sélection suit son élément (par clé après un `reload`).
`refresh_children(i)` recharge un seul sous-arbre (dossier modifié).
Exemple : `cargo run -p nativeui --example grand_arbre` (100 000 racines).

```rust
let tree = VirtualTreeView::new(
    24,
    |p: &PathBuf| hash(p),
    |p| p.is_dir(),
    |parent| list_dir(parent.unwrap_or(&root)),
    || Label::new(""),
    |label, path, st| label.set_text(format!("{}{}", "  ".repeat(st.depth), name(path))),
);
```

## Listes et arbres natifs incrémentaux

Capacité `IncrementalLists` (GTK, WinUI, AppKit).

- **`ListWidget`** (`ItemList`) garde une copie de ses lignes ;
  `set_items` n'envoie que la différence (préfixe et suffixe communs
  gardés, `Splice::between`) sous forme de `Prop::ListItemsSplice { index,
  remove, insert }`, et rien si la liste est identique. `insert_items`,
  `remove_items` et `set_item` envoient directement leur `ListItemsSplice`.
  Les backends ne recréent que les lignes concernées : `gtk_list_box_insert`
  / `remove` (GTK), `InsertAt` / `RemoveAt` puis renommage des repères
  `nuirow-N` suivants (WinUI), `insertRowsAtIndexes` /
  `removeRowsAtIndexes` (AppKit). L'index sélectionné est conservé, comme
  avec `ListItems`. Une liste entièrement remplacée, ou un backend sans la
  capacité, reçoit `ListItems` en entier.
- **`TreeView`** (`Tree`) n'envoie rien pour une liste identique. GTK et
  WinUI comparent les lignes visibles (élément, profondeur, chevron) avec
  l'affichage précédent et ne recréent que celles qui diffèrent : déplier
  un nœud insère ses enfants sans reconstruire le reste. AppKit s'appuie
  sur `NSTableView`, déjà virtualisée nativement.
