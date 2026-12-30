//! Changer de thème pendant que l'application tourne.
//!
//! ```sh
//! cargo run -p nativeui-charts --example themes
//! ```

use nativeui::prelude::*;
use nativeui::theme;
use nativeui_charts::{Chart, ChartKind, Series};

fn main() {
    let app = Application::new("ax.ibr.nativeui.themes");
    let window = MainWindow::new();
    window.set_window_title("Thèmes");
    window.resize(640, 460);

    let themes = [include_str!("themes/nuit-bleue.nuis"), include_str!("themes/papier.nuis")].map(|t| Theme::parse(t).expect("thème"));
    let mut names = vec!["Système"];
    names.extend(themes.iter().map(|t| t.info().name.as_str()));

    let choice = SegmentedControl::new(&names);
    let index = Property::new(std::env::var("THEME").ok().and_then(|v| v.parse().ok()).or(Some(0)));
    choice.bind_current_index(&index);

    let chart = Chart::new(ChartKind::Bars, "Ventes");
    chart.set_labels(["T1", "T2", "T3", "T4"]);
    chart.set_series([Series::new("2025", [12.0, 15.0, 9.0, 18.0]), Series::new("2026", [14.0, 13.0, 16.0, 21.0])]);

    window.set_central_widget(&nativeui::view!(VBoxLayout::with_spacing(12) => {
        &choice;
        Card::new() => {
            VBoxLayout::with_spacing(8) => {
                Label::styled("Ventes", TextStyle::Heading);
                &chart.clone().configure(|c| c.set_vexpand(true));
                PushButton::new("Exporter").configure(|b| b.set_style(ButtonStyle::Accent));
            }
        }
    })
    .configure(|root| root.set_contents_margins(16, 16, 16, 16)));
    window.show();

    let conn = index.observe(move |i| match i.and_then(|i| i.checked_sub(1)) {
        Some(i) => themes[i].apply(),
        None => theme::reset(),
    });
    window.own(conn);

    if let Ok(path) = std::env::var("NATIVEUI_CAPTURE") {
        let (w, a) = (window.clone(), app.clone());
        Timer::single_shot(1500, move || {
            w.grab(std::path::Path::new(&path)).expect("capture");
            a.quit();
        });
    }
    app.exec();
}
