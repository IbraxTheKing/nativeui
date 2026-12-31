# Conteneurs

Un conteneur montre un contenu à sa façon : dans une carte, avec un défilement, en onglets, en volets.

| Je veux… | J'utilise |
|---|---|
| détacher un groupe du fond | `Card` |
| faire défiler ce qui dépasse | `ScrollArea` |
| deux volets à la limite déplaçable | `Splitter` |
| des documents en onglets | `TabWidget` |
| une page à la fois, sans onglets | `StackedWidget` |
| un détail à déplier | `Expander` |

### Deux volets

```rust,no_run
use nativeui::prelude::*;

let files = ListWidget::new();
let documents = TabWidget::new();
let split = Splitter::new(Orientation::Horizontal);
split.set_start(&files);
split.set_end(&documents);
split.set_position(260);            // largeur du volet gardé, le premier par défaut
split.moved().connect(|px| println!("à retenir pour la prochaine fois : {px}"));
```

### Des onglets que l'on ferme

```rust,no_run
use nativeui::prelude::*;

let tabs = TabWidget::new();
let page = TextEdit::code();
let i = tabs.add_tab(&page, "main.rs");
tabs.set_tab_modified(i, true);
tabs.close_requested().connect({
    let tabs = tabs.clone();
    move |&i| tabs.remove_tab(i)    // à l'application de décider
});
```

### Une page à la fois

```rust,no_run
use nativeui::prelude::*;

let steps = StackedWidget::new();
steps.add_widget(&Label::new("1. Choisir"));
steps.add_widget(&Label::new("2. Vérifier"));
steps.set_transition(StackTransition::Platform);  // celle du système
steps.set_current_index(1);
```
