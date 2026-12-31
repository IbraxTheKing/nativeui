# Outils

`nativeui-tooling` est à la fois une commande et une bibliothèque, pour les éditeurs, les concepteurs graphiques et l'intégration continue. Elle ne dépend d'aucun toolkit.

```sh
cargo install --git https://github.com/IbraxTheKing/nativeui nativeui-tooling
nativeui-tools new mon-appli                    # un projet prêt à lancer
nativeui-tools check ui/main_window.nuiv        # fautes d'une vue ou d'un style
```

Comme bibliothèque :

```rust
use nativeui_tooling::{check, document::Document, edit::{self, Edit}, registry::Registry};

let source = "<VBox>\n    <Button id=\"ok\">OK</Button>\n</VBox>\n";
let view = Document::parse(source);
let registry = Registry::builtin();
assert!(check::check_view(&view, &registry).is_empty());

// Modifier sans toucher au reste du fichier : espaces et commentaires sont gardés.
let path = view.path_of_id("ok").unwrap();
let change = Edit::SetAttribute { path, name: "icon".into(), value: Some("check".into()) };
let edits = edit::plan(&view, &change).unwrap();
assert!(edit::apply(source, &edits).contains("icon=\"check\""));
```

`preview` dessine une vue sans la lancer, avec l'allure approchée de neuf systèmes et appareils. Le serveur de langage et son protocole sont décrits dans [Outils](../../architecture/outils.md).
