# Listes et arbres

Une `ListModel` contient les données ; une vue les montre. Modifier le modèle suffit : la vue ajoute, retire ou refait seulement les lignes concernées.

| Contenu | J'utilise |
|---|---|
| des lignes simples, avec titre, sous-titre et icône | `ListWidget` |
| quelques dizaines de lignes à soi | `ListView` |
| des milliers de lignes, ou plus | `VirtualListView` |
| un arbre connu d'avance | `TreeView` |
| un grand arbre, ou chargé à la demande | `VirtualTreeView` |
| un tableau trié et filtré | `Table`, du module `nativeui-data` |

### Un million de lignes

```rust,no_run
use nativeui::prelude::*;

let numbers = ListModel::from_vec((0..1_000_000).collect::<Vec<u32>>());
let view = VirtualListView::new(
    &numbers,
    32,                                              // hauteur d'une ligne
    || Label::new(""),                               // crée une ligne vide
    |label, n: &u32, _state| label.set_text(format!("Ligne {n}")),
);
view.set_vexpand(true);
view.selection_changed().connect(|i| println!("choix : {i:?}"));
numbers.push(1_000_000);
```

Il n'existe de widgets que pour les lignes visibles ; ils servent à d'autres au défilement. La fonction qui remplit une ligne doit donc tout régler à chaque fois, sans supposer ce qu'elle montrait avant.

### Une ligne à soi

```rust,no_run
use nativeui::prelude::*;

#[derive(Clone)]
struct Task { title: String, done: bool }

let tasks = ListModel::from_vec(vec![Task { title: "Relire".into(), done: false }]);
let view = ListView::new(&tasks, |task: &Task| CheckBox::new(&task.title, task.done));
view.set_filter(Some(|task: &Task| !task.done));
```

### Un arbre

```rust,no_run
use nativeui::prelude::*;

let item = |id, parent, title: &str| TreeItem { id, parent, title: title.into(), subtitle: None, icon: None, badge: None, expanded: true, draggable: false, drop_target: false };
let tree = TreeView::new();
tree.set_items(vec![item(1, None, "src"), item(2, Some(1), "main.rs")]);
tree.item_activated().connect(|id| println!("ouvrir {id}"));
```

Garanties des modèles et des vues : [Canaux et grandes listes](../../architecture/canaux-et-listes.md).
