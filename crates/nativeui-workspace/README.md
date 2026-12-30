# nativeui-workspace

Espace de travail pour [NativeUI](https://github.com/IbraxTheKing/nativeui) : des
documents en onglets au centre, des panneaux à gauche, à droite et en bas, et une
disposition qui s'enregistre.

```rust
use nativeui_workspace::{Side, Workspace};

let workspace = Workspace::new();
workspace.add_panel(Side::Left, "files", "Fichiers", &tree);
workspace.open("notes.md", "notes.md", || editor("notes.md"));
window.set_central_widget(&workspace);

// En quittant, puis au lancement suivant :
std::fs::write("disposition", workspace.layout().to_string())?;
workspace.restore(&saved.parse()?, |id| Some((id.to_string(), editor(id))));
```

Un document modifié ne se ferme pas sans l'accord de l'application.
