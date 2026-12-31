# Core

`nativeui-core` tient l'arbre des widgets, l'état et les styles, entre l'API et le système. Une application n'en a pas besoin ; un test ou un module avancé, parfois.

```rust
use nativeui::prelude::*;
use nativeui_core::{testing::{presets, RecordingBackend}, Context};

Context::install(RecordingBackend::new(presets::linux_gtk()));
let page = VBoxLayout::new();
let label = Label::new("Bonjour");
page.add_widget(&label);

let tree = Context::current();
assert_eq!(tree.parent(label.widget_id()), Some(page.widget_id()));
assert_eq!(tree.children(page.widget_id()), vec![label.widget_id()]);
```

Cette crate peut changer dans une version mineure : voir [Stabilité de l'API](../../architecture/stabilite-api.md). La place de chaque couche est décrite dans [Couches](../../architecture/couches.md).
