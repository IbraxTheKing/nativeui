//! `view!` construit le même arbre que les appels écrits à la main.

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Mutation, Prop};

#[test]
fn the_macro_nests_repeats_and_chooses() {
    let b = RecordingBackend::new(presets::linux_gtk());
    nativeui_core::Context::install(b.clone());
    let kept = Label::new("gardé");
    let absent: Option<&str> = None;
    let root = nativeui::view!(VBoxLayout::new() => {
        &kept;
        HBoxLayout::new() => {
            for t in ["a", "b"] => { Label::new(t); }
            if false => { Label::new("jamais"); }
            if let Some(t) = absent => { Label::new(t); }
        }
        Card::new() => { Label::new("carte").configure(|l| l.set_tone(Tone::Dim)) }
        Label::new("fin")
    });
    let log = b.take_log();
    let texts: Vec<_> = log.iter().filter_map(|m| if let Mutation::Set { prop: Prop::Text(t), .. } = m { Some(t.as_str()) } else { None }).collect();
    assert_eq!(texts, ["gardé", "a", "b", "carte", "fin"]);
    let children: Vec<_> = log.iter().filter_map(|m| if let Mutation::Insert { parent, child, index } = m { (*parent == root.widget_id()).then_some((*child, *index)) } else { None }).collect();
    assert_eq!(children.len(), 4);
    assert_eq!(children[0], (kept.widget_id(), 0));
    assert_eq!(children.iter().map(|c| c.1).collect::<Vec<_>>(), [0, 1, 2, 3]);
}
