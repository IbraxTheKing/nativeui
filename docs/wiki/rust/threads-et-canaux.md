# Threads et canaux

Les widgets n'existent que sur le thread de l'interface ; le compilateur refuse de les envoyer ailleurs. Un travail long se fait sur un autre thread, et ses résultats reviennent par un **canal**.

```rust,no_run
use nativeui::prelude::*;

let status = Label::new("Lecture…");
let (tx, rx) = channel::<String>();
rx.attach(move |text| status.set_text(text));   // sur le thread de l'interface

std::thread::spawn(move || {
    let size = std::fs::metadata("grand-fichier.bin").map(|m| m.len());
    let _ = tx.send(match size {
        Ok(n) => format!("{n} octets"),
        Err(e) => e.to_string(),
    });
});
```

| Canal | Quand l'employer |
|---|---|
| `channel` | chaque valeur compte |
| `bounded_channel` | le producteur doit ralentir quand l'interface ne suit pas |
| `latest_channel` | seule la dernière valeur compte : une progression, une mesure |
| `batch_channel` | beaucoup de petites valeurs, à traiter par paquets : un journal |

Aucun moteur asynchrone n'est imposé : `Sender` s'envoie dans un thread, une tâche Tokio ou un autre moteur. `send` rend une erreur quand plus personne n'écoute, ce qui permet d'arrêter le travail.

### Une progression

`latest_channel` ne garde que la dernière valeur : un thread rapide n'inonde pas l'interface.

```rust,no_run
use nativeui::prelude::*;

let bar = ProgressBar::new();
let (tx, rx) = latest_channel::<f64>();
bar.own(rx.attach({
    let bar = bar.clone();
    move |v| bar.set_value(v)
}));                                             // la barre détruite, la réception s'arrête

std::thread::spawn(move || {
    for i in 0..=1_000_000 {
        if tx.send(f64::from(i) / 1_000_000.0).is_err() {
            return;                              // plus personne ne regarde
        }
    }
});
```

Garanties d'ordre et de fermeture : [Canaux et grandes listes](../../architecture/canaux-et-listes.md).
