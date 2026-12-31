# Mobile

`nativeui-mobile` ajoute ce qui est propre aux téléphones et tablettes : écrans empilés, onglets adaptatifs, gestes, zones sûres, clavier, autorisations. Les widgets sont ceux de `nativeui`. Tout fonctionne aussi sur ordinateur, pour essayer sans appareil.

```rust,no_run
use nativeui::prelude::*;
use nativeui_mobile::{Navigator, SafeArea, Screen, ScreenInfo};

fn app() {
    let app = Application::new("org.exemple.poche");
    let window = MainWindow::new();
    let info = ScreenInfo::of(&window);

    let nav = Navigator::new();
    nav.register("home", {
        let nav = nav.clone();
        move |_| {
            let open = PushButton::new("Ouvrir la note 7");
            let nav = nav.clone();
            open.clicked().connect(move |_| { let _ = nav.push("note/7"); });
            Screen::new("Notes", &open)
        }
    });
    nav.register("note", |id| Screen::new(format!("Note {id}"), &Label::new("Contenu")));
    nav.push("home").expect("route déclarée");
    nav.handle_back(&window);                         // bouton ou geste « retour »

    window.set_central_widget(&SafeArea::new(&info, &nav)); // hors de l'encoche
    window.show();
    app.exec();
}

nativeui_mobile::entry_point!(app);                   // Android

fn main() { nativeui_mobile::launch(app) }            // iOS et ordinateur
```

### Gestes et clavier

```rust,no_run
use nativeui::prelude::*;
use nativeui_mobile::{Gesture, GestureDetector};

let card = Card::new();
let gestures = GestureDetector::attach(&card);
gestures.recognized().connect(|g| match g {
    Gesture::LongPress { .. } => println!("menu"),
    Gesture::Swipe { direction, .. } => println!("balayage {direction:?}"),
    _ => {}
});
```

Créer le projet Android ou iOS autour de la crate : [Android](../../architecture/android.md), [iOS](../../architecture/ios.md).
