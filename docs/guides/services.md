# Services du système

Chaque service passe par le système lui-même. Un appel qui ne peut pas aboutir rend
`Err(PlatformError::Unsupported)` ou `Err(PlatformError::Failed)` ; jamais un succès
sans effet. Ce que chaque système sait faire : [capacites.md](../architecture/capacites.md).

```rust
if app.capabilities().supports(Capability::Share) {
    page.add_widget(&share_button);
}
```

Les réponses arrivent par une fonction de rappel, sur le thread de l'interface,
toujours après le retour de l'appel. Elle n'est jamais appelée si l'appel a rendu
`Err`. Aucun moteur asynchrone n'est imposé.

| Besoin | Où |
|---|---|
| Dialogues, choix de fichiers, corbeille, afficher un fichier | `nativeui::system` |
| Presse-papiers, notification, adresse, autorisation | `Application` |
| Imprimer, écrire un PDF | `nativeui::print` |
| Partager | `system::share` |
| Raccourci global | `system::GlobalShortcut` |
| Fichiers temporaires | `system::{TempFile, TempDir}` |
| Machine, mémoire, écrans | `system::info` |
| Fichiers reçus d'une autre application | `on_files_dropped` |
| Fichiers glissés vers une autre application | `set_drag_files` |

Exemple complet : [`services.rs`](../../crates/nativeui/examples/services.rs).

## Imprimer

```rust
let mut doc = Document::new("Facture 12", PageSize::A4);
doc.page(|width, _height| {
    let mut d = Drawing::new();
    d.text(width / 2.0, 60.0, "Facture 12", 24.0, ink, TextAlign::Center, TextBaseline::Top);
    d
});
doc.print(Some(&window), |answer| println!("{answer:?}"))?;
```

Une page se dessine comme un `Canvas`, en points (1/72 de pouce). `save_pdf` écrit le
même document dans un fichier.

Les textes utilisent Helvetica, sans l'embarquer : les langues d'Europe de l'Ouest
seulement. Un caractère absent est une erreur, pas un carré vide. Pour le reste,
produire le PDF avec une bibliothèque dédiée puis `print_file`.

- Windows remet le document à l'application PDF par défaut, qui imprime sans
  dialogue. Sans application capable d'imprimer un PDF, l'appel rend une erreur.
- Android ne dit pas si l'utilisateur a imprimé ou fermé l'aperçu : `Ok(true)`
  signifie que le document a été remis au système.

## Raccourci global

```rust
let shortcut = GlobalShortcut::register("Primary+Alt+N", "Nouvelle note", open_note, |answer| {
    if let Err(e) = answer {
        eprintln!("{e}");
    }
})?;
```

Le raccourci est rendu au système quand `shortcut` est lâché : le garder dans l'état
de l'application. Un raccourci déjà pris donne une erreur.

Sous Linux, le bureau demande l'accord de l'utilisateur, qui peut choisir d'autres
touches. Le bureau reconnaît l'application à son fichier `.desktop`, qui doit porter
l'identifiant donné à `Application::new`.

## Partager

`system::share` ouvre la feuille de partage sur macOS, iOS, Android et Windows. Les
bureaux Linux n'en ont pas, Windows Server non plus : `share` y rend une erreur.

Sur Android, un fichier demande une ligne de plus dans le manifeste :
[android.md](../architecture/android.md#faire-une-application).

## Fichiers temporaires

`TempFile` et `TempDir` créent un emplacement que l'utilisateur seul peut lire, et le
suppriment quand ils sont lâchés. `keep` le garde. Sur Android, ils sont dans le cache
de l'application.
