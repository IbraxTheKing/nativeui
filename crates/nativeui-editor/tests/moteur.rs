//! Moteur d'édition, sans aucun affichage.

use nativeui_editor::*;
use nativeui_platform::{CanvasMetrics, DrawOp, Key, KeyEvent, Modifiers, MouseButton, PointerEvent, PointerPhase, Preedit};

fn p(line: usize, column: usize) -> Position {
    Position::new(line, column)
}

fn engine(text: &str) -> EditorEngine {
    let mut e = EditorEngine::new(text);
    e.set_metrics(CanvasMetrics { char_width: 10.0, line_height: 20.0, ascent: 15.0 });
    e.set_viewport(600.0, 200.0);
    e.set_focused(true);
    e
}

fn carets(e: &mut EditorEngine, at: &[(usize, usize)]) {
    e.set_selections(at.iter().map(|&(l, c)| Selection::caret(p(l, c))).collect());
}

fn heads(e: &EditorEngine) -> Vec<(usize, usize)> {
    e.selections().iter().map(|s| (s.head.line, s.head.column)).collect()
}

fn go(e: &mut EditorEngine, motion: Motion) {
    e.execute(Command::Move { motion, extend: false });
}

fn texts(e: &mut EditorEngine) -> Vec<(f32, f32, String)> {
    e.render()
        .ops
        .into_iter()
        .filter_map(|o| if let DrawOp::Text { x, y, text, .. } = o { Some((x, y, text)) } else { None })
        .collect()
}

fn mouse(phase: PointerPhase, x: f32, y: f32, clicks: u8, alt: bool) -> PointerEvent {
    PointerEvent { phase, x, y, button: MouseButton::Primary, clicks, modifiers: Modifiers { alt, ..Default::default() } }
}

#[test]
fn typing_at_several_carets_on_the_same_line_and_across_lines() {
    let mut e = engine("ab\ncd");
    carets(&mut e, &[(0, 0), (0, 1), (1, 2)]);
    e.insert_text("x\ny");
    assert_eq!(e.text(), "x\nyax\nyb\ncdx\ny");
    assert_eq!(heads(&e), [(1, 1), (2, 1), (4, 1)]);
    e.execute(Command::Undo);
    assert_eq!(e.text(), "ab\ncd");
    assert_eq!(heads(&e), [(0, 0), (0, 1), (1, 2)]);
    e.execute(Command::Redo);
    assert_eq!(e.text(), "x\nyax\nyb\ncdx\ny");
}

#[test]
fn undo_groups_words_and_tracks_saved_state() {
    let mut e = engine("");
    for c in ["u", "n", " ", "d", "e", "u", "x"] {
        e.insert_text(c);
    }
    assert!(e.is_modified());
    e.execute(Command::Undo);
    assert_eq!(e.text(), "un ");
    e.mark_saved();
    e.insert_text("!");
    assert!(e.is_modified());
    e.execute(Command::Undo);
    assert_eq!(e.text(), "un ");
    assert!(!e.is_modified());
    e.execute(Command::Undo);
    assert_eq!(e.text(), "");
    assert!(e.is_modified());
}

#[test]
fn undo_restores_text_after_random_edits() {
    let mut e = engine("fn main() {\n    let a = 1;\n}\n");
    let start = e.text();
    let mut seed = 3u64;
    let mut rnd = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    use Command::*;
    let commands = [
        Backspace, Delete, DeleteWordLeft, DeleteWordRight, Newline, Indent, Outdent, DuplicateLines, DeleteLines,
        MoveLinesUp, MoveLinesDown, AddCaretAbove, AddCaretBelow, SelectNextOccurrence,
        Move { motion: Motion::WordRight, extend: true }, Move { motion: Motion::Up, extend: true }, Move { motion: Motion::Left, extend: false },
    ];
    let mut o = e.options().clone();
    o.line_comment = Some("//".into());
    e.set_options(o);
    for _ in 0..3000 {
        match rnd(6) {
            0 => e.insert_text(["é", "👩‍👩‍👧", "{", "\t", "日本"][rnd(5)]),
            1 => {
                let l = rnd(e.buffer().line_count());
                let c = rnd(12);
                e.set_selections(vec![Selection::new(p(l, c), p(rnd(4), rnd(9))), Selection::caret(p(rnd(9), rnd(9)))]);
            }
            _ => {
                e.execute(commands[rnd(commands.len())]);
            }
        }
        // Les sélections restent valides, triées et disjointes.
        for s in e.selections() {
            assert_eq!(e.buffer().clamp(s.head), s.head);
            assert_eq!(e.buffer().clamp(s.anchor), s.anchor);
        }
        assert!(e.selections().windows(2).all(|w| w[0].range().end <= w[1].range().start));
        e.render();
    }
    let end = e.text();
    while e.can_undo() {
        e.execute(Undo);
    }
    assert_eq!(e.text(), start);
    while e.can_redo() {
        e.execute(Redo);
    }
    assert_eq!(e.text(), end);
}

