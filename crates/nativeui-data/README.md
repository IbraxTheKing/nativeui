# nativeui-data

Données pour [NativeUI](https://github.com/IbraxTheKing/nativeui) :

- `SortFilter` : une vue triée et filtrée d'un `ListModel`, tenue à jour sans tout
  recalculer ;
- `Resource` : une valeur chargée sur un autre thread, avec ses états « en cours »,
  « prête » et « en échec » ;
- `Table` : un tableau virtualisé, trié par ses en-têtes.

```rust
use nativeui_data::{Column, Table};

let table = Table::new(&files, |f: &File| f.id, vec![
    Column::new("Nom", |f: &File| f.name.clone()).sorted_by(|a, b| a.name.cmp(&b.name)),
    Column::new("Taille", |f: &File| size(f.bytes)).width(90).align_end().sorted_by(|a, b| a.bytes.cmp(&b.bytes)),
]);
table.data().set_filter(|f| f.name.contains("rapport"));
page.add_widget(&table);
```
