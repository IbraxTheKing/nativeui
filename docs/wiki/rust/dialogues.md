# Dialogues et bulles

| Je veux… | J'utilise |
|---|---|
| une confirmation | `system::confirm` |
| un texte court | `system::ask_text` |
| un message avec ses boutons | `system::show_dialog` |
| un fichier ou un dossier | `system::show_file_dialog` |
| mon propre contenu, dans un dialogue | `Dialog` |
| mon propre contenu, attaché à un widget | `Popover` |

La réponse arrive par une fonction, sur le thread de l'interface, toujours **après** le retour de l'appel. Si l'appel rend `Err`, rien ne s'est ouvert et la fonction ne sera pas appelée.

### Questions du système

```rust,no_run
use nativeui::prelude::*;
use nativeui::system::{self, FileDialog, FileDialogMode};

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let window = MainWindow::new();
system::confirm(Some(&window), "Supprimer 3 fichiers ?", "Ils iront à la corbeille.", "Supprimer", |yes| {
    if yes { println!("supprimés") }
})?;

system::show_file_dialog(
    Some(&window),
    FileDialog {
        mode: FileDialogMode::OpenFiles,
        title: "Choisir des images".into(),
        filters: vec![FileFilter::new("Images", &["png", "jpg"])],
        ..Default::default()
    },
    |paths| println!("{} fichier(s)", paths.len()),   // vide : l'utilisateur a renoncé
)?;
# Ok(()) }
```

### Un dialogue à soi

```rust,no_run
use nativeui::prelude::*;

let window = MainWindow::new();
let name = LineEdit::new();
let dialog = Dialog::new(&window, "Nouveau projet");
dialog.set_content(&name);
dialog.add_button("cancel", "Annuler", ButtonRole::Cancel);
dialog.add_button("create", "Créer", ButtonRole::Default);
dialog.response().connect(move |id| {
    if id == "create" { println!("créer {}", name.text()) }
});
dialog.show();
```

### Une bulle

```rust,no_run
use nativeui::prelude::*;

let button = PushButton::new("Filtres");
let filters = Popover::new(&button);
filters.set_content(&CheckBox::new("Non lus seulement", false));
button.clicked().connect(move |_| filters.show());
```

Deux types s'appellent `Dialog` : celui du `prelude`, un dialogue à votre contenu, et `system::Dialog`, la description d'un message du système.
