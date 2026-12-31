//! Plusieurs fenêtres : une liste de notes, une fenêtre par note ouverte, un
//! état partagé et une question avant de perdre une modification.
//!
//! ```sh
//! cargo run -p nativeui --example fenetres
//! ```
//!
//! L'application s'arrête à la fermeture de la dernière fenêtre, quelle
//! qu'elle soit.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use nativeui::prelude::*;

/// L'état vit hors des fenêtres : chacune ne fait que le montrer.
#[derive(Clone)]
pub struct Note {
    pub id: u32,
    pub title: Property<String>,
    pub text: Property<String>,
}

#[derive(Default)]
pub struct Desk {
    /// Fenêtre de chaque note ouverte.
    pub open: RefCell<HashMap<u32, MainWindow>>,
}

impl Desk {
    /// Montre la note : dans sa fenêtre si elle est déjà ouverte.
    pub fn show(self: &Rc<Self>, note: &Note) {
        if let Some(window) = self.open.borrow().get(&note.id) {
            window.show();
            return;
        }
        let window = self.note_window(note);
        window.show();
        self.open.borrow_mut().insert(note.id, window);
    }

    fn note_window(self: &Rc<Self>, note: &Note) -> MainWindow {
        let window = MainWindow::new();
        window.resize(420, 320);

        // Un brouillon par fenêtre : la note ne change qu'à l'enregistrement.
        let title = LineEdit::new();
        let draft_title = Property::new(note.title.get());
        title.bind_text(&draft_title);
        title.set_accessible_name("Titre");
        let text = TextEdit::new();
        let draft_text = Property::new(note.text.get());
        text.bind_plain_text(&draft_text);
        text.set_accessible_name("Texte");
        text.set_vexpand(true);
        let save = PushButton::new("Enregistrer");
        save.set_style(ButtonStyle::Accent);
        save.set_halign(Align::End);

        // Comparer à la note, et non retenir « modifié » : revenir au texte
        // d'origine remet la fenêtre au propre.
        let draft = draft_title.zip(&draft_text, |a, b| (a.clone(), b.clone()));
        let saved = note.title.zip(&note.text, |a, b| (a.clone(), b.clone()));
        let dirty = draft.zip(&saved, |a, b| a != b);
        save.bind_enabled(&dirty);
        let w = window.clone();
        window.own(dirty.observe(move |on| w.set_confirm_close(*on)));
        let w = window.clone();
        window.own(note.title.observe(move |t| w.set_window_title(t)));

        let (n, d) = (note.clone(), draft.clone());
        save.clicked().connect(move |_| {
            let (title, text) = d.get();
            n.title.set(title);
            n.text.set(text);
        });

        let ask = Dialog::new(&window, "Enregistrer avant de fermer ?");
        ask.add_button("perdre", "Ne pas enregistrer", ButtonRole::Destructive);
        ask.add_button("annuler", "Annuler", ButtonRole::Cancel);
        ask.add_button("garder", "Enregistrer", ButtonRole::Default);
        let a = ask.clone();
        window.close_requested().connect(move |_| a.show());
        let (w, n, a) = (window.clone(), note.clone(), ask.clone());
        ask.response().connect(move |answer| {
            a.close();
            if answer == "garder" {
                let (title, text) = draft.get();
                n.title.set(title);
                n.text.set(text);
            }
            if answer != "annuler" {
                w.close();
            }
        });

        // La fenêtre fermée est détruite, avec ses abonnements ci-dessus.
        let (desk, id) = (Rc::downgrade(self), note.id);
        window.on_destroy(move || {
            if let Some(desk) = desk.upgrade() {
                desk.open.borrow_mut().remove(&id);
            }
        });

        let page = VBoxLayout::with_spacing(12);
        page.set_padding(16);
        page.add_widget(&title);
        page.add_widget(&text);
        page.add_widget(&save);
        window.set_central_widget(&page);
        window
    }
}

fn main() {
    let app = Application::new("ax.ibr.nativeui.fenetres");
    let window = MainWindow::new();
    window.set_window_title("Notes");
    window.resize(360, 420);

    let desk = Rc::new(Desk::default());
    let list = VBoxLayout::with_spacing(8);
    let page = VBoxLayout::with_spacing(16);
    page.set_padding(16);
    page.add_widget(&list);

    let next = Rc::new(std::cell::Cell::new(1));
    let add = {
        let (desk, list) = (desk.clone(), list.clone());
        move |title: &str| {
            let note = Note { id: next.replace(next.get() + 1), title: Property::new(title.into()), text: Property::default() };
            let button = PushButton::new("");
            // Le même titre dans la liste et dans la fenêtre de la note.
            let b = button.clone();
            button.own(note.title.observe(move |t| b.set_text(t)));
            let (desk, n) = (desk.clone(), note.clone());
            button.clicked().connect(move |_| desk.show(&n));
            list.add_widget(&button);
            note
        }
    };
    let first = add("Courses");
    add("Idées");
    let new = PushButton::new("Nouvelle note");
    new.set_style(ButtonStyle::Accent);
    let d = desk.clone();
    new.clicked().connect(move |_| d.show(&add("Sans titre")));
    page.add_widget(&new);

    window.set_central_widget(&page);
    window.show();
    desk.show(&first);
    app.exec();
}
