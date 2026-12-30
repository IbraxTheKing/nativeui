# Écrire un backend

Un backend relie NativeUI à un toolkit. Il implémente le trait
`nativeui_platform::Backend` et ne dépend que de `nativeui-platform`.

> Le contrat des backends a sa propre règle de version : il peut gagner des
> variantes dans une version mineure. À partir de la 1.0.0, dépendre de
> `nativeui-platform = "~1.0"`.
> Voir [stabilite-api.md](../architecture/stabilite-api.md#contrat-des-backends).

## Le principe

```
application → nativeui → nativeui-core ── Mutation ─→ backend → widgets natifs
                                       ←─ UiEvent ──
```

Le cœur numérote les widgets (`WidgetId`), envoie des `Mutation` et reçoit des
`UiEvent`. Le backend garde la table « numéro → objet natif ».

## 1. Le squelette

```rust
pub struct MonBackend {
    sink: RefCell<Option<EventSink>>,
    widgets: RefCell<HashMap<WidgetId, MonWidget>>,
}

impl Backend for MonBackend {
    fn capabilities(&self) -> Capabilities { /* ce qui marche vraiment */ }
    fn appearance(&self) -> Appearance { /* thème, accent, animations réduites */ }
    fn set_event_sink(&self, sink: EventSink) { *self.sink.borrow_mut() = Some(sink); }
    fn apply(&self, m: Mutation) { /* voir plus bas */ }
    fn run(&self) { /* boucle d'événements du toolkit */ }
    fn quit(&self) { /* en sortir */ }
    fn start_timer(&self, ms: u64, cb: Box<dyn FnMut() -> bool>) -> TimerToken { /* … */ }
    fn stop_timer(&self, t: TimerToken) { /* … */ }
    fn dispatcher(&self) -> Arc<dyn Dispatcher> { /* poster sur le thread UI */ }
    fn set_color_scheme(&self, s: ColorScheme) { /* … */ }
    fn set_accent_color(&self, c: Option<Color>) { /* … */ }
}
```

Tout le reste (dialogues, presse-papiers, notifications…) a une version par
défaut qui répond `Unsupported`. On les remplace une par une.

## 2. Appliquer les mutations

| Mutation | À faire |
|---|---|
| `Create` | construire l'objet natif, le ranger dans la table |
| `Set` | régler une propriété ; `report_unsupported_prop` si elle n'existe pas ici |
| `Insert`, `Remove` | placer dans le parent, ou l'en retirer sans détruire |
| `Destroy` | libérer l'objet ; ne plus rien émettre pour ce numéro |
| `Present`, `Close` | afficher ou fermer une fenêtre, un dialogue, une bulle |

Trois pièges, tous déjà rencontrés :

- **Pas de ré-entrance.** Régler une valeur peut faire émettre un événement par le
  toolkit. Le différer au tour de boucle suivant, ou le couper le temps du
  réglage.
- **L'ordre n'est pas garanti.** Une propriété peut arriver avant que le widget
  ait un parent ou une taille (`ScrollOffset`) : la retenir.
- **Ne rien garder emprunté** (`RefCell`) pendant un appel au toolkit : il peut
  rappeler votre code tout de suite.

Les énumérations destinées aux applications (`DrawOp`, `StandardIcon`,
`TextStyle`…) sont `#[non_exhaustive]` : la branche `_` signale l'inconnu avec
`report_unhandled`. `Mutation`, `Prop`, `WidgetKind` et `UiEvent` ne le sont
pas : le compilateur vous montre ce qu'il manque après une mise à jour.

## 3. Déclarer honnêtement

`capabilities()` dit ce qui marche. Une capacité `Partial` ou `Unsupported`
donne sa raison, que le développeur lira. Règles complètes :
[capacites.md](../architecture/capacites.md). Threads et cycle de vie :
[cycle-de-vie-et-threads.md](../architecture/cycle-de-vie-et-threads.md).

Si le système tient déjà la boucle d'événements (Android, iOS), rendre
`has_external_loop() = true`.

## 4. Passer la suite de conformité

```rust
// tests/conformite.rs, avec `harness = false` dans Cargo.toml
fn main() {
    let report = nativeui_conformance::run(MonBackend::new());
    println!("{}", report.to_markdown());
    assert!(report.failures().is_empty());
}
```

La suite pilote le vrai backend par le seul contrat. Elle dit ce qui manque, cas
par cas : c'est le meilleur ordre de travail. Voir
[conformite.md](../architecture/conformite.md). `nativeui-conformance` n'est pas
publiée sur crates.io : la prendre depuis le dépôt.

Monter `Validation` au fur et à mesure : `Compiles`, `Starts`, `CoreFeatures`,
`Conformance`, puis `RealHardware`.

## 5. L'utiliser

Le présenter, le faire connaître, ou le proposer comme officiel :
[backends.md](../architecture/backends.md).

```rust
let app = Application::with_backend("org.exemple.app", MonBackend::new());
```

Le backend GTK (`crates/nativeui-backend-gtk`) est le plus court à lire. Pour
tester une application sans écran, `nativeui_core::testing::RecordingBackend`
enregistre les mutations et rejoue des événements.
