# Animations

`Animation` fait bouger un widget ou une valeur avec le moteur du système. Quand l'utilisateur a demandé moins d'animations, le résultat est atteint tout de suite et `on_finished` est appelé quand même.

```rust,no_run
use nativeui::prelude::*;

let card = Card::new();
let handle = Animation::new(&card)
    .opacity(0.0, 1.0)
    .duration(durations::NORMAL)
    .easing(Easing::Decelerate)
    .on_finished(|| println!("arrivée"))
    .start();
handle.cancel();   // facultatif : arrête où elle en est
```

### Animer une valeur

```rust,no_run
use nativeui::prelude::*;

let bar = ProgressBar::new();
Animation::value(0.0, 1.0, {
    let bar = bar.clone();
    move |v| bar.set_value(v)
}).duration(durations::SLOW).start();
```

Pour les changements de page, `StackedWidget::set_transition` suffit le plus souvent.
