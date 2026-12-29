//! Formulaire : champs, validation au fil de la frappe, dialogue de
//! confirmation, message éphémère.
//!
//! ```sh
//! cargo run -p nativeui --example formulaire
//! ```

use nativeui::prelude::*;

/// Étiquette à gauche, champ à droite. L'étiquette donne aussi son nom au
/// champ pour les lecteurs d'écran.
fn row(grid: &GridLayout, line: i32, title: &str, field: &impl Widget) {
    let label = Label::new(title);
    label.set_alignment(Align::Start, Align::Center);
    field.set_accessible_name(title);
    field.set_hexpand(true);
    grid.add_widget(&label, line, 0);
    grid.add_widget(field, line, 1);
}

fn main() {
    let app = Application::new("org.nativeui.formulaire");
    let window = MainWindow::new();
    window.set_window_title("Inscription");
    window.resize(460, 380);

    let name = LineEdit::new();
    name.set_placeholder_text("Obligatoire");
    let email = LineEdit::new();
    email.set_placeholder_text("nom@exemple.org");
    let seats = NumberField::new(1.0, 8.0, 1.0);
    let ticket = ComboBox::new(&["Une journée", "Deux journées", "Semaine"]);
    ticket.set_current_index(Some(0));
    let news = CheckBox::new("Recevoir les nouvelles", false);

    let grid = GridLayout::new();
    grid.set_spacing(12);
    row(&grid, 0, "Nom", &name);
    row(&grid, 1, "Adresse", &email);
    row(&grid, 2, "Places", &seats);
    row(&grid, 3, "Billet", &ticket);
    grid.add_widget(&news, 4, 1);

    let hint = Label::new("");
    hint.set_tone(Tone::Dim);
    let send = PushButton::new("S'inscrire");
    send.set_style(ButtonStyle::Accent);
    send.set_halign(Align::End);

    // Le bouton et l'indication suivent deux propriétés, sans code à appeler.
    let problem = name
        .text_property()
        .zip(&email.text_property(), |name, email| {
            if name.trim().is_empty() {
                "Indiquez votre nom.".to_string()
            } else if !email.contains('@') {
                "Indiquez une adresse valide.".to_string()
            } else {
                String::new()
            }
        });
    hint.bind_text(&problem);
    send.bind_enabled(&problem.map(|p| p.is_empty()));

    let confirm = Dialog::new(&window, "Confirmer l'inscription");
    let summary = Label::new("");
    summary.set_word_wrap(true);
    confirm.set_content(&summary);
    confirm.add_button("annuler", "Annuler", ButtonRole::Cancel);
    confirm.add_button("ok", "Confirmer", ButtonRole::Default);

    let (n, s, t, c) = (name.clone(), seats.clone(), ticket.clone(), confirm.clone());
    send.clicked().connect(move |_| {
        let kind = t.current_text().unwrap_or_default().to_lowercase();
        summary.set_text(format!(
            "{} · {} place(s) · {kind}",
            n.text().trim(),
            s.value()
        ));
        c.show();
    });
    let w = window.clone();
    confirm.response().connect(move |button| {
        if button == "ok" {
            w.toast("Inscription enregistrée", Tone::Success);
        }
    });

    let page = VBoxLayout::with_spacing(16);
    page.set_padding(24);
    page.add_widget(&grid);
    page.add_widget(&hint);
    page.add_widget(&send);
    window.set_central_widget(&page);
    window.show();
    app.exec();
}
