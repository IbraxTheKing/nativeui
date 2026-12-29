//! Liste et détail : pile d'écrans, retour, formulaire et clavier.

use std::cell::RefCell;
use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_mobile::{KeyboardInput, Navigator, ReturnKey, Screen};

#[derive(Clone)]
struct Note {
    title: String,
    contact: String,
    text: String,
}

type Notes = Rc<RefCell<Vec<Note>>>;

fn samples() -> Vec<Note> {
    [
        ("Courses", "", "Pain, tomates, fromage de chèvre"),
        (
            "Voyage à Lisbonne",
            "hotel@exemple.org",
            "Train de nuit, tram 28, pastéis de nata",
        ),
        (
            "Réunion de lundi",
            "equipe@exemple.org",
            "Budget, calendrier, points ouverts",
        ),
        ("Idées", "", "Un carnet qui marche partout"),
    ]
    .map(|(title, contact, text)| Note {
        title: title.into(),
        contact: contact.into(),
        text: text.into(),
    })
    .into()
}

pub fn page() -> Navigator {
    let notes: Notes = Rc::new(RefCell::new(samples()));
    let nav = Navigator::new();
    let changed = Signal::new();

    let (n, c, weak) = (notes.clone(), changed.clone(), nav.clone());
    nav.register("liste", move |_| list(&weak, &n, &c));
    let weak = nav.clone();
    nav.register("note", move |id| {
        detail(&weak, &notes, &changed, id.parse().unwrap_or(0))
    });
    nav.push("liste").expect("route enregistrée");
    nav
}

fn list(nav: &Navigator, notes: &Notes, changed: &Signal<()>) -> Screen {
    let body = VBoxLayout::with_spacing(8);
    body.set_padding(20);
    let title = Label::new("Notes");
    title.set_text_style(TextStyle::LargeTitle);
    body.add_widget(&title);

    let rows = ListWidget::new();
    rows.set_vexpand(true);
    rows.set_accessible_name("Notes");
    let fill = {
        let (rows, notes) = (rows.clone(), notes.clone());
        move || {
            let notes = notes.borrow();
            let items = notes.iter().map(|n| ListItem {
                title: n.title.clone(),
                subtitle: Some(n.text.clone()),
                icon: Some(StandardIcon::Document),
                ..Default::default()
            });
            rows.set_items(items.collect());
        }
    };
    fill();
    changed.connect(move |_| fill());
    let n = nav.clone();
    rows.current_row_changed().connect(move |row| {
        if let Some(i) = row {
            let _ = n.push(&format!("note/{i}"));
        }
    });
    body.add_widget(&rows);
    Screen::new("Notes", &body)
}

fn detail(nav: &Navigator, notes: &Notes, changed: &Signal<()>, index: usize) -> Screen {
    let note = notes.borrow()[index].clone();
    let (page, body) = crate::page(&note.title);

    let title = LineEdit::new();
    title.set_text(&note.title);
    title.set_keyboard(KeyboardInput::Text, ReturnKey::Next);
    crate::labelled(&body, "Titre", &title);
    let contact = LineEdit::new();
    contact.set_text(&note.contact);
    contact.set_placeholder_text("adresse@exemple.org");
    contact.set_keyboard(KeyboardInput::Email, ReturnKey::Next);
    crate::labelled(&body, "Contact", &contact);
    let text = TextEdit::new();
    text.set_plain_text(&note.text);
    text.set_minimum_size(0, 160);
    crate::labelled(&body, "Texte", &text);
    let c = contact.clone();
    title.return_pressed().connect(move |_| c.set_focus());
    let t = text.clone();
    contact.return_pressed().connect(move |_| t.set_focus());

    let buttons = HBoxLayout::with_spacing(12);
    let cancel = PushButton::new("Annuler");
    let save = PushButton::new("Enregistrer");
    save.set_style(ButtonStyle::Accent);
    save.set_hexpand(true);
    buttons.add_widget(&cancel);
    buttons.add_widget(&save);
    body.add_widget(&buttons);

    let n = nav.clone();
    cancel.clicked().connect(move |_| {
        n.back();
    });
    let (n, notes, changed) = (nav.clone(), notes.clone(), changed.clone());
    save.clicked().connect(move |_| {
        notes.borrow_mut()[index] = Note {
            title: title.text(),
            contact: contact.text(),
            text: text.to_plain_text(),
        };
        changed.emit(&());
        n.back();
    });
    Screen::new(note.title, &page)
}