#[test]
fn carets_never_stop_inside_a_grapheme() {
    let mut e = engine("e\u{301}👩‍👩‍👧日\tz");
    let mut seen = vec![];
    for _ in 0..5 {
        go(&mut e, Motion::Right);
        seen.push(heads(&e)[0].1);
    }
    let line = e.text();
    assert_eq!(seen, [3, 21, 24, 25, 26]);
    // Colonnes : é 1, emoji 2, idéogramme 2, tabulation jusqu'à 8, z.
    assert_eq!(layout::visual_column(&line, 25, 4), 8);
    e.execute(Command::Backspace);
    e.execute(Command::Backspace);
    e.execute(Command::Backspace);
    e.execute(Command::Backspace);
    assert_eq!(e.text(), "e\u{301}");
}

#[test]
fn vertical_moves_remember_the_column() {
    let mut e = engine("abcdef\nab\nabcdef");
    carets(&mut e, &[(0, 5)]);
    go(&mut e, Motion::Down);
    assert_eq!(heads(&e), [(1, 2)]);
    go(&mut e, Motion::Down);
    assert_eq!(heads(&e), [(2, 5)]);
}

#[test]
fn newline_indents_and_opens_blocks() {
    let mut e = engine("  f() {}");
    carets(&mut e, &[(0, 7)]);
    e.execute(Command::Newline);
    assert_eq!(e.text(), "  f() {\n      \n  }");
    assert_eq!(heads(&e), [(1, 6)]);
    e.execute(Command::Backspace);
    assert_eq!(heads(&e), [(1, 4)]);
}

#[test]
fn line_commands() {
    let mut e = engine("a\nb\nc");
    let mut o = e.options().clone();
    o.line_comment = Some("//".into());
    e.set_options(o);
    e.set_selections(vec![Selection::new(p(0, 0), p(1, 1))]);
    e.execute(Command::ToggleLineComment);
    assert_eq!(e.text(), "// a\n// b\nc");
    e.execute(Command::ToggleLineComment);
    assert_eq!(e.text(), "a\nb\nc");
    e.execute(Command::MoveLinesDown);
    assert_eq!(e.text(), "c\na\nb");
    e.execute(Command::MoveLinesDown);
    assert_eq!(e.text(), "c\na\nb");
    e.execute(Command::Indent);
    assert_eq!(e.text(), "c\n    a\n    b");
    e.execute(Command::Outdent);
    carets(&mut e, &[(2, 0)]);
    e.execute(Command::DuplicateLines);
    assert_eq!(e.text(), "c\na\nb\nb");
    assert_eq!(heads(&e), [(3, 0)]);
    e.execute(Command::DeleteLines);
    e.execute(Command::DeleteLines);
    assert_eq!(e.text(), "c\na");
}

#[test]
fn select_occurrences_wraps_and_stops() {
    let mut e = engine("foo bar foo\nfoo");
    carets(&mut e, &[(0, 9)]);
    for _ in 0..6 {
        e.execute(Command::SelectNextOccurrence);
    }
    assert_eq!(heads(&e), [(0, 3), (0, 11), (1, 3)]);
    e.insert_text("x");
    assert_eq!(e.text(), "x bar x\nx");
}

#[test]
fn clipboard_spreads_over_carets() {
    let mut e = engine("one\ntwo");
    e.set_selections(vec![Selection::new(p(0, 0), p(0, 3)), Selection::new(p(1, 0), p(1, 3))]);
    let copied = e.cut();
    assert_eq!(copied.text(), "one\ntwo");
    assert_eq!(e.text(), "\n");
    e.paste("1\r\n2");
    assert_eq!(e.text(), "1\n2");
    // Sans sélection : la ligne entière.
    carets(&mut e, &[(0, 0)]);
    assert_eq!(e.cut().text(), "1\n");
    assert_eq!(e.text(), "2");
}

#[test]
fn read_only_navigates_but_does_not_edit() {
    let mut e = engine("abc");
    let mut o = e.options().clone();
    o.read_only = true;
    e.set_options(o);
    e.insert_text("x");
    e.paste("x");
    e.cut();
    assert!(!e.execute(Command::Backspace));
    assert!(e.execute(Command::SelectAll));
    assert_eq!(e.text(), "abc");
}

#[test]
fn crlf_is_preserved() {
    let mut e = engine("a\r\nb\r\n");
    carets(&mut e, &[(0, 1)]);
    e.execute(Command::Newline);
    assert_eq!(e.text(), "a\r\n\r\nb\r\n");
}

#[test]
fn diagnostics_and_annotations_follow_the_text() {
    let mut e = engine("one\ntwo\nthree");
    e.set_diagnostics(vec![Diagnostic { range: Range::new(p(1, 0), p(1, 3)), severity: Severity::Error, message: "m".into() }]);
    e.set_annotations(vec![Annotation { line: 1, text: "note".into() }]);
    carets(&mut e, &[(0, 0)]);
    e.insert_text("x\n");
    assert_eq!(e.diagnostics()[0].range, Range::new(p(2, 0), p(2, 3)));
    let (x, y) = e.point_at(p(2, 1));
    assert_eq!(e.diagnostics_at(x, y + 1.0).len(), 1);
    assert!(texts(&mut e).iter().any(|(_, y, t)| t == "note" && *y == 40.0));
    // Supprimer la ligne du dessus la fait remonter avec son annotation.
    e.execute(Command::DeleteLines);
    assert!(texts(&mut e).iter().any(|(_, y, t)| t == "note" && *y == 20.0));
}

