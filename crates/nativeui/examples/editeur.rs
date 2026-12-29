//! Éditeur de code : coloration, diagnostics, annotations, plusieurs
//! curseurs, repli de blocs, recherche et remplacement (Ctrl+F). Avec un fichier en argument, il l'ouvre ; `--grand` génère un
//! texte de 300 000 lignes.
//!
//! ```sh
//! cargo run -p nativeui --example editeur -- src/lib.rs
//! ```

use nativeui::editor::{
    Annotation, Diagnostic, Position, Range, SearchQuery, Selection, Severity, SimpleHighlighter,
};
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

/// Barre de recherche : le moteur trouve et remplace, l'application dessine.
fn find_bar(editor: &CodeEditorView) -> HBoxLayout {
    let bar = HBoxLayout::new();
    bar.set_spacing(6);
    bar.set_contents_margins(8, 6, 8, 6);
    let field = LineEdit::search();
    field.set_placeholder_text("Rechercher");
    let words = CheckBox::new("Mots entiers", false);
    let count = Label::new("");
    count.set_tone(Tone::Dim);
    let by = LineEdit::new();
    by.set_placeholder_text("Remplacer par");
    let (previous, next) = (
        PushButton::with_icon(StandardIcon::ChevronUp, ""),
        PushButton::with_icon(StandardIcon::ChevronDown, ""),
    );
    previous.set_accessible_name("Occurrence précédente");
    next.set_accessible_name("Occurrence suivante");
    let (one, all, close) = (
        PushButton::new("Remplacer"),
        PushButton::new("Tout"),
        PushButton::new("Fermer"),
    );
    bar.add_widget(&field);
    bar.add_widget(&words);
    bar.add_widget(&count);
    bar.add_widget(&previous);
    bar.add_widget(&next);
    bar.add_widget(&by);
    bar.add_widget(&one);
    bar.add_widget(&all);
    bar.add_widget(&close);
    bar.set_visible(false);

    let show_count = {
        let (e, c) = (editor.clone(), count.clone());
        move || {
            let text = e.with(|e| match (e.search(), e.current_match()) {
                (None, _) => String::new(),
                (_, Some(i)) => format!("{} sur {}", i + 1, e.matches().len()),
                _ => format!("{} résultat(s)", e.matches().len()),
            });
            c.set_text(text);
        }
    };
    let search = {
        let (e, f, w, c) = (
            editor.clone(),
            field.clone(),
            words.clone(),
            show_count.clone(),
        );
        move || {
            let query = SearchQuery {
                whole_word: w.is_checked(),
                ..SearchQuery::new(f.text())
            };
            e.update(|e| {
                e.set_search(Some(query));
                e.find_from_caret();
            });
            c();
        }
    };
    let s = search.clone();
    field.text_changed().connect(move |_| s());
    let s = search.clone();
    words.toggled().connect(move |_| s());
    let on = |button: &PushButton, f: fn(&mut nativeui::editor::EditorEngine, &str)| {
        let (e, b, c) = (editor.clone(), by.clone(), show_count.clone());
        button.clicked().connect(move |_| {
            e.update(|e| f(e, &b.text()));
            c();
        });
    };
    on(&previous, |e, _| {
        e.find_previous();
    });
    on(&next, |e, _| {
        e.find_next();
    });
    on(&one, |e, by| {
        e.replace_match(by);
    });
    on(&all, |e, by| {
        e.replace_matches(by);
    });
    let (e, c) = (editor.clone(), show_count.clone());
    field.return_pressed().connect(move |_| {
        e.update(|e| e.find_next());
        c();
    });
    editor.selection_changed().connect(move |_| show_count());

    let (b, f) = (bar.clone(), field.clone());
    editor.find_requested().connect(move |_| {
        b.set_visible(true);
        f.set_focus();
        search();
    });
    let (b, e) = (bar.clone(), editor.clone());
    close.clicked().connect(move |_| {
        b.set_visible(false);
        e.update(|e| e.set_search(None));
        e.set_focus();
    });
    bar
}

fn main() {
    let app = Application::new("org.nativeui.editeur");
    let window = MainWindow::new();
    window.set_window_title("Éditeur de code");
    window.resize(960, 560);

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
        Some(path) => editor.set_text(
            &std::fs::read_to_string(path).unwrap_or_else(|e| format!("// {path} : {e}\n")),
        ),
        None => {
            editor.set_text(SAMPLE);
            let span = |l, a, b| Range::new(Position::new(l, a), Position::new(l, b));
            editor.set_diagnostics(vec![
                Diagnostic {
                    range: span(10, 8, 14),
                    severity: Severity::Warning,
                    message: "variable inutilisée".into(),
                },
                Diagnostic {
                    range: span(14, 4, 14),
                    severity: Severity::Error,
                    message: "exemple d'erreur".into(),
                },
            ]);
            editor.set_annotations(vec![Annotation {
                line: 9,
                text: ": usize".into(),
            }]);
            editor.update(|e| {
                e.set_selections(
                    [9, 11, 14]
                        .map(|l| {
                            let at = e.buffer().line(l).find("before").unwrap_or(0);
                            Selection::new(Position::new(l, at), Position::new(l, at + 6))
                        })
                        .to_vec(),
                )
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
                format!(
                    "Ligne {} sur {} · {} curseur(s){modified}",
                    p.line + 1,
                    e.buffer().line_count(),
                    e.selections().len()
                )
            });
            s.set_text(text);
        }
    };
    show();
    let s = show.clone();
    editor.selection_changed().connect(move |_| s());
    editor.text_changed().connect(move |_| show());

    let wrap = CheckBox::new("Retour à la ligne", false);
    let e = editor.clone();
    wrap.toggled().connect(move |on| e.set_soft_wrap(*on));
    let footer = HBoxLayout::new();
    footer.set_contents_margins(8, 0, 8, 0);
    status.set_hexpand(true);
    footer.add_widget(&status);
    footer.add_widget(&wrap);

    let page = VBoxLayout::new();
    page.set_contents_margins(0, 0, 0, 6);
    page.add_widget(&find_bar(&editor));
    page.add_widget(&editor);
    page.add_widget(&footer);
    window.set_central_widget(&page);
    window.show();
    editor.set_focus();
    app.exec();
}
