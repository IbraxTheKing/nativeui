//! Services du système : imprimer, partager, glisser un fichier vers une autre
//! application, raccourci global, machine. Voir `docs/guides/services.md`.
//!
//! ```sh
//! cargo run -p nativeui --example services
//! ```

use nativeui::prelude::*;
use nativeui::print::{Document, PageSize};
use nativeui::system::{self, GlobalShortcut, ShareContent, TempDir};

fn report() -> Document {
    let mut doc = Document::new("Rapport", PageSize::A4);
    doc.page(|width, height| {
        let mut d = Drawing::new();
        let ink = Color::rgb(30, 30, 30);
        d.text(width / 2.0, 72.0, "Rapport d'activité", 26.0, ink, TextAlign::Center, TextBaseline::Top);
        for (i, share) in [0.35, 0.8, 0.55, 0.95].into_iter().enumerate() {
            let y = 150.0 + i as f64 * 34.0;
            d.text(72.0, y + 10.0, &format!("Trimestre {}", i + 1), 12.0, ink, TextAlign::Start, TextBaseline::Middle);
            d.fill(Path::rounded_rect(Rect::new(160.0, y, (width - 232.0) * share, 20.0), 5.0), Color::hex("#3584e4"));
        }
        d.text(width / 2.0, height - 48.0, "Page 1 — imprimé avec NativeUI", 9.0, ink, TextAlign::Center, TextBaseline::Top);
        d
    });
    doc
}

fn main() {
    let app = Application::new("ax.ibr.nativeui.services");
    // Refaire le PDF de l'exemple sans ouvrir de fenêtre.
    if let Ok(path) = std::env::var("NATIVEUI_PDF") {
        report().save_pdf(path.as_ref()).expect("PDF");
        return;
    }
    let window = MainWindow::new();
    window.set_window_title("Services");
    window.resize(420, 420);
    let page = VBoxLayout::with_spacing(12);
    page.set_padding(24);

    let info = system::info();
    let status = Label::new(&format!("{} · {} cœurs · {} écran(s)", info.os_name, info.cpu_count, info.screens.len()));
    page.add_widget(&status);
    let say = {
        let status = status.clone();
        move |text: String| status.set_text(&text)
    };

    let print = PushButton::new("Imprimer…");
    let (s, w) = (say.clone(), window.clone());
    print.on_click(move || {
        let done = s.clone();
        let r = report().print(Some(&w), move |r| {
            done(match r {
                Ok(true) => "Document envoyé".into(),
                Ok(false) => "Impression annulée".into(),
                Err(e) => e.to_string(),
            })
        });
        if let Err(e) = r {
            s(e.to_string());
        }
    });
    page.add_widget(&print);

    let share = PushButton::new("Partager…");
    let (s, anchor) = (say.clone(), share.clone());
    share.on_click(move || {
        let content = ShareContent { text: Some("NativeUI".into()), url: Some("https://github.com/IbraxTheKing/nativeui".into()), ..Default::default() };
        if let Err(e) = system::share(Some(&anchor), &content) {
            s(e.to_string());
        }
    });
    page.add_widget(&share);

    // Le dossier vit aussi longtemps que l'application.
    let dir = TempDir::new("nativeui-services").expect("dossier temporaire");
    let pdf = dir.path().join("rapport.pdf");
    report().save_pdf(&pdf).expect("PDF");
    let file = Label::new("rapport.pdf : à glisser vers une autre application");
    file.set_drag_files([pdf]);
    page.add_widget(&file);

    let (s, r) = (say.clone(), say.clone());
    let shortcut = GlobalShortcut::register(
        "Primary+Alt+N",
        "Réveiller l'exemple NativeUI",
        move || s("Raccourci global reçu".into()),
        move |answer| {
            if let Err(e) = answer {
                r(e.to_string());
            }
        },
    );
    if let Err(e) = &shortcut {
        eprintln!("{e}");
    }

    window.set_central_widget(&page);
    window.show();
    if let Ok(path) = std::env::var("NATIVEUI_CAPTURE") {
        let (w, a) = (window.clone(), app.clone());
        Timer::single_shot(800, move || {
            w.grab(std::path::Path::new(&path)).expect("capture");
            a.quit();
        });
    }
    app.exec();
    drop((shortcut, dir));
}
