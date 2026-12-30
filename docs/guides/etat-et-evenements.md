# État et événements

L'état d'une application vit dans ses propres types. Les widgets le montrent, et disent
ce que l'utilisateur fait. Trois outils relient les deux.

| J'ai… | J'utilise |
|---|---|
| une valeur qui change | `Property<T>` |
| une liste qui change | `ListModel<T>` |
| quelque chose qui se produit | `Signal<T>` |

## Une valeur : `Property`

```rust
let count = Property::new(0);
let label = Label::new("");
label.bind(&count, |n| format!("{n} élément(s)"));   // maintenant, puis à chaque changement
count.set(3);
count.update(|n| *n += 1);
```

- `set` avec la même valeur ne prévient personne.
- Cloner une `Property` donne une autre poignée sur la **même** valeur : c'est ainsi
  qu'on la partage entre deux composants ou deux fenêtres.
- `observe(f)` appelle `f` tout de suite puis à chaque changement ; `changed().connect(f)`
  seulement aux changements.

### Calculer une valeur à partir d'autres

```rust
let problem = name.text_property().zip(&email.text_property(), |name, email| {
    if name.is_empty() { "Indiquez votre nom." } else if !email.contains('@') { "Adresse ?" } else { "" }.to_string()
});
hint.bind_text(&problem);
send.bind_enabled(&problem.map(|p| p.is_empty()));
```

Le bouton et le message suivent la frappe : aucun gestionnaire à écrire, donc aucun à
oublier.

### Dans les deux sens

Les widgets de saisie ont une liaison qui règle aussi la propriété quand l'utilisateur
change la valeur : `bind_text`, `bind_plain_text`, `bind_checked`, `bind_value`,
`bind_current_index`, `bind_date`, `bind_expanded`.

## Une liste : `ListModel`

```rust
let notes = ListModel::from_vec(vec!["Courses".to_string()]);
let view = VirtualListView::new(&notes, 32, || Label::new(""), |label, text: &String, _| label.set_text(text));
notes.push("Idées".into());     // la vue ajoute une ligne, sans relire les autres
```

Quelques dizaines de lignes : `ListView`. Au-delà : `VirtualListView`, qui n'a de widgets
que pour ce qui se voit. Trier et filtrer : module
[`nativeui-data`](modules.md). Détails : [canaux et listes](../architecture/canaux-et-listes.md).

## Un événement : `Signal`

```rust
button.clicked().connect(move |_| save());
```

Un composant à vous expose les siens de la même façon : un champ `Signal<T>`, une
méthode qui le rend, et `signal.emit(&valeur)`.

Un abonné n'est jamais rappelé par sa propre émission, et peut en ajouter ou en retirer
d'autres pendant l'appel. Les règles exactes sont dans
[cycle de vie et threads](../architecture/cycle-de-vie-et-threads.md).

## Combien de temps dure un abonnement

| Il doit durer… | J'écris |
|---|---|
| autant que le widget qui émet | `button.clicked().connect(…);` |
| autant qu'un autre widget | `label.own(modele.changed().connect(…))` |
| autant qu'une variable | `let garde = signal.connect(…).scoped();` |

La question se pose quand l'état vit plus longtemps que la vue. Une fenêtre fermée ou une
page retirée doit cesser d'écouter : `own`, ou une méthode `bind…`, qui le fait déjà.

Le piège à connaître : une fonction qui garde un clone de ce qui la possède ne sera jamais
libérée. `Component` l'évite en donnant le composant à la fonction
([écrire un composant](composants.md)).

## Depuis un autre thread

Les widgets, `Property` et `Signal` restent sur le thread de l'interface : le compilateur
refuse le contraire. Un travail long répond par un canal.

```rust
let (tx, rx) = channel();
std::thread::spawn(move || {
    for step in 0..=100 {
        if tx.send(step).is_err() { return }   // la fenêtre est fermée : inutile de continuer
        work();
    }
});
bar.own(rx.attach({
    let bar = bar.clone();
    move |step| bar.set_value(f64::from(step) / 100.0)
}));
```

`latest_channel` ne garde que la dernière valeur (une progression), `bounded_channel` fait
attendre un producteur trop rapide, `batch_channel` livre par paquets. Aucun de ces
canaux n'impose de moteur asynchrone : un futur de Tokio ou d'un autre peut appeler
`send`. Exemple : `arriere_plan`.

## Plusieurs fenêtres

Chaque `MainWindow` est indépendante. Elles partagent l'état par des clones, jamais en se
parlant entre elles.

- L'application s'arrête à la fermeture de la dernière ; `set_quit_on_last_window_closed(false)`
  sinon.
- Une fenêtre fermée est détruite, avec ses widgets et leurs abonnements. Pour la revoir,
  en créer une autre à partir de l'état.
- `set_confirm_close(true)` et `close_requested()` laissent demander « Enregistrer ? ».
- `on_destroy` prévient de sa fin, par exemple pour la retirer d'une table.

L'exemple `fenetres` fait tout cela : `cargo run -p nativeui --example fenetres`.
