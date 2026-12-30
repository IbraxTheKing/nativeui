//! Mêmes gestes pour tous les widgets que l'utilisateur change : valeur,
//! signal et liaison dans les deux sens.

use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Mutation, Prop, UiEvent};

fn setup() -> Rc<RecordingBackend> {
    let b = RecordingBackend::new(presets::linux_gtk());
    nativeui_core::Context::install(b.clone());
    b
}

/// La propriété règle le widget **et** ce qu'il répond ; l'utilisateur règle
/// la propriété, sans que sa saisie revienne au widget.
fn both_ways<T: Clone + PartialEq + std::fmt::Debug + 'static>(b: &RecordingBackend, id: WidgetId, p: Property<T>, get: impl Fn() -> T, wanted: T, typed: T, event: UiEvent) {
    p.set(wanted.clone());
    assert_eq!(get(), wanted);
    b.take_log();
    b.fire(event);
    assert_eq!((p.get(), get()), (typed.clone(), typed));
    assert!(!b.take_log().iter().any(|m| matches!(m, Mutation::Set { id: i, .. } if *i == id)), "la saisie est revenue au widget");
}

#[test]
fn every_input_binds_both_ways() {
    let b = setup();
    let p = Property::new(false);
    let (s, c, e) = (Switch::new(false), CheckBox::new("", false), Expander::new(""));
    s.bind_checked(&p);
    both_ways(&b, s.widget_id(), p.clone(), || s.is_checked(), true, false, UiEvent::Toggled(s.widget_id(), false));
    c.bind_checked(&p);
    both_ways(&b, c.widget_id(), p.clone(), || c.is_checked(), true, false, UiEvent::Toggled(c.widget_id(), false));
    assert!(!s.is_checked(), "deux widgets sur la même propriété se suivent");
    let p = Property::new(true);
    e.bind_expanded(&p);
    both_ways(&b, e.widget_id(), p, || e.is_expanded(), false, true, UiEvent::Toggled(e.widget_id(), true));

    let (l, t, p) = (LineEdit::new(), TextEdit::new(), Property::new(String::new()));
    l.bind_text(&p);
    both_ways(&b, l.widget_id(), p.clone(), || l.text(), "a".into(), "ab".into(), UiEvent::TextChanged(l.widget_id(), "ab".into()));
    t.bind_plain_text(&p);
    assert_eq!(t.to_plain_text(), "ab");
    both_ways(&b, t.widget_id(), p, || t.to_plain_text(), "c".into(), "cd".into(), UiEvent::TextChanged(t.widget_id(), "cd".into()));

    let (s, p) = (Slider::new(0.0, 9.0, 1.0), Property::new(3.0));
    s.bind_value(&p);
    both_ways(&b, s.widget_id(), p, || s.value(), 4.0, 5.0, UiEvent::ValueChanged(s.widget_id(), 5.0));
    let (c, p) = (ComboBox::new(&["a", "b", "c"]), Property::new(None));
    c.bind_current_index(&p);
    both_ways(&b, c.widget_id(), p, || c.current_index(), Some(1), Some(2), UiEvent::SelectionChanged(c.widget_id(), Some(2)));
    let (d, p) = (DatePicker::new(), Property::new(None));
    d.bind_date(&p);
    both_ways(&b, d.widget_id(), p, || d.date(), Some((2026, 1, 2)), None, UiEvent::DateChanged(d.widget_id(), None));
}

#[test]
fn a_single_child_replaces_the_previous_one() {
    let _b = setup();
    let c = nativeui_core::Context::current();
    let (a, z) = (Label::new(""), Label::new(""));
    let (card, area, section) = (Card::new(), ScrollArea::new(), Expander::new(""));
    for (id, set) in [(card.widget_id(), &(|w: &Label| card.set_widget(w)) as &dyn Fn(&Label)), (area.widget_id(), &|w| area.set_widget(w)), (section.widget_id(), &|w| section.set_widget(w))] {
        set(&a);
        set(&z);
        assert_eq!(c.children(id), [z.widget_id()]);
        assert!(a.is_alive());
    }
}

#[test]
fn removing_a_page_keeps_the_right_one_shown() {
    let b = setup();
    let s = StackedWidget::new();
    let pages = [0, 1, 2].map(|_| Label::new(""));
    for p in &pages {
        s.add_widget(p);
    }
    s.set_current_index(2);
    s.remove_widget(&pages[0]);
    assert_eq!(s.current_index(), 1);
    s.remove_widget(&pages[2]);
    assert_eq!(s.current_index(), 0);
    assert!(b.take_log().iter().any(|m| matches!(m, Mutation::Set { prop: Prop::CurrentPage(0), .. })));
    s.remove_widget(&pages[1]);
    s.remove_widget(&pages[1]);
    assert_eq!((s.count(), s.current_index()), (0, 0));
}
