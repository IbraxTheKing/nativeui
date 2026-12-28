# nativeui

Une interface décrite une fois en Rust, affichée avec les **contrôles natifs** de
chaque système : GTK 4 et libadwaita, WinUI 3, AppKit, Android, UIKit.

```rust,no_run
use nativeui::prelude::*;

let app = Application::new("org.exemple.bonjour");
let window = MainWindow::new();
window.set_window_title("Bonjour");
window.set_central_widget(&Label::styled("Bonjour !", TextStyle::Title));
window.show();
app.exec();
```

[Démarrer](https://github.com/IbraxTheKing/nativeui/blob/main/docs/guides/demarrage.md)

Licence : MIT ou Apache 2.0, au choix.
