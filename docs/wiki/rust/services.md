# Services

Ce que le système sait faire en dehors des fenêtres. Un appel qui ne peut pas aboutir rend une erreur ; jamais un succès sans effet.

| Besoin | Où |
|---|---|
| copier, coller | `clipboard`, `Application::set_clipboard_text` |
| notification, adresse web | `Application::notify`, `Application::open_url` |
| imprimer, écrire un PDF | `print::Document` |
| partager | `system::share` |
| raccourci actif même en arrière-plan | `system::GlobalShortcut` |
| corbeille, montrer un fichier | `system::move_to_trash`, `system::reveal_in_file_manager` |
| fichier ou dossier temporaire | `system::TempFile`, `system::TempDir` |
| machine, mémoire, écrans | `system::info` |

```rust,no_run
use nativeui::prelude::*;
use nativeui::print::{Document, PageSize};
use nativeui::{clipboard, system};

# fn main() -> PlatformResult<()> {
clipboard::set_text("Bonjour")?;
clipboard::request_text(|text| println!("collé : {text:?}"))?;

let mut doc = Document::new("Facture 12", PageSize::A4);
doc.page(|width, _height| {
    let mut d = Drawing::new();
    d.text(width / 2.0, 60.0, "Facture 12", 24.0, Color::rgb(0, 0, 0), TextAlign::Center, TextBaseline::Top);
    d
});
doc.save_pdf(std::path::Path::new("facture.pdf"))?;

let pc = system::info();
println!("{} · {} cœurs", pc.os_name, pc.cpu_count);
# Ok(()) }
```

Le guide [Services du système](../../guides/services.md) donne les limites de chaque système ; le tableau complet est dans [Capacités par système](../../architecture/capacites.md).
