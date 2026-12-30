//! Les quatre formes de graphiques.
//!
//! ```sh
//! cargo run -p nativeui-charts --example graphiques
//! ```

use nativeui::prelude::*;
use nativeui_charts::{Chart, ChartKind, Series};

fn main() {
    let app = Application::new("ax.ibr.nativeui.graphiques");
    let window = MainWindow::new();
    window.set_window_title("Graphiques");
    window.resize(980, 680);
    if std::env::var_os("SOMBRE").is_some() {
        set_color_scheme(ColorScheme::Dark);
    }

    let months = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août"];
    let grid = GridLayout::new();
    let shapes = [("Températures", ChartKind::Line), ("Visites", ChartKind::Area), ("Ventes", ChartKind::Bars), ("Énergie", ChartKind::StackedBars)];
    for (i, (title, kind)) in shapes.into_iter().enumerate() {
        let chart = Chart::new(kind, title);
        chart.set_labels(months);
        match kind {
            ChartKind::Line => {
                chart.set_series([
                    Series::new("Paris", [4.0, 5.5, 9.0, 12.0, 16.0, 19.5, 21.0, 20.5]),
                    Series::with_gaps("Nice", [Some(9.0), Some(9.5), Some(11.5), None, Some(18.0), Some(22.0), Some(24.5), Some(25.0)]),
                ]);
                chart.set_format(|v| format!("{v} °C"));
            }
            ChartKind::Area => chart.set_series([Series::new("Visites", [1200.0, 1850.0, 1700.0, 2400.0, 3100.0, 2900.0, 3800.0, 4600.0])]),
            ChartKind::Bars => chart.set_series([
                Series::new("2024", [12.0, 14.0, 11.0, 18.0, 16.0, 21.0, 19.0, 15.0]),
                Series::new("2025", [15.0, 13.0, 17.0, 20.0, 22.0, 24.0, 18.0, 19.0]),
            ]),
            _ => chart.set_series([
                Series::new("Solaire", [2.0, 3.0, 5.0, 7.0, 9.0, 10.0, 11.0, 9.5]),
                Series::new("Éolien", [8.0, 7.5, 7.0, 5.0, 4.0, 3.5, 3.0, 3.5]),
                Series::new("Stockage", [-1.0, -1.5, -2.0, -2.5, -3.0, -3.0, -3.5, -3.0]),
            ]),
        }
        if i == 2 {
            chart.current().set(Some(4));
        }
        chart.set_hexpand(true);
        chart.set_vexpand(true);
        let cell = VBoxLayout::with_spacing(4);
        cell.add_widget(&Label::styled(title, TextStyle::Heading));
        cell.add_widget(&chart);
        cell.set_hexpand(true);
        cell.set_vexpand(true);
        grid.add_widget(&cell, i as i32 / 2, i as i32 % 2);
    }
    grid.set_contents_margins(16, 16, 16, 16);
    window.set_central_widget(&grid);
    window.show();
    if let Ok(path) = std::env::var("NATIVEUI_CAPTURE") {
        let (w, a) = (window.clone(), app.clone());
        Timer::single_shot(1200, move || {
            w.grab(std::path::Path::new(&path)).expect("capture");
            a.quit();
        });
    }
    app.exec();
}
