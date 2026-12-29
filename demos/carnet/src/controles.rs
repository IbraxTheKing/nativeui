//! Les contrôles natifs courants.

use nativeui::prelude::*;

pub fn page() -> ScrollArea {
    let (scroll, body) = crate::page("Contrôles");

    let buttons = FlowLayout::new();
    buttons.set_spacing(8);
    for (text, style) in [
        ("Principal", ButtonStyle::Accent),
        ("Standard", ButtonStyle::Standard),
        ("Tonal", ButtonStyle::Tonal),
        ("Supprimer", ButtonStyle::Destructive),
    ] {
        let b = PushButton::new(text);
        b.set_style(style);
        buttons.add_widget(&b);
    }
    body.add_widget(&buttons);

    let choice = SegmentedControl::new(&["Jour", "Semaine", "Mois"]);
    choice.set_current_index(Some(1));
    body.add_widget(&choice);

    let progress = ProgressBar::new();
    progress.set_range(0.0, 1.0);
    progress.set_value(0.4);
    let slider = Slider::new(0.0, 1.0, 0.01);
    slider.set_value(0.4);
    let p = progress.clone();
    slider.value_changed().connect(move |v| p.set_value(*v));
    crate::labelled(&body, "Avancement", &slider);
    body.add_widget(&progress);

    let row = HBoxLayout::with_spacing(12);
    let label = Label::new("Synchroniser");
    label.set_hexpand(true);
    let switch = Switch::new(true);
    switch.set_accessible_labelled_by(&label);
    row.add_widget(&label);
    row.add_widget(&switch);
    body.add_widget(&row);
    body.add_widget(&CheckBox::new("Rappel la veille", true));

    let number = NumberField::new(1.0, 12.0, 1.0);
    number.set_value(4.0);
    crate::labelled(&body, "Nombre de personnes", &number);
    let color = ComboBox::new(&["Bleu", "Vert", "Orange"]);
    crate::labelled(&body, "Couleur", &color);
    crate::labelled(&body, "Date", &DatePicker::new());

    let info = InfoBar::new("Enregistré", "La note est à jour.", Tone::Success);
    body.add_widget(&info);

    let card = Card::new();
    let inside = VBoxLayout::with_spacing(4);
    let strong = Label::new("Une carte");
    strong.set_text_style(TextStyle::Strong);
    let text = Label::new(
        "Un texte assez long pour passer à la ligne sur un téléphone, mais pas sur une tablette.",
    );
    text.set_word_wrap(true);
    inside.add_widget(&strong);
    inside.add_widget(&text);
    card.set_layout(&inside);
    body.add_widget(&card);
    scroll
}
