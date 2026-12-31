# Module Espace de travail

`nativeui-workspace` : des documents en onglets au centre, des panneaux autour, et une disposition que l'on retrouve au lancement suivant.

```toml
[dependencies]
nativeui-workspace = { git = "https://github.com/IbraxTheKing/nativeui", tag = "{version}" }
```

```rust,no_run
use nativeui::prelude::*;
use nativeui_workspace::{Layout, Side, Workspace};

let workspace = Workspace::new();
workspace.add_panel(Side::Left, "files", "Fichiers", &ListWidget::new());
workspace.open("notes.txt", "notes.txt", || TextEdit::new());
workspace.set_modified("notes.txt", true);

workspace.close_requested().connect({
    let workspace = workspace.clone();
    move |id| if !workspace.is_modified(id) { workspace.close(id) }
});

// Enregistrer la disposition, puis la retrouver.
let saved = workspace.layout().to_string();
if let Ok(layout) = saved.parse::<Layout>() {
    workspace.restore(&layout, |id| Some((id.to_string(), TextEdit::new())));
}
```

Un document déjà ouvert n'est pas recréé : `open` le remet au premier plan.
