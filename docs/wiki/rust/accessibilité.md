# Accessibilité

Les contrôles natifs parlent déjà aux lecteurs d'écran. Il reste trois choses à dire : le nom de ce qui n'a pas de texte, le rôle de ce qui est dessiné, et ce qui change sans que le focus y soit.

```rust,no_run
use nativeui::prelude::*;

let delete = PushButton::with_icon(StandardIcon::Delete, "");
delete.set_accessible_name("Supprimer la facture");

let email = LineEdit::new();
email.set_accessible_description("Sert uniquement à vous répondre.");
email.set_accessible_state(AccessibleState { invalid: true, required: true, ..Default::default() });

let status = Label::new("");
status.set_accessible_live(Some(Politeness::Polite));   // annoncé à chaque changement
status.set_text("3 résultats");
```

`Politeness::Assertive` coupe la parole : à garder pour une erreur qui empêche de continuer.

Vérifier avant de livrer : tout s'atteint et s'actionne au clavier, chaque champ a un nom, et une information n'est jamais donnée par la seule couleur. Ce qui est exposé sur chaque système : [Accessibilité](../../architecture/accessibilite.md).
