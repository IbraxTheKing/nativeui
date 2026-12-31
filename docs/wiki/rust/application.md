# Application

`Application` est le point de départ : elle relie NativeUI à l'interface du système et fait tourner la boucle d'événements. Une seule par processus, créée **avant** tout widget, sur le thread principal.

```rust,no_run
use nativeui::prelude::*;

fn main() {
    let app = Application::new("org.exemple.bonjour");
    let window = MainWindow::new();
    window.set_window_title("Bonjour");
    window.set_central_widget(&Label::styled("Bonjour !", TextStyle::Title));
    window.show();
    app.exec();
}
```

L'identifiant est celui de l'application pour le système (`org.exemple.bonjour`) : il sert aux notifications, au regroupement des fenêtres et aux réglages. Ne pas en changer après la première version.

### Quand l'interface n'est pas disponible

`Application::new` panique si le système n'a pas d'affichage. Un programme qui sait travailler sans fenêtre emploie `try_new` :

```rust,no_run
use nativeui::prelude::*;

match Application::try_new("org.exemple.outil") {
    Ok(app) => { app.exec(); }
    Err(e) => eprintln!("Pas d'interface : {e}. Suite en ligne de commande."),
}
```

### Suivre la vie de l'application

```rust,no_run
use nativeui::prelude::*;

let app = Application::new("org.exemple.notes");
app.lifecycle().connect(|e| match e {
    LifecycleEvent::ApplicationSuspended => println!("en arrière-plan : tout enregistrer"),
    LifecycleEvent::ApplicationClosing => println!("dernière occasion de lire les widgets"),
    _ => {}
});
app.appearance_changed().connect(|a| println!("sombre : {}", a.dark));
```

Sur Android et iOS, le système tient la boucle : `exec` rend la main tout de suite et l'application continue de vivre. L'ordre exact des étapes est dans [Cycle de vie et threads](../../architecture/cycle-de-vie-et-threads.md).
