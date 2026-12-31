# Contrat des backends

`nativeui-platform` est la frontière entre NativeUI et un système. Un backend implémente `Backend` : il reçoit des **mutations** (créer, régler, insérer, retirer, détruire) et renvoie des **événements**.

```rust,no_run
use nativeui_platform::{Mutation, Prop, UiEvent, WidgetKind};

fn describe(m: &Mutation) -> String {
    match m {
        Mutation::Create { id, kind: WidgetKind::Button } => format!("nouveau bouton {id:?}"),
        Mutation::Set { id, prop: Prop::Text(text) } => format!("{id:?} : {text}"),
        other => format!("{other:?}"),
    }
}
fn clicked(e: &UiEvent) -> bool { matches!(e, UiEvent::Clicked(_)) }
```

- Tout se passe sur le thread de l'interface.
- Une propriété que le système n'a pas se signale avec `report_unsupported_prop`, jamais en silence.
- Les types du contrat sont extensibles : prévoir un cas `_`.

Ce contrat peut changer dans une version mineure. Le guide [Écrire un backend](../../guides/ecrire-un-backend.md) prend les étapes dans l'ordre, et les [tests de conformité](../../architecture/conformite.md) disent quand le backend est prêt.
