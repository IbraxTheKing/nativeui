//! Thèmes distribuables, sans écran.

use std::rc::Rc;

use nativeui::prelude::*;
use nativeui::theme;
use nativeui_core::testing::{presets, RecordingBackend};

const NIGHT: &str = "@theme { name: \"Nuit\"; scheme: dark; accent: #7aa2f7; } * { --fond: #1a1b26; }";

fn setup() -> Rc<RecordingBackend> {
    let b = RecordingBackend::new(presets::linux_gtk());
    nativeui_core::Context::install(b.clone());
    b
}

#[test]
fn a_theme_applies_then_leaves_nothing_behind() {
    let b = setup();
    let l = Label::new("");
    let t = Theme::parse(NIGHT).unwrap();
    t.apply();
    assert_eq!(theme::current().get().map(|i| i.name), Some("Nuit".into()));
    assert_eq!(l.style_color("--fond"), Some(Color::hex("1a1b26")));
    assert_eq!((b.scheme.get(), b.accent.get()), (ColorScheme::Dark, Some(Color::hex("7aa2f7"))));

    // Un thème sans schéma ni accent ne garde pas ceux du précédent.
    Theme::parse("@theme { name: \"Sobre\"; }").unwrap().apply();
    assert_eq!(l.style_color("--fond"), None);
    assert_eq!((b.scheme.get(), b.accent.get()), (ColorScheme::System, None));

    t.apply();
    theme::reset();
    assert_eq!(theme::current().get(), None);
    assert_eq!((b.scheme.get(), b.accent.get()), (ColorScheme::System, None));
}

/// Sans thème, `reset` ne touche pas au choix de l'application.
#[test]
fn reset_without_a_theme_changes_nothing() {
    let b = setup();
    nativeui::set_color_scheme(ColorScheme::Dark);
    theme::reset();
    assert_eq!(b.scheme.get(), ColorScheme::Dark);
}

#[test]
fn a_folder_lists_its_themes_and_its_mistakes() {
    let dir = nativeui::system::TempDir::new("themes").unwrap();
    std::fs::write(dir.path().join("b.nuis"), NIGHT).unwrap();
    std::fs::write(dir.path().join("a.nuis"), "@theme { name: \"Aube\"; }").unwrap();
    std::fs::write(dir.path().join("c.nuis"), "Label { tone: dim; }").unwrap();
    std::fs::write(dir.path().join("lisez-moi.txt"), "…").unwrap();
    let (themes, errors) = Theme::list(dir.path());
    assert_eq!(themes.iter().map(|t| t.info().name.as_str()).collect::<Vec<_>>(), ["Aube", "Nuit"]);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].to_string().contains("c.nuis"));
    assert!(Theme::list("/nulle/part").0.is_empty());
}

/// Un fichier modifié est relu ; après un autre thème, il ne revient pas.
#[test]
fn a_theme_file_is_followed_only_while_it_is_applied() {
    let b = setup();
    let l = Label::new("");
    let dir = nativeui::system::TempDir::new("themes").unwrap();
    let path = dir.path().join("t.nuis");
    let write = |n: u32, secs: u64| {
        std::fs::write(&path, format!("@theme {{ name: \"T\"; }} * {{ --n: {n}; }}")).unwrap();
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
    };
    write(1, 1000);
    Theme::load(&path).unwrap().apply();
    write(2, 2000);
    b.fire_timers();
    assert_eq!(l.style_number("--n"), Some(2.0));
    Theme::parse(NIGHT).unwrap().apply();
    write(3, 3000);
    b.fire_timers();
    assert_eq!(l.style_number("--n"), None);
}
