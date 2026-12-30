//! Carnet : un onglet par sujet de la couche mobile. Le même code tourne sur
//! Android, iOS et desktop.
//!
//! ```sh
//! cargo run -p carnet              # desktop
//! ```
//!
//! Android et iOS : `docs/architecture/android.md` et `ios.md`.

mod controles;
mod dessin;
mod notes;
mod reglages;

use nativeui::prelude::*;
use nativeui_mobile::{AdaptiveTabs, SafeArea, ScreenInfo};

pub fn app() {
    let app = Application::new("ax.ibr.nativeui.carnet");
    let window = MainWindow::new();
    window.resize(400, 800);
    let info = ScreenInfo::of(&window);

    let tabs = AdaptiveTabs::new(&info);
    tabs.add_navigator("Notes", StandardIcon::Document, &notes::page());
    tabs.add_tab("Dessin", StandardIcon::Edit, &dessin::page());
    tabs.add_tab("Contrôles", StandardIcon::Layers, &controles::page());
    tabs.add_tab("Réglages", StandardIcon::Settings, &reglages::page(&info));
    tabs.handle_back(&window);

    window.set_central_widget(&SafeArea::new(&info, &tabs));
    window.show();
    app.exec();
}

nativeui_mobile::entry_point!(app);

/// Page défilante avec un grand titre.
fn page(title: &str) -> (ScrollArea, VBoxLayout) {
    let scroll = ScrollArea::new();
    let body = VBoxLayout::with_spacing(16);
    body.set_padding(20);
    body.set_maximum_width(640);
    let heading = Label::new(title);
    heading.set_text_style(TextStyle::LargeTitle);
    body.add_widget(&heading);
    scroll.set_widget(&body);
    (scroll, body)
}

/// Champ avec son étiquette, reliés pour les lecteurs d'écran.
fn labelled(layout: &VBoxLayout, text: &str, field: &impl Widget) {
    let group = VBoxLayout::with_spacing(4);
    let label = Label::new(text);
    label.set_text_style(TextStyle::Caption);
    label.set_tone(Tone::Dim);
    group.add_widget(&label);
    group.add_widget(field);
    field.set_accessible_labelled_by(&label);
    layout.add_widget(&group);
}
