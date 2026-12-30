//! Tableau trié et filtré, rempli depuis un autre thread.
//!
//! ```sh
//! cargo run -p nativeui-data --example tableau
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_data::{Column, Load, Resource, SortOrder, Table};

#[derive(Clone, PartialEq)]
struct File {
    id: u64,
    name: String,
    kind: &'static str,
    bytes: u64,
}

fn files() -> Result<Vec<File>, String> {
    let kinds = [("rapport", "pdf"), ("photo", "jpg"), ("notes de réunion avec un nom vraiment très long pour une seule colonne", "md"), ("budget", "xlsx")];
    Ok((0..100_000u64)
        .map(|i| {
            let (name, kind) = kinds[(i % 4) as usize];
            File { id: i, name: format!("{name}-{i}.{kind}"), kind, bytes: (i * 7919) % 5_000_000 }
        })
        .collect())
}

fn main() {
    let app = Application::new("ax.ibr.nativeui.tableau");
    let window = MainWindow::new();
    window.set_window_title("Tableau");
    window.resize(720, 520);

    let model: ListModel<File> = ListModel::new();
    let table = Table::new(
        &model,
        |f| f.id,
        vec![
            Column::new("Nom", |f: &File| f.name.clone()).sorted_by(|a, b| a.name.cmp(&b.name)),
            Column::new("Type", |f: &File| f.kind.into()).width(80),
            Column::new("Taille", |f: &File| format!("{} Ko", f.bytes / 1000)).width(110).align_end().sorted_by(|a, b| a.bytes.cmp(&b.bytes)),
        ],
    );
    table.sort().set(Some((2, SortOrder::Descending)));
    table.set_vexpand(true);

    // Le filtre lit le texte cherché ; il suffit de le relancer.
    let wanted = Rc::new(RefCell::new(String::new()));
    let w = wanted.clone();
    table.data().set_filter(move |f| f.name.contains(w.borrow().as_str()));
    let search = LineEdit::search();
    search.set_placeholder_text("Filtrer");
    let t = table.clone();
    search.text_changed().connect(move |text| {
        *wanted.borrow_mut() = text.clone();
        t.data().refresh();
    });

    let status = Label::new("");
    status.set_tone(Tone::Dim);
    let s = status.clone();
    table.selection_changed().connect(move |f| s.set_text(f.as_ref().map_or(String::new(), |f| f.name.clone())));

    let load = Resource::new();
    let (m, s, t) = (model.clone(), status.clone(), table.clone());
    load.state().observe(move |state: &Load<Vec<File>>| match state {
        Load::Ready(files) => {
            m.replace_all(files.clone());
            s.set_text(format!("{} fichiers", files.len()));
            t.select(Some(2));
        }
        Load::Failed(e) => s.set_text(e.clone()),
        _ => s.set_text("Chargement…"),
    });
    load.load(files);

    let page = VBoxLayout::with_spacing(8);
    page.set_padding(12);
    page.add_widget(&search);
    page.add_widget(&table);
    page.add_widget(&status);
    window.set_central_widget(&page);
    window.show();
    if let Ok(path) = std::env::var("NATIVEUI_CAPTURE") {
        let (w, a, t) = (window.clone(), app.clone(), table.clone());
        Timer::single_shot(1500, move || t.select(Some(631 * 2)));
        Timer::single_shot(2500, move || {
            w.grab(std::path::Path::new(&path)).expect("capture");
            a.quit();
        });
    }
    app.exec();
}
