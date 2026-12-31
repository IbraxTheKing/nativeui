# Tests

`RecordingBackend` joue le système sans écran. Une interface se teste ainsi avec `cargo test`, sur n'importe quelle machine, en imitant n'importe quel système.

```toml
[dev-dependencies]
nativeui-core = "1.0.0-rc"
nativeui-platform = "1.0.0-rc"
```

```rust
use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_core::Context;
use nativeui_platform::UiEvent;

let backend = RecordingBackend::new(presets::windows11());
Context::install(backend.clone());

let count = Property::new(0);
let button = PushButton::new("Ajouter");
let c = count.clone();
button.clicked().connect(move |_| c.update(|n| *n += 1));

backend.fire(UiEvent::Clicked(button.widget_id()));   // l'utilisateur clique
assert_eq!(count.get(), 1);
```

- `fire` joue un événement, `answer_dialog` et `answer_file_dialog` répondent à un dialogue.
- `take_log` rend tout ce que l'application a demandé au système depuis le dernier appel.
- `run_pending` livre ce qui attend : canaux, fonctions renvoyées sur le thread de l'interface.
- `presets` imite chaque système avec ses capacités. Essayer au moins celui qui en a le moins.

`RecordingBackend` ne dessine rien : le rendu réel se vérifie avec les [tests de conformité](../../architecture/conformite.md), sur le vrai système.
