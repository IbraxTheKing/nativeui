//! Espace de travail, sans écran.

use std::cell::RefCell;
use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_workspace::{Layout, Side, Workspace};

fn workspace() -> Workspace {
    nativeui_core::Context::install(RecordingBackend::new(presets::linux_gtk()));
    let w = Workspace::new();
    w.add_panel(Side::Left, "files", "Fichiers", &Label::new(""));
    w.add_panel(Side::Left, "search", "Recherche", &Label::new(""));
    w
}

fn open(w: &Workspace, id: &str) -> Label {
    let page = Label::new(id);
    w.open(id, id, || page.clone());
    page
}

#[test]
fn a_document_opens_once_and_dies_with_its_tab() {
    let w = workspace();
    let a = open(&w, "a");
    open(&w, "b");
    w.open("a", "a", || -> Label { panic!("déjà ouvert") });
    assert_eq!(w.current().get(), Some("a".into()));
    assert_eq!(w.documents(), ["a", "b"]);
    w.request_close("a");
    assert!(!a.is_alive());
    assert_eq!(w.current().get(), Some("b".into()));
    w.close("b");
    w.close("b");
    assert_eq!(w.current().get(), None);
}

#[test]
fn a_modified_document_closes_only_if_the_application_agrees() {
    let w = workspace();
    open(&w, "a");
    w.set_modified("a", true);
    let asked = Rc::new(RefCell::new(Vec::new()));
    let seen = asked.clone();
    w.close_requested().connect(move |id| seen.borrow_mut().push(id.clone()));
    w.request_close("a");
    assert_eq!(*asked.borrow(), ["a"]);
    assert_eq!(w.documents(), ["a"]);
    w.set_modified("a", false);
    w.request_close("a");
    assert!(w.documents().is_empty());
}

/// Fermer le document courant depuis l'annonce d'une autre fermeture.
#[test]
fn closing_while_closing_is_safe() {
    let w = workspace();
    for id in ["a", "b", "c"] {
        open(&w, id);
    }
    let me = w.clone();
    w.closed().connect(move |id| {
        if id == "c" {
            me.close("a");
        }
    });
    w.close("c");
    assert_eq!(w.documents(), ["b"]);
    assert_eq!(w.current().get(), Some("b".into()));
}

#[test]
fn the_layout_comes_back_without_what_disappeared() {
    let w = workspace();
    for id in ["a", "gone", "b"] {
        open(&w, id);
    }
    w.open("a", "a", || Label::new(""));
    assert!(w.show_panel("search"));
    assert!(!w.show_panel("absent"));
    w.side_visible(Side::Left).set(false);
    let saved: Layout = w.layout().to_string().parse().unwrap();

    let w = workspace();
    w.restore(&saved, |id| (id != "gone").then(|| (id.to_uppercase(), Label::new(id))));
    assert_eq!(w.documents(), ["a", "b"]);
    assert_eq!(w.title("a"), Some("A".into()));
    assert_eq!(w.current().get(), Some("a".into()));
    let l = w.layout();
    assert_eq!((l.left.visible, l.left.current.as_deref()), (false, Some("search")));
    assert!(!l.right.visible);
}
