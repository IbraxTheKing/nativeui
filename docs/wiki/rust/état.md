# État

Trois briques relient les données et l'interface.

| Brique | Répond à |
|---|---|
| `Signal<T>` | « Il s'est passé quelque chose. » |
| `Property<T>` | « Quelle est la valeur, et préviens-moi quand elle change. » |
| `Component<S>` | « Cet état et ces abonnements vivent autant que ce widget. » |

```rust,no_run
use nativeui::prelude::*;

let count = Property::new(0);
let label = Label::new("");
label.bind(&count, |n| format!("{n} clic(s)"));

let button = PushButton::new("Cliquer");
button.clicked().connect(move |_| count.update(|n| *n += 1));
```

Une propriété ne prévient que si la valeur est **différente**.

### Se désabonner

Oublier la valeur rendue par `connect` ne coupe pas l'abonnement : il dure autant que le signal.

```rust,no_run
use nativeui::prelude::*;

let saved = Signal::<String>::new();
let window = MainWindow::new();
window.own(saved.connect(|path| println!("enregistré : {path}")));  // s'arrête avec la fenêtre

let once = saved.connect(|_| {});
once.disconnect();                                                  // s'arrête tout de suite
saved.emit(&"notes.txt".to_string());
```

### Un composant

```rust,no_run
use nativeui::prelude::*;

struct CounterState { label: Label, value: Property<i32> }

#[derive(Clone)]
struct Counter(Component<CounterState>);

impl Counter {
    fn new() -> Self {
        let root = HBoxLayout::with_spacing(8);
        let (label, more) = (Label::new("0"), PushButton::new("+"));
        root.add_widget(&label);
        root.add_widget(&more);
        let me = Component::new(&root, CounterState { label, value: Property::new(0) });
        me.on(more.clicked(), |me, _| me.value.update(|v| *v += 1));
        me.observe(&me.value, |me, v| me.label.set_text(v.to_string()));
        Self(me)
    }
}

impl Widget for Counter {
    fn widget_id(&self) -> WidgetId { self.0.widget_id() }
}
```

### Plus tard, ou régulièrement

```rust,no_run
use nativeui::prelude::*;

Timer::single_shot(2_000, || println!("deux secondes plus tard"));

let clock = Timer::with_interval(1_000);
clock.timeout().connect(|_| println!("tic"));
clock.start();
```

Le guide [État et événements](../../guides/etat-et-evenements.md) explique les boucles de références et le partage entre fenêtres.
