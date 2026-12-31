# Images et retours

Montrer une icône, une image, une progression, une information.

```rust,no_run
use nativeui::prelude::*;

let icon = Icon::sized(StandardIcon::Warning, 24);
icon.set_tone(Tone::Warning);

let progress = Property::new(0.0);
let bar = ProgressBar::new();
bar.set_range(0.0, 100.0);
bar.bind_value(&progress);

let notice = InfoBar::new("Mise à jour prête", "Elle s'installera à la fermeture.", Tone::Accent);
notice.set_closable(true);
notice.set_action("restart", "Redémarrer");
notice.action_triggered().connect(|id| println!("{id}"));
```

- **Durée connue** : `ProgressBar`. **Inconnue** : `Spinner`.
- **Information durable** dans la page : `InfoBar`. **Passagère** : `MainWindow::toast`.

### Une image

`ImageView` reçoit des pixels, quatre octets chacun : rouge, vert, bleu, opacité. Décoder un fichier PNG ou JPEG revient à la crate de votre choix.

```rust,no_run
use nativeui::prelude::*;

let image = ImageView::new();
image.set_rgba(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]);  // un pixel rouge, un bleu
```

### Icônes

`StandardIcon` nomme une idée ; chaque système montre la sienne (Fluent, SF Symbols, Adwaita, Material). `set_look` choisit à la place des icônes communes, embarquées. Dans une vue `.nuiv`, le nom s'écrit en minuscules avec des tirets : `folder-open`.
