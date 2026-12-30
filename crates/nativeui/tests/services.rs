//! Services du système : impression, partage, raccourcis globaux, fichiers
//! temporaires.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui::prelude::*;
use nativeui::print::{self, Document, PageSize};
use nativeui::system::{self, GlobalShortcut, ShareContent, TempDir, TempFile};
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Capability, Mutation, PlatformError, Prop, Shortcut, Support};

fn setup() -> Rc<RecordingBackend> {
    let b = RecordingBackend::new(presets::linux_gtk());
    nativeui_core::Context::install(b.clone());
    b
}

fn invoice() -> Document {
    let mut doc = Document::new("Reçu (été)", PageSize::A4);
    for n in 1..=2 {
        doc.page(|w, _| {
            let mut d = Drawing::new();
            let black = Color::rgb(0, 0, 0);
            d.text(w / 2.0, 60.0, &format!("Reçu n° {n} — 12,50 €"), 24.0, black, TextAlign::Center, TextBaseline::Top);
            d
        });
    }
    doc
}

/// La table des positions doit désigner chaque objet : c'est ce qu'un lecteur
/// strict vérifie d'abord.
#[test]
fn a_pdf_has_a_valid_cross_reference_table() {
    let pdf = invoice().to_pdf().unwrap();
    assert!(pdf.starts_with(b"%PDF-1."));
    let text: String = pdf.iter().map(|b| *b as char).collect();
    let start: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
    let mut lines = text[start..].lines();
    assert_eq!(lines.next(), Some("xref"));
    let count: usize = lines.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    lines.next();
    for n in 1..count {
        let at: usize = lines.next().unwrap()[..10].parse().unwrap();
        assert!(text[at..].starts_with(&format!("{n} 0 obj")), "objet {n}");
    }
    assert_eq!(text.matches("/Type /Page ").count() + text.matches("/Type /Page/").count() + text.matches("/Type /Page\n").count(), 2);
}

#[test]
fn an_unprintable_character_is_an_explicit_error() {
    let mut doc = Document::new("t", PageSize::A5.landscape());
    assert!(doc.to_pdf().is_err(), "document vide");
    doc.page(|_, _| {
        let mut d = Drawing::new();
        d.text(0.0, 0.0, "日本", 12.0, Color::rgb(0, 0, 0), TextAlign::Start, TextBaseline::Top);
        d
    });
    assert!(doc.to_pdf().unwrap_err().to_string().contains('日'));
    assert_eq!(print::text_width("日", 12.0, FontWeight::Regular), None);
    // Helvetica : « A » mesure 667 millièmes.
    assert_eq!(print::text_width("AA", 10.0, FontWeight::Regular), Some(13.34));
}

#[test]
fn printing_answers_once_and_cleans_its_file() {
    let b = setup();
    let answer = Rc::new(RefCell::new(None));
    let a = answer.clone();
    invoice().print(None, move |r| *a.borrow_mut() = Some(r)).unwrap();
    assert!(answer.borrow().is_none());
    let job = b.prints.borrow_mut().pop().unwrap();
    assert_eq!(job.title, "Reçu (été)");
    assert_eq!(job.pdf, invoice().to_pdf().unwrap());
    (job.done)(Ok(false));
    assert_eq!(answer.borrow_mut().take(), Some(Ok(false)));
    assert!(print::print_file(None, "t", "/nativeui/absent.pdf".as_ref(), |_| panic!("jamais appelé")).is_err());
}

#[test]
fn services_missing_from_a_platform_say_so() {
    let mut caps = presets::linux_gtk();
    caps.features.insert(Capability::Printing, Support::unsupported("essai"));
    caps.features.insert(Capability::Share, Support::unsupported("essai"));
    caps.features.insert(Capability::GlobalShortcuts, Support::unsupported("essai"));
    nativeui_core::Context::install(RecordingBackend::new(caps));
    let unsupported = |e: PlatformError| matches!(e, PlatformError::Unsupported(_));
    assert!(unsupported(invoice().print(None, |_| panic!("jamais appelé")).unwrap_err()));
    assert!(unsupported(system::share(None, &ShareContent { text: Some("a".into()), ..Default::default() }).unwrap_err()));
    assert!(unsupported(GlobalShortcut::register("Primary+K", "", || {}, |_| panic!("jamais appelé")).err().unwrap()));
}

#[test]
fn sharing_checks_its_content_first() {
    let b = setup();
    assert!(system::share(None, &ShareContent::default()).is_err());
    assert!(system::share(None, &ShareContent { files: vec!["/nativeui/absent".into()], ..Default::default() }).is_err());
    let content = ShareContent { title: "Lien".into(), url: Some("https://example.org".into()), ..Default::default() };
    system::share(None, &content).unwrap();
    assert_eq!(*b.shared.borrow(), [content]);
}

#[test]
fn a_global_shortcut_lives_as_long_as_its_guard() {
    let b = setup();
    let (hits, ready) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
    let (h, r) = (hits.clone(), ready.clone());
    let guard = GlobalShortcut::register("Primary+Shift+K", "Capturer", move || h.set(h.get() + 1), move |x| r.set(x.is_ok())).unwrap();
    assert!(!ready.get(), "jamais pendant l'appel");
    b.fire_timers();
    assert!(ready.get());
    let s = Shortcut::parse("Primary+Shift+K").unwrap();
    assert!(GlobalShortcut::register("Primary+Shift+K", "", || {}, |_| {}).is_err());
    assert!(b.press_global_shortcut(&s));
    assert_eq!(hits.get(), 1);
    drop(guard);
    assert!(!b.press_global_shortcut(&s));
    assert!(GlobalShortcut::register("Primary+", "", || {}, |_| {}).is_err());
}

#[test]
fn temporary_files_disappear_unless_kept() {
    let f = TempFile::new("rapport/../x", "txt").unwrap();
    assert_eq!(f.path().parent().unwrap(), std::env::temp_dir().as_path(), "le nom ne sort pas du dossier");
    std::fs::write(f.path(), "a").unwrap();
    let path = f.path().to_path_buf();
    drop(f);
    assert!(!path.exists());

    let d = TempDir::new("travail").unwrap();
    std::fs::write(d.path().join("a"), "a").unwrap();
    let path = d.path().to_path_buf();
    drop(d);
    assert!(!path.exists());

    let kept = TempFile::new("garde", "").unwrap().keep();
    assert!(kept.is_file());
    std::fs::remove_file(kept).unwrap();
}

#[test]
fn dragged_files_reach_the_backend() {
    let b = setup();
    let l = Label::new("rapport.pdf");
    l.set_drag_files(["/tmp/rapport.pdf"]);
    assert!(b.take_log().iter().any(|m| matches!(m, Mutation::Set { prop: Prop::DragFiles(f), .. } if f == &[std::path::PathBuf::from("/tmp/rapport.pdf")])));
}
