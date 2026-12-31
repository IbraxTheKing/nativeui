# Dispositions

Une disposition range ses enfants. Elle se place dans une autre comme n'importe quel widget.

| Je veux ranger… | J'utilise |
|---|---|
| de haut en bas | `VBoxLayout` |
| côte à côte | `HBoxLayout` |
| en lignes et colonnes | `GridLayout` |
| en lignes qui se replient selon la largeur | `FlowLayout` |
| les uns sur les autres | `Overlay` |

### Un formulaire

```rust,no_run
use nativeui::prelude::*;

let form = GridLayout::new();
form.set_horizontal_spacing(12);
form.set_vertical_spacing(8);
for (row, title) in ["Nom", "Adresse", "Ville"].into_iter().enumerate() {
    let label = Label::new(title);
    let field = LineEdit::new();
    field.set_hexpand(true);
    field.set_accessible_labelled_by(&label);
    form.add_widget(&label, row as i32, 0);
    form.add_widget(&field, row as i32, 1);
}
```

### Des boutons à droite

```rust,no_run
use nativeui::prelude::*;

let buttons = HBoxLayout::with_spacing(8);
buttons.add_stretch();                  // pousse la suite à droite
buttons.add_widget(&PushButton::new("Annuler"));
let ok = PushButton::new("Enregistrer");
ok.set_style(ButtonStyle::Accent);
buttons.add_widget(&ok);
```

### Écrire l'arbre comme il se lit

```rust,no_run
use nativeui::prelude::*;

let name = LineEdit::new();
let form = nativeui::view!(VBoxLayout::with_spacing(8) => {
    Label::styled("Profil", TextStyle::Title);
    HBoxLayout::with_spacing(6) => {
        Label::new("Nom");
        &name;
    }
});
```

`view!` écrit les mêmes appels à `add_widget` que vous : rien ne s'ajoute à l'exécution.
