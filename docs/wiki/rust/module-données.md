# Module Données

`nativeui-data` : un tableau trié et virtualisé, une vue triée et filtrée d'une liste, un chargement en arrière-plan.

```toml
[dependencies]
nativeui-data = { git = "https://github.com/IbraxTheKing/nativeui", tag = "{version}" }
```

```rust,no_run
use nativeui::prelude::*;
use nativeui_data::{Column, Load, Resource, Table};

#[derive(Clone, PartialEq)]
struct Person { id: u64, name: String, age: u32 }

let people = ListModel::new();
let table = Table::new(&people, |p: &Person| p.id, vec![
    Column::new("Nom", |p: &Person| p.name.clone()),
    Column::new("Âge", |p: &Person| p.age.to_string())
        .width(80)
        .align_end()
        .sorted_by(|a, b| a.age.cmp(&b.age)),
]);
table.data().set_filter(|p| p.age >= 18);
table.selection_changed().connect(|p| println!("{:?}", p.as_ref().map(|p| &p.name)));

// Charger hors du thread de l'interface.
let source = Resource::<Vec<Person>>::new();
table.own(source.state().observe(move |state| match state {
    Load::Ready(list) => { people.clear(); people.extend(list.clone()); }
    Load::Failed(e) => eprintln!("{e}"),
    _ => {}
}));
source.load(|| Ok(vec![Person { id: 1, name: "Ada".into(), age: 36 }]));
```

La clé rendue par la deuxième fonction garde la sélection sur la même ligne quand la liste est triée, filtrée ou rechargée.
