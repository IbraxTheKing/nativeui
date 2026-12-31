# Saisie

Chaque champ a la même forme : une valeur à lire, une méthode pour la régler, un signal quand **l'utilisateur** la change, une liaison dans les deux sens. Régler la valeur par le code n'émet pas le signal.

| Valeur | Widget | Signal | Liaison |
|---|---|---|---|
| texte d'une ligne, mot de passe, recherche | `LineEdit` | `text_changed` | `bind_text` |
| texte long, code | `TextEdit` | `text_changed` | `bind_plain_text` |
| oui ou non | `CheckBox`, `Switch` | `toggled` | `bind_checked` |
| nombre à peu près | `Slider` | `value_changed` | `bind_value` |
| nombre exact | `NumberField` | `value_changed` | `bind_value` |
| un choix parmi quelques-uns | `SegmentedControl` | `current_index_changed` | `bind_current_index` |
| un choix parmi beaucoup | `ComboBox` | `current_index_changed` | `bind_current_index` |
| date | `DatePicker` | `date_changed` | `bind_date` |

### Un formulaire qui se vérifie seul

```rust,no_run
use nativeui::prelude::*;

let name = LineEdit::new();
name.set_placeholder_text("Prénom");
let email = LineEdit::new();

let problem = name.text_property().zip(&email.text_property(), |name, email| {
    if name.is_empty() { "Indiquez votre prénom." }
    else if !email.contains('@') { "Cette adresse n'est pas complète." }
    else { "" }.to_string()
});

let hint = Label::new("");
hint.set_tone(Tone::Error);
hint.bind_text(&problem);

let send = PushButton::new("Envoyer");
send.bind_enabled(&problem.map(|p| p.is_empty()));
name.return_pressed().connect(move |_| email.set_focus());
```

### Une valeur montrée deux fois

```rust,no_run
use nativeui::prelude::*;

let volume = Property::new(40.0);
let slider = Slider::new(0.0, 100.0, 1.0);
let exact = NumberField::new(0.0, 100.0, 1.0);
slider.bind_value(&volume);
exact.bind_value(&volume);          // l'un suit l'autre
```
