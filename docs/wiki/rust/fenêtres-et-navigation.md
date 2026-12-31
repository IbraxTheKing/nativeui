# Fenêtres et navigation

`MainWindow` est une fenêtre complète, avec les éléments que chaque système y met : barre de titre, barre latérale, actions, recherche, menus. On décrit ce qu'elle contient ; le système décide où cela va.

| Je veux… | J'utilise |
|---|---|
| un seul contenu | `set_central_widget` |
| plusieurs pages et une barre latérale | `add_page`, `add_footer_page` |
| un bouton dans la barre de la fenêtre | `add_action` |
| des menus | `set_menu_bar` |
| une recherche | `enable_search`, `search_changed` |
| un message bref | `toast` |

### Des pages dans une barre latérale

```rust,no_run
use nativeui::prelude::*;

let window = MainWindow::new();
window.set_window_title("Atelier");
window.resize(960, 640);

let home = VBoxLayout::with_spacing(12);
let settings = VBoxLayout::with_spacing(12);
window.add_page(NavItem::new("home", "Accueil", StandardIcon::Home).with_badge("3"), &home);
window.add_footer_page(NavItem::new("settings", "Réglages", StandardIcon::Settings), &settings);

let add = Action::new("add", "Ajouter").with_icon(StandardIcon::Add).with_shortcut("Primary+N");
add.triggered().connect(|_| println!("nouvel élément"));
window.add_action(&add);

window.enable_search("Rechercher…");
window.search_changed().connect(|text| println!("cherche {text}"));
window.show();
```

`Primary` est Ctrl sous Windows et Linux, ⌘ sous macOS.

### Demander avant de fermer

```rust,no_run
use nativeui::prelude::*;

let window = MainWindow::new();
let modified = Property::new(true);
window.set_confirm_close(true);
window.close_requested().connect({
    let window = window.clone();
    move |_| {
        if !modified.get() {
            return window.close();
        }
        let to_close = window.clone();
        let _ = system::confirm(Some(&window), "Fermer sans enregistrer ?", "Les changements seront perdus.", "Fermer", move |yes| {
            if yes { to_close.close() }
        });
    }
});
```

### S'adapter à la largeur

```rust,no_run
use nativeui::prelude::*;

let window = MainWindow::new();
let details = VBoxLayout::new();
let side = details.clone();
window.add_breakpoint(700, move |narrow| side.set_visible(!narrow));
```

Une fenêtre fermée est détruite avec ses widgets. Pour plusieurs fenêtres qui partagent un état, voir [État et événements](../../guides/etat-et-evenements.md#plusieurs-fenêtres).
