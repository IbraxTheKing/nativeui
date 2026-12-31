# Boutons et menus

```rust,no_run
use nativeui::prelude::*;

let save = PushButton::with_icon(StandardIcon::Save, "Enregistrer");
save.set_style(ButtonStyle::Accent);          // l'action principale, une par écran
save.clicked().connect(|_| println!("enregistré"));

let delete = PushButton::new("Supprimer");
delete.set_style(ButtonStyle::Destructive);

let refresh = PushButton::with_icon(StandardIcon::Refresh, "");
refresh.set_accessible_name("Actualiser");    // une icône seule n'a pas de texte à lire
```

### Barre de menus

Une `Action` réunit un identifiant, un titre, une icône, un raccourci et un signal. La même sert dans un menu et dans la barre de la fenêtre.

```rust,no_run
use nativeui::prelude::*;

let window = MainWindow::new();
let open = Action::new("file.open", "Ouvrir…").with_shortcut("Primary+O");
let quit = Action::new("app.quit", "Quitter").with_shortcut("Primary+Q");
window.set_menu_bar(&[Menu::new("Fichier").action(&open).separator().action(&quit)]);
open.triggered().connect(|_| println!("ouvrir"));
quit.triggered().connect(|_| if let Some(app) = Application::instance() { app.quit() });
```

### Menu d'un bouton, clic droit

Ces deux menus se décrivent avec `MenuModel`. Le choix arrive par son identifiant.

```rust,no_run
use nativeui::prelude::*;

let menu = MenuModel::new("")
    .item(MenuItem::new("rename", "Renommer…").with_icon(StandardIcon::Edit))
    .separator()
    .item(MenuItem::new("delete", "Supprimer").destructive());

let more = PushButton::new("Plus");
set_button_menu(&more, Some(menu.clone()));
more.on_menu(|id| println!("choisi : {id}"));

let row = Label::new("rapport.pdf");
row.set_context_menu(Some(menu));
row.on_menu(|id| println!("choisi : {id}"));
```
