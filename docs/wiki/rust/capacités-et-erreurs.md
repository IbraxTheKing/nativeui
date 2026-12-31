# Capacités et erreurs

Les systèmes ne savent pas tous faire la même chose. NativeUI le dit au lieu de le cacher : on peut demander **avant**, et un appel impossible rend une erreur **après**.

```rust,no_run
use nativeui::prelude::*;
use nativeui::system;

let app = Application::new("org.exemple.capacites");
let caps = app.capabilities();
println!("{:?} {:?}, {}", caps.platform, caps.os_version, caps.toolkit);

match caps.support(Capability::Share) {
    Support::Supported => println!("partage disponible"),
    Support::Partial { note } => println!("en partie : {note}"),
    Support::Unsupported { reason } => println!("absent : {reason}"),
    other => println!("{other:?}"),
}

let content = system::ShareContent { text: Some("Bonjour".into()), ..Default::default() };
match system::share(None, &content) {
    Ok(()) => {}
    Err(e) if e.is_unsupported() => println!("le système n'a pas de feuille de partage"),
    Err(e) => eprintln!("échec : {e}"),
}
```

Une propriété sans effet sur un système est signalée une fois sur la sortie d'erreur, et se retrouve dans `unsupported_reports()`. Avec `NATIVEUI_STRICT=1`, elle arrête le programme : à employer dans les tests.

Le tableau de toutes les capacités par système : [Capacités par système](../../architecture/capacites.md).
