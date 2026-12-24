//! Éditeur de code : coloration, diagnostics, annotations, plusieurs
//! curseurs. Avec un fichier en argument, il l'ouvre ; `--grand` génère un
//! texte de 300 000 lignes.
//!
//! ```sh
//! cargo run -p nativeui --example editeur -- src/lib.rs
//! ```

use nativeui::editor::{Annotation, Diagnostic, Position, Range, Selection, Severity, SimpleHighlighter};
use nativeui::prelude::*;

const SAMPLE: &str = r#"//! Un compteur partagé.
use std::sync::atomic::{AtomicUsize, Ordering};

/* Le total est global :
   il survit à chaque appel. */
static TOTAL: AtomicUsize = AtomicUsize::new(0);

/// Ajoute `n` et renvoie le nouveau total.
pub fn add(n: usize) -> usize {
    let before = TOTAL.fetch_add(n, Ordering::Relaxed);
    let unused = 42;
    if before >= 10 && n != 0 {
        println!("déjà {before} — 日本語 👩‍👩‍👧 ok");
    }
    before + n
}
"#;

fn main() {
    let app = Application::new("org.nativeui.editeur");
    let window = MainWindow::new();
    window.set_window_title("Éditeur de code");
    window.resize(820, 560);

    let editor = CodeEditorView::new();
    editor.set_vexpand(true);
    editor.set_accessible_name("Code source");
    editor.set_highlighter(SimpleHighlighter::rust());
    editor.update(|e| {
        let mut o = e.options().clone();
        o.line_comment = Some("//".into());
        e.set_options(o);
    });

    match std::env::args().nth(1).as_deref() {
        Some("--grand") => {
            editor.set_text(&SAMPLE.repeat(18_750));
            editor.go_to(299_990, 0);
        }
        Some(path) => editor.set_text(&std::fs::read_to_string(path).unwrap_or_else(|e| format!("// {path} : {e}\n"))),
        None => {
            editor.set_text(SAMPLE);
            let span = |l, a, b| Range::new(Position::new(l, a), Position::new(l, b));
            editor.set_diagnostics(vec![
                Diagnostic { range: span(10, 8, 14), severity: Severity::Warning, message: "variable inutilisée".into() },
                Diagnostic { range: span(14, 4, 14), severity: Severity::Error, message: "exemple d'erreur".into() },
            ]);
            editor.set_annotations(vec![Annotation { line: 9, text: ": usize".into() }]);
            editor.update(|e| {
                e.set_selections([9, 11, 14].map(|l| {
                    let at = e.buffer().line(l).find("before").unwrap_or(0);
                    Selection::new(Position::new(l, at), Position::new(l, at + 6))
                }).to_vec())
            });
        }
    }

    let status = Label::new("");
    status.set_tone(Tone::Dim);
    let show = {
        let (s, e) = (status.clone(), editor.clone());
        move || {
            let text = e.with(|e| {
                let p = e.selection().head;
                let modified = if e.is_modified() { " · modifié" } else { "" };
                format!("Ligne {} sur {} · {} curseur(s){modified}", p.line + 1, e.buffer().line_count(), e.selections().len())
            });
            s.set_text(text);
        }
    };
    show();
    let s = show.clone();
    editor.selection_changed().connect(move |_| s());
    editor.text_changed().connect(move |_| show());

    let page = VBoxLayout::new();
    page.set_contents_margins(0, 0, 0, 6);
    page.add_widget(&editor);
    page.add_widget(&status);
    window.set_central_widget(&page);
    window.show();
    editor.set_focus();
    app.exec();
}
