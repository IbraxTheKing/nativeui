//! Grande liste virtualisée : 1 000 000 de lignes, une poignée de widgets.
//!
//! ```sh
//! cargo run -p nativeui --example grande_liste
//! GRANDE_LISTE_SELECTION=500000 NATIVEUI_AUTO_SCREENSHOT=liste.png cargo run -p nativeui --example grande_liste
//! ```

use nativeui::prelude::*;

fn main() {
    let app = Application::new("org.nativeui.grande-liste");
    let window = MainWindow::new();
    window.set_window_title("Grande liste");
    window.resize(520, 640);

    let model = ListModel::from_vec((0..1_000_000u32).collect());
    let list = VirtualListView::new(
        &model,
        28,
        || Label::new(""),
        |label: &Label, n: &u32, row| {
            let text = format!("Fichier n° {n:>7}  —  {} Ko", (n * 37) % 9000);
            label.set_text(if row.selected {
                format!("▶ {text}")
            } else {
                text
            });
            label.set_tone(if row.selected {
                Tone::Accent
            } else {
                Tone::Neutral
            });
        },
    );
    list.set_vexpand(true);

    let status = Label::new("");
    status.set_tone(Tone::Dim);
    let s = status.clone();
    let l = list.clone();
    let tick = Timer::new();
    tick.set_interval(500);
    tick.timeout().connect(move |_| {
        let r = l.bound_range();
        s.set_text(format!(
            "1 000 000 éléments · {} widgets de ligne · lignes {}–{} liées",
            l.active_rows(),
            r.start,
            r.end
        ));
    });
    tick.start();

    if let Some(i) = std::env::var("GRANDE_LISTE_SELECTION")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        let l = list.clone();
        Timer::single_shot(800, move || l.set_selected(Some(i)));
    }

    let page = VBoxLayout::new();
    page.set_contents_margins(12, 12, 12, 12);
    page.add_widget(&status);
    page.add_widget(&list);
    window.set_central_widget(&page);
    window.show();
    std::mem::forget(tick);
    app.exec();
}
