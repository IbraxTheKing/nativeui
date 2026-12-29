//! La plus petite application utile : une fenêtre, un bouton, un compteur.
//!
//! ```sh
//! cargo run -p nativeui --example bonjour
//! ```

use nativeui::prelude::*;

fn main() {
    let app = Application::new("org.nativeui.bonjour");
    let window = MainWindow::new();
    window.set_window_title("Bonjour");
    window.resize(360, 200);

    let clicks = Property::new(0);

    let label = Label::styled("", TextStyle::Title);
    label.set_alignment(Align::Center, Align::Center);
    label.bind(&clicks, |n| match n {
        0 => "Bonjour !".to_string(),
        1 => "1 clic".to_string(),
        n => format!("{n} clics"),
    });

    let button = PushButton::new("Cliquer");
    button.set_style(ButtonStyle::Accent);
    button.set_halign(Align::Center);
    button
        .clicked()
        .connect(move |_| clicks.update(|n| *n += 1));

    let page = VBoxLayout::with_spacing(16);
    page.set_padding(24);
    page.set_valign(Align::Center);
    page.add_widget(&label);
    page.add_widget(&button);
    window.set_central_widget(&page);

    window.show();
    app.exec();
}
