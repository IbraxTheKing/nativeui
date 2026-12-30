//! Espace de travail : documents, panneaux, disposition retrouvée.
//!
//! ```sh
//! cargo run -p nativeui-workspace --example espace
//! ```

use nativeui::prelude::*;
use nativeui::system;
use nativeui_workspace::{Side, Workspace};

fn editor(workspace: &Workspace, id: &str, text: &str) -> TextEdit {
    let edit = TextEdit::new();
    edit.set_framed(false);
    edit.set_plain_text(text);
    // La page ne retient pas l'espace de travail, seulement de quoi le prévenir.
    let (w, id) = (workspace.clone(), id.to_string());
    let connection = edit.text_changed().connect(move |_| w.set_modified(&id, true));
    edit.own(connection);
    edit
}

fn main() {
    let app = Application::new("ax.ibr.nativeui.espace");
    let window = MainWindow::new();
    window.set_window_title("Espace de travail");
    window.resize(900, 560);

    let workspace = Workspace::new();
    let files = ListWidget::new();
    let names = ["notes.md", "budget.csv", "idées.txt"];
    files.set_items(names.iter().map(|n| ListItem { title: n.to_string(), ..Default::default() }).collect());
    let w = workspace.clone();
    files.current_row_changed().connect(move |row| {
        if let Some(name) = row.and_then(|r| names.get(r)) {
            w.open(name, name, || editor(&w, name, &format!("Contenu de {name}")));
        }
    });
    workspace.add_panel(Side::Left, "files", "Fichiers", &files);
    workspace.add_panel(Side::Left, "search", "Recherche", &LineEdit::search());
    workspace.add_panel(Side::Right, "outline", "Plan", &Label::new("Aucun titre"));
    let output = TextEdit::code();
    output.set_plain_text("$ construire\nTerminé.");
    workspace.add_panel(Side::Bottom, "output", "Sortie", &output);

    let (w, parent) = (workspace.clone(), window.clone());
    workspace.close_requested().connect(move |id| {
        let (w, id) = (w.clone(), id.clone());
        let title = format!("Fermer {id} sans enregistrer ?");
        let done = move |yes| {
            if yes {
                w.close(&id)
            }
        };
        if let Err(e) = system::confirm(Some(&parent), &title, "Les changements seront perdus.", "Fermer", done) {
            eprintln!("{e}");
        }
    });

    // Une application la rangerait avec ses réglages.
    let saved = "nativeui-workspace 1\nleft 200 shown files\nright 180 shown outline\nbottom 130 shown output\nopen notes.md\nopen budget.csv\ncurrent notes.md\n";
    workspace.restore(&saved.parse().expect("disposition"), |id| Some((id.to_string(), editor(&workspace, id, &format!("Contenu de {id}")))));
    workspace.set_modified("notes.md", true);
    workspace.set_modified("budget.csv", false);

    window.set_central_widget(&workspace);
    window.show();
    if let Ok(path) = std::env::var("NATIVEUI_CAPTURE") {
        let (w, a, s) = (window.clone(), app.clone(), workspace.clone());
        if std::env::var_os("SANS_COTES").is_some() {
            s.side_visible(Side::Right).set(false);
            s.side_visible(Side::Bottom).set(false);
        }
        Timer::single_shot(1500, move || {
            w.grab(std::path::Path::new(&path)).expect("capture");
            a.quit();
        });
    }
    app.exec();
}
