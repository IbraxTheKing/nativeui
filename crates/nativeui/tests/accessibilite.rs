//! Contrat d'accessibilité (fiche d'évolution, phase 3, § 6).

use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Mutation, Prop};

fn app(caps: Capabilities) -> (Application, Rc<RecordingBackend>) {
    let b = RecordingBackend::new(caps);
    (Application::with_backend("test.a11y", b.clone()), b)
}

fn props(b: &RecordingBackend, id: WidgetId) -> Vec<Prop> {
    b.take_log()
        .into_iter()
        .filter_map(|m| match m {
            Mutation::Set { id: i, prop } if i == id => Some(prop),
            _ => None,
        })
        .collect()
}

#[test]
fn accessible_properties_reach_the_backend() {
    let (_app, b) = app(presets::linux_gtk());
    let label = Label::new("Nom du fichier");
    let field = LineEdit::new();
    let canvas = Canvas::new();
    b.take_log();
    field.set_accessible_labelled_by(&label);
    field.set_accessible_state(AccessibleState {
        required: true,
        invalid: true,
        ..Default::default()
    });
    assert_eq!(
        props(&b, field.widget_id()),
        vec![
            Prop::AccessibleLabelledBy(Some(label.widget_id())),
            Prop::AccessibleState(AccessibleState {
                required: true,
                invalid: true,
                ..Default::default()
            }),
        ]
    );
    canvas.set_accessible_role(AccessibleRole::Document);
    canvas.set_accessible_name("Éditeur de code");
    canvas.set_accessible_description("main.rs, ligne 12");
    assert_eq!(
        props(&b, canvas.widget_id()),
        vec![
            Prop::AccessibleRole(AccessibleRole::Document),
            Prop::AccessibleName("Éditeur de code".into()),
            Prop::AccessibleDescription("main.rs, ligne 12".into()),
        ]
    );
    let deco = Icon::new(StandardIcon::Home);
    b.take_log();
    deco.set_accessible_hidden(true);
    assert_eq!(
        props(&b, deco.widget_id()),
        vec![Prop::AccessibleHidden(true)]
    );
}

#[test]
fn live_region_announces_new_text() {
    let (_app, b) = app(presets::linux_gtk());
    let status = Label::new("");
    status.set_accessible_live(Some(Politeness::Polite));
    status.set_text("3 résultats");
    status.set_text("");
    let alert = Label::new("");
    alert.set_accessible_live(Some(Politeness::Assertive));
    alert.set_text("Échec de la compilation");
    alert.set_accessible_live(None);
    alert.set_text("ignoré");
    assert_eq!(
        *b.announcements.borrow(),
        vec![
            (
                Some(status.widget_id()),
                "3 résultats".to_string(),
                Politeness::Polite
            ),
            (
                Some(alert.widget_id()),
                "Échec de la compilation".to_string(),
                Politeness::Assertive
            ),
        ]
    );
}

#[test]
fn announce_is_explicit_when_unsupported() {
    let mut caps = presets::linux_gtk();
    caps.features
        .remove(&Capability::AccessibilityAnnouncements);
    let (app, _b) = app(caps);
    assert!(matches!(
        app.announce("Enregistré", Politeness::Polite),
        Err(PlatformError::Unsupported(_))
    ));
}

#[test]
fn application_announce() {
    let (app, b) = app(presets::linux_gtk());
    app.announce("Fichier enregistré", Politeness::Polite)
        .unwrap();
    assert_eq!(
        b.announcements.borrow()[0],
        (None, "Fichier enregistré".to_string(), Politeness::Polite)
    );
}
