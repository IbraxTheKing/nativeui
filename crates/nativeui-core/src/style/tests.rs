use std::rc::Rc;

use nativeui_platform::{Appearance, Color, ColorScheme, Margins, Mutation, Orientation, Prop, TextStyle, Tone, UiEvent, WidgetId, WidgetKind, APP};

use super::*;
use crate::testing::{presets, RecordingBackend};
use crate::Context;

fn ctx() -> (Context, Rc<RecordingBackend>) {
    let b = RecordingBackend::new(presets::linux_gtk());
    let c = Context::install(b.clone());
    (c, b)
}

fn props_of(log: &[Mutation], id: WidgetId) -> Vec<Prop> {
    log.iter()
        .filter_map(|m| match m {
            Mutation::Set { id: i, prop } if *i == id => Some(prop.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn parses_rules_vars_and_conditions() {
    let s = StyleSheet::parse(
        r#"
        // commentaire
        $fond: #f7f8fa;
        @scheme dark { $fond: #2b2d30; }
        HBox.status > Label, #core { text-style: caption; margin: 0 8; }
        @platform windows, macos { Button { button-style: flat } }
        /* bloc */
        "#,
    )
    .unwrap();
    assert_eq!(s.rules.len(), 2);
    assert_eq!(s.vars.len(), 2);
    assert_eq!(s.rules[0].selectors.len(), 2);
    assert_eq!(s.rules[0].selectors[0].parts.len(), 2);
    assert_eq!(s.rules[0].selectors[0].parts[1].0, Combinator::Child);
    assert_eq!(s.rules[1].conds.len(), 1);
}

#[test]
fn errors_have_positions() {
    let e = StyleSheet::parse("Label {\n  colr: red;\n}").unwrap_err();
    assert_eq!((e.line, e.col), (2, 3));
    assert!(e.message.contains("colr"));
    let e = StyleSheet::parse("Label { margin: 4 ").unwrap_err();
    assert!(e.message.contains('}'));
    assert!(StyleSheet::parse("@media x {}").is_err());
}

#[test]
fn applies_by_type_name_and_class_with_specificity() {
    let (c, b) = ctx();
    c.set_style_sheet(
        "app",
        StyleSheet::parse(
            "#titre { tone: accent; } .bar Label { tone: dim; text-style: caption; } Label { tone: error; margin: 2 4; }",
        )
        .unwrap(),
    );
    let bar = c.create(WidgetKind::Box(Orientation::Horizontal));
    c.set_style_class(bar, "bar", true);
    b.take_log();
    let l = c.create(WidgetKind::Label);
    let t = c.create(WidgetKind::Label);
    c.set_style_name(t, Some("titre"));
    c.append(bar, l);
    c.append(bar, t);
    let log = b.take_log();
    let pl = props_of(&log, l);
    assert!(pl.contains(&Prop::Tone(Tone::Dim)), "{pl:?}");
    assert!(pl.contains(&Prop::TextStyle(TextStyle::Caption)));
    assert!(pl.contains(&Prop::Margins(Margins::symmetric(2, 4))));
    let pt = props_of(&log, t);
    assert!(pt.contains(&Prop::Tone(Tone::Accent)), "{pt:?}");
    assert!(!pt.contains(&Prop::Tone(Tone::Dim)));
}

#[test]
fn code_wins_over_style() {
    let (c, b) = ctx();
    c.set_style_sheet("app", StyleSheet::parse("Label { tone: dim; }").unwrap());
    let l = c.create(WidgetKind::Label);
    c.set(l, Prop::Tone(Tone::Error));
    b.take_log();
    c.set_style_sheet("app", StyleSheet::parse("Label { tone: success; }").unwrap());
    assert!(props_of(&b.take_log(), l).is_empty());
    // Une vue rend la main au style après construction.
    c.unpin(l);
    assert_eq!(props_of(&b.take_log(), l), vec![Prop::Tone(Tone::Success)]);
}

#[test]
fn hot_reload_resets_dropped_properties() {
    let (c, b) = ctx();
    c.set_style_sheet("app", StyleSheet::parse("Card { background: #ff0000; padding: 8; }").unwrap());
    let card = c.create(WidgetKind::Card);
    b.take_log();
    c.set_style_sheet("app", StyleSheet::parse("Card { padding: 8; }").unwrap());
    assert_eq!(props_of(&b.take_log(), card), vec![Prop::Background(None)]);
}

#[test]
fn variables_and_scheme_follow_appearance() {
    let (c, b) = ctx();
    c.set_style_sheet(
        "app",
        StyleSheet::parse("$fond: #ffffff; @scheme dark { $fond: #202020; } Card { background: $fond; color: mix(#000, #fff, 0.5); }")
            .unwrap(),
    );
    let card = c.create(WidgetKind::Card);
    let p = props_of(&b.take_log(), card);
    assert!(p.contains(&Prop::Background(Some(Color::rgb(255, 255, 255)))), "{p:?}");
    assert!(p.contains(&Prop::Foreground(Some(Color::rgb(128, 128, 128)))));
    b.fire(UiEvent::Appearance(Appearance { dark: true, ..Default::default() }));
    assert_eq!(props_of(&b.take_log(), card), vec![Prop::Background(Some(Color::rgb(0x20, 0x20, 0x20)))]);
    let _ = APP;
}

#[test]
fn platform_blocks() {
    let (c, b) = ctx();
    c.set_style_sheet("app", StyleSheet::parse("@platform windows { Label { tone: dim } } @platform linux { Label { tone: accent } }").unwrap());
    let l = c.create(WidgetKind::Label);
    assert_eq!(props_of(&b.take_log(), l), vec![Prop::Tone(Tone::Accent)]);
}

#[test]
fn inline_style_and_custom_properties() {
    let (c, b) = ctx();
    c.set_style_sheet("app", StyleSheet::parse("Window { --editor-bg: #1e1f22; } Label { tone: dim; }").unwrap());
    let w = c.create(WidgetKind::Window);
    let l = c.create(WidgetKind::Label);
    c.append(w, l);
    c.set_inline_style(l, Some(InlineStyle::parse("tone: warning; min-width: 40").unwrap()));
    let p = props_of(&b.take_log(), l);
    assert_eq!(p.last(), Some(&Prop::MinSize { width: 40, height: -1 }));
    assert!(p.contains(&Prop::Tone(Tone::Warning)));
    assert_eq!(c.style_var(l, "--editor-bg"), Some(vec![StyleValue::Color(Color::hex("#1e1f22"))]));
}

#[test]
fn layers_cascade_in_order() {
    let (c, b) = ctx();
    c.set_style_sheet("app", StyleSheet::parse("Label { tone: dim; }").unwrap());
    c.set_style_sheet("user", StyleSheet::parse("Label { tone: accent; }").unwrap());
    let l = c.create(WidgetKind::Label);
    assert_eq!(props_of(&b.take_log(), l), vec![Prop::Tone(Tone::Accent)]);
    assert_eq!(c.style_layers(), vec!["app", "user"]);
}

#[test]
fn no_style_no_cost() {
    let (c, b) = ctx();
    let l = c.create(WidgetKind::Label);
    assert_eq!(b.take_log(), vec![Mutation::Create { id: l, kind: WidgetKind::Label }]);
}

#[test]
fn a_theme_keeps_the_last_word_and_describes_itself() {
    let (c, b) = ctx();
    let theme = StyleSheet::parse("@theme { name: \"Nuit\"; author: \"Ada\"; scheme: dark; accent: #7aa2f7; futur: 3; } $t: accent;").unwrap();
    let info = theme.theme().unwrap();
    assert_eq!((info.name.as_str(), info.author.as_deref(), info.scheme), ("Nuit", Some("Ada"), Some(ColorScheme::Dark)));
    assert_eq!(info.accent, Some(Color::hex("7aa2f7")));
    c.set_style_sheet(THEME_LAYER, theme);
    c.set_style_sheet("app", StyleSheet::parse("$t: dim; Label { tone: $t; }").unwrap());
    let l = c.create(WidgetKind::Label);
    assert_eq!(props_of(&b.take_log(), l), vec![Prop::Tone(Tone::Accent)]);
    assert_eq!(c.style_layers(), ["app", THEME_LAYER]);
}

#[test]
fn a_bad_theme_block_is_refused_where_it_is_wrong() {
    for (src, line) in [("@theme { }", 1), ("\n@theme { name: Nuit; }", 2), ("@theme { name: \"a\"; accent: #zz; }", 1), ("@theme { name: \"a\"; }\n@theme { name: \"b\"; }", 2), ("@scheme dark { @theme { name: \"a\"; } }", 1)] {
        assert_eq!(StyleSheet::parse(src).unwrap_err().line, line, "{src}");
    }
}
