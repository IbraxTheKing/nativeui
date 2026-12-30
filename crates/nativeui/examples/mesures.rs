//! Mesures sur le vrai toolkit : démarrage, création, mise à jour, grande
//! liste. À lancer en version optimisée :
//!
//! ```sh
//! cargo run --release -p nativeui --example mesures
//! ```
//!
//! Des ordres de grandeur à comparer avant et après une modification, sur la
//! même machine : rien n'échoue. Les coûts du Core seul se mesurent avec
//! `cargo bench -p nativeui-core`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use nativeui::prelude::*;

/// Sauts mesurés dans la liste, et lignes entre deux sauts.
const JUMPS: usize = 200;
const STRIDE: usize = 4_801;

fn show(name: &str, value: String) {
    println!("{name:<44} {value:>12}");
}

fn ms(d: Duration) -> String {
    format!("{:.2} ms", d.as_secs_f64() * 1000.0)
}

fn main() {
    let start = Instant::now();
    let app = Application::new("ax.ibr.nativeui.mesures");
    let ready = start.elapsed();

    let window = MainWindow::new();
    window.set_window_title("Mesures");
    window.resize(520, 640);
    let binds = Rc::new(Cell::new(0usize));
    let model = ListModel::from_vec((0..1_000_000u32).collect());
    let count = binds.clone();
    let list = VirtualListView::new(&model, 28, || Label::new(""), move |label: &Label, n: &u32, _| {
        count.set(count.get() + 1);
        label.set_text(format!("Fichier n° {n}"));
    });
    list.set_vexpand(true);
    let page = VBoxLayout::new();
    page.add_widget(&list);
    window.set_central_widget(&page);
    window.show();

    // Un battement toutes les millisecondes regarde où en est la liste.
    let tick = Rc::new(Timer::new());
    tick.set_interval(1);
    let (beat, target) = (tick.clone(), Cell::new(None::<(usize, Instant)>));
    let waits: RefCell<Vec<Duration>> = RefCell::default();
    tick.timeout().connect(move |_| {
        let range = list.bound_range();
        match target.get() {
            None if range.is_empty() => return,
            None => {
                show("Application prête", ms(ready));
                show("Première liste affichée", ms(start.elapsed()));
                binds.set(0);
            }
            Some((row, _)) if !range.contains(&row) => return,
            Some((_, since)) => waits.borrow_mut().push(since.elapsed()),
        }
        let done = waits.borrow().len();
        if done < JUMPS {
            let row = (done + 1) * STRIDE;
            target.set(Some((row, Instant::now())));
            list.scroll_to(row);
            return;
        }
        beat.stop();
        let mut w = waits.take();
        w.sort();
        show("Saut dans 1 000 000 de lignes, médiane", ms(w[JUMPS / 2]));
        show("Saut dans 1 000 000 de lignes, 95 %", ms(w[JUMPS * 95 / 100]));
        show("Lignes remplies par saut", (binds.get() / JUMPS).to_string());
        show("Widgets de ligne", list.active_rows().to_string());
        widgets(&page);
        if let Some(app) = Application::instance() {
            app.quit();
        }
    });
    tick.start();
    app.exec();
}

/// Coût par widget, jusqu'au toolkit, sans l'affichage qui suit.
fn widgets(page: &VBoxLayout) {
    const N: usize = 1_000;
    let holder = VBoxLayout::new();
    page.add_widget(&holder);
    let per = |d: Duration| format!("{:.2} µs", d.as_secs_f64() * 1e6 / N as f64);
    let t = Instant::now();
    let labels: Vec<Label> = (0..N)
        .map(|i| {
            let l = Label::new(&i.to_string());
            holder.add_widget(&l);
            l
        })
        .collect();
    show("Créer et placer un Label", per(t.elapsed()));
    let t = Instant::now();
    labels.iter().enumerate().for_each(|(i, l)| l.set_text(format!("{i} bis")));
    show("Changer un texte", per(t.elapsed()));
    let t = Instant::now();
    labels.iter().for_each(|l| l.set_text(l.text()));
    show("Remettre le même texte", per(t.elapsed()));
}