#[test]
fn preedit_is_drawn_but_not_in_the_text() {
    let mut e = engine("ab");
    carets(&mut e, &[(0, 1)]);
    let before = e.caret_rect().0;
    e.set_preedit(Preedit { text: "かな".into(), cursor: 3 });
    assert_eq!(e.text(), "ab");
    assert_eq!(e.caret_rect().0, before + 20.0);
    let drawn: Vec<_> = texts(&mut e).into_iter().map(|t| t.2).collect();
    assert_eq!(drawn, ["a", "か", "な", "b", "1"]);
    e.insert_text("仮名");
    assert_eq!(e.text(), "a仮名b");
}

#[test]
fn only_visible_lines_and_columns_are_drawn() {
    let long = "0123456789".repeat(1000);
    let mut e = engine(&format!("{long}\n").repeat(50_000));
    e.go_to(p(25_000, 0));
    let ops = e.render().ops;
    assert!(ops.len() < 60, "{} opérations", ops.len());
    assert!(texts(&mut e).iter().all(|t| t.2.len() < 70));
    go(&mut e, Motion::LineEnd);
    let (x, y) = e.point_at(e.selection().head);
    assert!((0.0..600.0).contains(&x) && (0.0..200.0).contains(&y), "curseur hors vue : {x}, {y}");
}

#[test]
fn far_jump_colours_in_several_frames() {
    let mut e = engine(&"/* a\n*/ let b = 1;\n".repeat(30_000));
    e.set_highlighter(Some(Box::new(SimpleHighlighter::rust())));
    assert!(!e.render().pending);
    e.go_to(p(59_999, 0));
    let mut frames = 1;
    while e.render().pending {
        frames += 1;
    }
    assert!((2..5).contains(&frames), "{frames}");
    let keyword = e.theme().keyword;
    assert!(e.render().ops.iter().any(|o| matches!(o, DrawOp::Text { text, color, .. } if text == "let" && *color == keyword)));
}

#[test]
fn mouse_selects_words_lines_columns() {
    let mut e = engine("foo bar\nfoo bar\nfoo bar");
    let left = e.gutter_width() as f32;
    e.pointer(&mouse(PointerPhase::Down, left + 45.0, 5.0, 2, false));
    assert_eq!(e.selection().range(), Range::new(p(0, 4), p(0, 7)));
    // Glisser vers la gauche étend par mots.
    e.pointer(&mouse(PointerPhase::Move, left + 5.0, 5.0, 0, false));
    assert_eq!(e.selection().range(), Range::new(p(0, 0), p(0, 7)));
    e.pointer(&mouse(PointerPhase::Up, left, 5.0, 0, false));
    assert!(!e.pointer(&mouse(PointerPhase::Move, left, 45.0, 0, false)));

    e.pointer(&mouse(PointerPhase::Down, 5.0, 25.0, 1, false));
    assert_eq!(e.selection().range(), Range::new(p(1, 0), p(2, 0)));
    e.pointer(&mouse(PointerPhase::Up, 5.0, 25.0, 1, false));

    e.pointer(&mouse(PointerPhase::Down, left, 5.0, 1, true));
    e.pointer(&mouse(PointerPhase::Move, left + 30.0, 45.0, 0, true));
    assert_eq!(e.copy().parts, ["foo", "foo", "foo"]);
}

#[test]
fn scrollbar_reaches_both_ends() {
    let mut e = engine(&"x\n".repeat(1000));
    e.pointer(&mouse(PointerPhase::Down, 595.0, 5.0, 1, false));
    e.pointer(&mouse(PointerPhase::Move, 595.0, 500.0, 0, false));
    assert_eq!(e.visible_lines().end, 1001);
    e.pointer(&mouse(PointerPhase::Move, 595.0, -50.0, 0, false));
    assert_eq!(e.visible_lines().start, 0);
}

#[test]
fn shortcuts_differ_between_pc_and_mac() {
    let key = |key, primary, alt| KeyEvent { key, modifiers: Modifiers { primary, shift: false, alt } };
    let word = Some(Command::Move { motion: Motion::WordLeft, extend: false });
    assert_eq!(Command::from_key(key(Key::Left, true, false), KeyProfile::Pc), word);
    assert_eq!(Command::from_key(key(Key::Left, false, true), KeyProfile::Mac), word);
    assert_eq!(Command::from_key(key(Key::Char('s'), true, false), KeyProfile::Pc), None);
    let captured = Command::captured_shortcuts(KeyProfile::Pc);
    assert!(captured.iter().any(|s| s.key == Key::Char('z') && s.shift));
    assert!(!captured.iter().any(|s| s.key == Key::Char('s')));
}
