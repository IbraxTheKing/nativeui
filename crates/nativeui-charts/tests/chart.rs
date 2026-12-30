//! Graphique, sans écran : clavier, lecteurs d'écran, export.

use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_charts::{Chart, ChartKind, Series};
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{KeyEvent, Mutation, Prop, UiEvent};

fn setup() -> (Rc<RecordingBackend>, Chart) {
    let b = RecordingBackend::new(presets::linux_gtk());
    nativeui_core::Context::install(b.clone());
    let c = Chart::new(ChartKind::Line, "Températures");
    c.set_labels(["lun.", "mar.", "mer."]);
    c.set_series([Series::with_gaps("Paris", [Some(12.0), None, Some(15.5)]), Series::new("Lyon", [14.0, 18.0])]);
    (b, c)
}

/// Dernière description donnée aux lecteurs d'écran.
fn spoken(b: &RecordingBackend) -> String {
    let text = b.take_log().into_iter().rev().find_map(|m| match m {
        Mutation::Set { prop: Prop::AccessibleDescription(t), .. } => Some(t),
        _ => None,
    });
    text.unwrap_or_default()
}

fn press(b: &RecordingBackend, c: &Chart, key: Key) {
    b.fire(UiEvent::KeyPressed(c.widget_id(), KeyEvent { key, modifiers: Modifiers::default() }));
}

#[test]
fn the_keyboard_walks_the_points_and_says_them() {
    let (b, c) = setup();
    assert!(spoken(&b).contains("12"), "le résumé est lu d'abord");
    press(&b, &c, Key::Right);
    assert_eq!(spoken(&b), "lun.: Paris 12, Lyon 14");
    press(&b, &c, Key::End);
    press(&b, &c, Key::Right);
    assert_eq!(c.current().get(), Some(2), "s'arrête au bout");
    assert!(spoken(&b).contains("Lyon —"), "une valeur manquante se dit");
    press(&b, &c, Key::Escape);
    assert_eq!(c.current().get(), None);
}

#[test]
fn a_point_that_disappeared_is_not_current_any_more() {
    let (_b, c) = setup();
    c.current().set(Some(2));
    c.set_series([Series::new("Paris", [1.0])]);
    assert_eq!(c.current().get(), None);
}

#[test]
fn the_table_view_keeps_its_columns() {
    let (_b, c) = setup();
    c.set_labels(["a\tb", "mar."]);
    assert_eq!(c.to_tsv(), "\tParis\tLyon\na b\t12\t14\nmar.\t\t18\n3\t15.5\t");
}

/// Aucune donnée, une seule valeur, que des trous, des valeurs égales ou
/// négatives, une surface minuscule : rien de tout cela ne doit paniquer.
#[test]
fn every_kind_draws_awkward_data() {
    let (_b, c) = setup();
    let sets: [Vec<Series>; 6] = [
        vec![],
        vec![Series::new("a", [])],
        vec![Series::new("a", [3.0])],
        vec![Series::with_gaps("a", [None, None])],
        vec![Series::new("a", [0.0, 0.0]), Series::new("b", [-5.0, 5.0])],
        vec![Series::new("a", [f64::NAN, f64::INFINITY, 1e300])],
    ];
    for set in sets {
        c.set_series(set);
        for kind in [ChartKind::Line, ChartKind::Area, ChartKind::Bars, ChartKind::StackedBars] {
            c.set_kind(kind);
            for (w, h) in [(400.0, 300.0), (10.0, 5.0), (0.0, 0.0)] {
                c.drawing(w, h);
            }
        }
    }
}
