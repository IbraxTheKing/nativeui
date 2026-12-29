//! Moteur d'édition, sans aucun affichage.

use nativeui_editor::*;
use nativeui_platform::{
    CanvasMetrics, DrawOp, Key, KeyEvent, Modifiers, MouseButton, PointerEvent, PointerPhase,
    Preedit,
};

fn p(line: usize, column: usize) -> Position {
    Position::new(line, column)
}

fn engine(text: &str) -> EditorEngine {
    let mut e = EditorEngine::new(text);
    e.set_metrics(CanvasMetrics {
        char_width: 10.0,
        line_height: 20.0,
        ascent: 15.0,
    });
    e.set_viewport(600.0, 200.0);
    e.set_focused(true);
    e
}

fn carets(e: &mut EditorEngine, at: &[(usize, usize)]) {
    e.set_selections(at.iter().map(|&(l, c)| Selection::caret(p(l, c))).collect());
}

fn heads(e: &EditorEngine) -> Vec<(usize, usize)> {
    e.selections()
        .iter()
        .map(|s| (s.head.line, s.head.column))
        .collect()
}

fn go(e: &mut EditorEngine, motion: Motion) {
    e.execute(Command::Move {
        motion,
        extend: false,
    });
}

fn texts(e: &mut EditorEngine) -> Vec<(f32, f32, String)> {
    e.render()
        .ops
        .into_iter()
        .filter_map(|o| {
            if let DrawOp::Text { x, y, text, .. } = o {
                Some((x, y, text))
            } else {
                None
            }
        })
        .collect()
}

fn mouse(phase: PointerPhase, x: f32, y: f32, clicks: u8, alt: bool) -> PointerEvent {
    PointerEvent {
        phase,
        x,
        y,
        button: MouseButton::Primary,
        clicks,
        modifiers: Modifiers {
            alt,
            ..Default::default()
        },
    }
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
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    use Command::*;
    let commands = [
        Backspace,
        Delete,
        DeleteWordLeft,
        DeleteWordRight,
        Newline,
        Indent,
        Outdent,
        DuplicateLines,
        DeleteLines,
        MoveLinesUp,
        MoveLinesDown,
        AddCaretAbove,
        AddCaretBelow,
        SelectNextOccurrence,
        Move {
            motion: Motion::WordRight,
            extend: true,
        },
        Move {
            motion: Motion::Up,
            extend: true,
        },
        Move {
            motion: Motion::Left,
            extend: false,
        },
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
                e.set_selections(vec![
                    Selection::new(p(l, c), p(rnd(4), rnd(9))),
                    Selection::caret(p(rnd(9), rnd(9))),
                ]);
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
        assert!(e
            .selections()
            .windows(2)
            .all(|w| w[0].range().end <= w[1].range().start));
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
    e.set_selections(vec![
        Selection::new(p(0, 0), p(0, 3)),
        Selection::new(p(1, 0), p(1, 3)),
    ]);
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
    e.set_diagnostics(vec![Diagnostic {
        range: Range::new(p(1, 0), p(1, 3)),
        severity: Severity::Error,
        message: "m".into(),
    }]);
    e.set_annotations(vec![Annotation {
        line: 1,
        text: "note".into(),
    }]);
    carets(&mut e, &[(0, 0)]);
    e.insert_text("x\n");
    assert_eq!(e.diagnostics()[0].range, Range::new(p(2, 0), p(2, 3)));
    let (x, y) = e.point_at(p(2, 1));
    assert_eq!(e.diagnostics_at(x, y + 1.0).len(), 1);
    assert!(texts(&mut e)
        .iter()
        .any(|(_, y, t)| t == "note" && *y == 40.0));
    // Supprimer la ligne du dessus la fait remonter avec son annotation.
    e.execute(Command::DeleteLines);
    assert!(texts(&mut e)
        .iter()
        .any(|(_, y, t)| t == "note" && *y == 20.0));
}

#[test]
fn preedit_is_drawn_but_not_in_the_text() {
    let mut e = engine("ab");
    carets(&mut e, &[(0, 1)]);
    let before = e.caret_rect().0;
    e.set_preedit(Preedit {
        text: "かな".into(),
        cursor: 3,
    });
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
    assert!(
        (0.0..600.0).contains(&x) && (0.0..200.0).contains(&y),
        "curseur hors vue : {x}, {y}"
    );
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
    assert!(e.render().ops.iter().any(
        |o| matches!(o, DrawOp::Text { text, color, .. } if text == "let" && *color == keyword)
    ));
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
    let key = |key, primary, alt| KeyEvent {
        key,
        modifiers: Modifiers {
            primary,
            shift: false,
            alt,
        },
    };
    let word = Some(Command::Move {
        motion: Motion::WordLeft,
        extend: false,
    });
    assert_eq!(
        Command::from_key(key(Key::Left, true, false), KeyProfile::Pc),
        word
    );
    assert_eq!(
        Command::from_key(key(Key::Left, false, true), KeyProfile::Mac),
        word
    );
    assert_eq!(
        Command::from_key(key(Key::Char('s'), true, false), KeyProfile::Pc),
        None
    );
    let captured = Command::captured_shortcuts(KeyProfile::Pc);
    assert!(captured.iter().any(|s| s.key == Key::Char('z') && s.shift));
    assert!(!captured.iter().any(|s| s.key == Key::Char('s')));
}

fn found(e: &EditorEngine) -> Vec<(usize, usize, usize)> {
    e.matches()
        .iter()
        .map(|m| (m.start.line, m.start.column, m.end.column))
        .collect()
}

#[test]
fn search_case_words_and_wrapping() {
    let mut e = engine("Été, ÉTÉ\nl'été d'étés\nrien\nété");
    e.set_search(Some(SearchQuery::new("été")));
    assert_eq!(
        found(&e),
        [(0, 0, 5), (0, 7, 12), (1, 2, 7), (1, 10, 15), (3, 0, 5)]
    );
    e.set_search(Some(SearchQuery {
        whole_word: true,
        ..SearchQuery::new("été")
    }));
    assert_eq!(found(&e).len(), 4);
    e.set_search(Some(SearchQuery {
        case_sensitive: true,
        ..SearchQuery::new("ÉTÉ")
    }));
    assert_eq!(found(&e), [(0, 7, 12)]);

    e.set_search(Some(SearchQuery::new("été")));
    assert!(e.find_from_caret());
    assert_eq!(e.current_match(), Some(0));
    assert!(e.execute(Command::FindPrevious));
    assert_eq!(e.current_match(), Some(4));
    assert!(e.execute(Command::FindNext));
    assert_eq!(e.current_match(), Some(0));
    e.set_search(Some(SearchQuery::new("absent")));
    assert!(!e.find_next());
    e.set_search(Some(SearchQuery::new("")));
    assert!(e.search().is_none());
}

#[test]
fn matches_follow_edits() {
    let mut e = engine("ab x\nab\nx ab ab");
    let check = |e: &mut EditorEngine| {
        let kept = found(e);
        let q = e.search().cloned();
        e.set_search(q);
        assert_eq!(kept, found(e));
    };
    e.set_search(Some(SearchQuery::new("ab")));
    carets(&mut e, &[(1, 1)]);
    e.insert_text("\nab\n");
    check(&mut e);
    e.execute(Command::Backspace);
    check(&mut e);
    carets(&mut e, &[(0, 0), (2, 1)]);
    e.insert_text("ab");
    check(&mut e);
    e.execute(Command::Undo);
    check(&mut e);
    e.execute(Command::Redo);
    check(&mut e);
    e.set_text("ab");
    check(&mut e);
}

#[test]
fn replace_one_then_all() {
    let mut e = engine("un un un\nun");
    e.set_search(Some(SearchQuery::new("un")));
    // Rien n'est sélectionné : la première fois ne fait que trouver.
    assert!(e.replace_match("deux"));
    assert_eq!(e.text(), "un un un\nun");
    assert!(e.replace_match("un deux"));
    assert_eq!(e.text(), "un deux un un\nun");
    assert_eq!(e.selection().range(), Range::new(p(0, 8), p(0, 10)));
    assert_eq!(e.replace_matches("1"), 4);
    assert_eq!(e.text(), "1 deux 1 1\n1");
    e.execute(Command::Undo);
    assert_eq!(e.text(), "un deux un un\nun");
}

const NESTED: &str =
    "fn a() {\n    if x {\n        y();\n    }\n\n    z();\n}\nfn b() {\n    w();\n}\n";

#[test]
fn folded_blocks_hide_lines() {
    let mut e = engine(NESTED);
    carets(&mut e, &[(2, 9)]);
    e.execute(Command::Fold);
    assert_eq!((e.folded_lines(), heads(&e)), (vec![1], vec![(1, 10)]));
    // De nouveau : le bloc autour.
    e.execute(Command::Fold);
    assert_eq!((e.folded_lines(), heads(&e)), (vec![0, 1], vec![(0, 8)]));
    let numbers: Vec<String> = texts(&mut e)
        .into_iter()
        .map(|t| t.2)
        .filter(|t| t.parse::<usize>().is_ok())
        .collect();
    assert_eq!(numbers, ["1", "7", "8", "9", "10", "11"]);
    // Le point sous la première ligne est bien la ligne 7.
    let (x, y) = e.point_at(p(6, 0));
    assert_eq!((y, e.position_at(x, y)), (20.0, p(6, 0)));

    // Les flèches traversent le bloc, dans les deux sens.
    go(&mut e, Motion::Down);
    assert_eq!(heads(&e), [(6, 1)]);
    go(&mut e, Motion::Up);
    assert_eq!(heads(&e), [(0, 8)]);
    go(&mut e, Motion::Right);
    assert_eq!(heads(&e), [(6, 0)]);
    go(&mut e, Motion::Left);
    assert_eq!(heads(&e), [(0, 8)]);

    // Aller dans le bloc le déplie.
    e.go_to(p(2, 0));
    assert_eq!(e.folded_lines(), Vec::<usize>::new());
    e.execute(Command::FoldAll);
    assert_eq!(e.folded_lines(), [0, 1, 7]);
    e.set_search(Some(SearchQuery::new("w()")));
    e.find_next();
    assert_eq!(e.folded_lines(), [0, 1]);
    e.execute(Command::UnfoldAll);
    assert_eq!(e.visible_lines(), 0..10);
}

#[test]
fn folds_follow_or_open_with_edits() {
    let mut e = engine(NESTED);
    e.fold(7);
    // Avant le bloc : il se décale.
    carets(&mut e, &[(0, 0)]);
    e.insert_text("// a\n// b\n");
    assert_eq!(e.folded_lines(), [9]);
    e.execute(Command::Undo);
    assert_eq!(e.folded_lines(), [7]);
    // Taper dans l'en-tête le laisse plié ; y effacer la fin de ligne l'ouvre.
    carets(&mut e, &[(7, 8)]);
    e.insert_text(" ");
    assert_eq!(e.folded_lines(), [7]);
    e.execute(Command::Delete);
    assert!(e.folded_lines().is_empty());
    assert!(e.text().contains("fn b() {     w();"));
    // Tout sélectionner ne déplie rien, copier prend le texte caché.
    let mut e = engine(NESTED);
    e.execute(Command::FoldAll);
    e.execute(Command::SelectAll);
    assert_eq!(e.folded_lines(), [0, 1, 7]);
    assert_eq!(e.copy().text(), NESTED);
}

#[test]
fn fold_marker_answers_the_mouse() {
    let mut e = engine(NESTED);
    let x = (e.gutter_width() - 5.0) as f32;
    e.pointer(&mouse(PointerPhase::Down, x, 30.0, 1, false));
    assert_eq!(e.folded_lines(), [1]);
    // Le « … » après « if x { » déplie.
    let (end, y) = e.point_at(p(1, 10));
    e.pointer(&mouse(
        PointerPhase::Down,
        end as f32 + 15.0,
        y as f32 + 5.0,
        1,
        false,
    ));
    assert!(e.folded_lines().is_empty());
    // Triple clic sur un en-tête replié : tout le bloc.
    e.fold(1);
    e.pointer(&mouse(
        PointerPhase::Down,
        end as f32 - 20.0,
        y as f32 + 5.0,
        3,
        false,
    ));
    assert_eq!(e.selection().range(), Range::new(p(1, 0), p(3, 0)));
    assert_eq!(e.folded_lines(), [1]);
}

/// Modifications au hasard : les blocs repliés restent dans le texte, et
/// lignes et rangées se correspondent.
#[test]
fn folds_survive_random_edits() {
    let mut e = engine(&NESTED.repeat(3));
    let mut seed = 7u32;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) as usize % n
    };
    for _ in 0..3000 {
        let lines = e.buffer().line_count();
        match next(9) {
            0 => e.fold(next(lines)),
            1 => e.unfold(next(lines)),
            2 => carets(&mut e, &[(next(lines), next(12)), (next(lines), next(12))]),
            3 => e.insert_text("    q\n"),
            4 => drop(e.execute(Command::Delete)),
            5 => drop(e.execute(Command::Undo)),
            6 => drop(e.execute(Command::MoveLinesDown)),
            7 => go(
                &mut e,
                [Motion::Down, Motion::Up, Motion::Right, Motion::Left][next(4)],
            ),
            _ => drop(e.execute(Command::Redo)),
        }
        e.render();
        let last = e.buffer().line_count() - 1;
        assert!(
            e.folded_lines().iter().all(|l| *l < last),
            "{:?} / {last}",
            e.folded_lines()
        );
        for s in e.selections().to_vec() {
            let (x, y) = e.point_at(s.head);
            assert_eq!(e.position_at(x, y).line, s.head.line);
        }
    }
}

/// Vue de 20 colonnes utiles : marge de 6, ascenseur d'un peu plus d'une.
fn wrapped(text: &str) -> EditorEngine {
    let mut e = engine(text);
    e.set_options(EditorOptions {
        soft_wrap: true,
        ..Default::default()
    });
    e.set_viewport(272.0, 200.0);
    e
}

#[test]
fn soft_wrap_breaks_long_lines_without_touching_the_text() {
    let text = "    un deux trois quatre cinq\nfin";
    let mut e = wrapped(text);
    let left = e.gutter_width() as f32;
    assert_eq!(left, 60.0);
    let drawn = texts(&mut e);
    let has = |x: f32, y: f32, t: &str| {
        assert!(drawn.contains(&(x, y, t.to_string())), "{t} : {drawn:?}")
    };
    has(left + 40.0, 0.0, "un deux trois");
    // Suite au même retrait ; un seul numéro par ligne.
    has(left + 40.0, 20.0, "quatre cinq");
    has(left, 40.0, "fin");
    assert_eq!(drawn.iter().filter(|t| t.0 < left).count(), 2);
    assert_eq!(e.text(), text);
    // Pas de défilement horizontal.
    e.scroll_by(500.0, 0.0);
    assert_eq!(e.scroll(), (0.0, 0.0));
}

#[test]
fn soft_wrap_moves_by_displayed_row() {
    let mut e = wrapped("aaaa bbbb cccc dddd eeee ffff\nfin");
    carets(&mut e, &[(0, 2)]);
    go(&mut e, Motion::Down);
    assert_eq!(heads(&e), [(0, 22)]);
    go(&mut e, Motion::LineStart);
    assert_eq!(heads(&e), [(0, 20)]);
    go(&mut e, Motion::LineStart);
    assert_eq!(heads(&e), [(0, 0)]);
    // Fin de rangée, avant l'espace ; puis fin de ligne.
    go(&mut e, Motion::LineEnd);
    assert_eq!(heads(&e), [(0, 19)]);
    go(&mut e, Motion::LineEnd);
    assert_eq!(heads(&e), [(0, 29)]);
    go(&mut e, Motion::Down);
    assert_eq!(heads(&e), [(1, 3)]);
    go(&mut e, Motion::Up);
    go(&mut e, Motion::Up);
    assert_eq!(heads(&e), [(0, 9)]);
    e.execute(Command::AddCaretBelow);
    assert_eq!(heads(&e), [(0, 9), (0, 29)]);
}

#[test]
fn soft_wrap_follows_edits_folds_and_width() {
    let mut e = wrapped("aaaa bbbb cccc dddd\nfn f() {\n    x\n}");
    assert_eq!(e.point_at(p(1, 0)).1, 20.0);
    carets(&mut e, &[(0, 19)]);
    e.insert_text(" eeee");
    assert_eq!(e.point_at(p(1, 0)).1, 40.0);
    e.fold(1);
    assert_eq!(e.point_at(p(3, 0)).1, 60.0);
    e.execute(Command::Undo);
    assert_eq!(e.point_at(p(3, 0)).1, 40.0);
    e.set_viewport(172.0, 200.0);
    assert_eq!(e.point_at(p(1, 0)).1, 40.0);
    e.set_options(EditorOptions::default());
    assert_eq!(e.point_at(p(1, 0)).1, 20.0);
}

#[test]
fn soft_wrap_draws_a_range_on_each_row_it_covers() {
    let mut e = wrapped("aaaa bbbb cccc dddd eeee ffff");
    e.set_selections(vec![Selection::new(p(0, 15), p(0, 24))]);
    let accent = e.theme().selection;
    let boxes = |e: &mut EditorEngine| -> Vec<(f32, f32, f32)> {
        let pick = |o| {
            if let DrawOp::Rect {
                x, y, width, color, ..
            } = o
            {
                (color == accent).then_some((x, y, width))
            } else {
                None
            }
        };
        e.render().ops.into_iter().filter_map(pick).collect()
    };
    assert_eq!(boxes(&mut e), [(210.0, 0.0, 50.0), (60.0, 20.0, 40.0)]);
    // Finir à la coupure n'entame pas la rangée suivante.
    e.set_selections(vec![Selection::new(p(0, 15), p(0, 20))]);
    assert_eq!(boxes(&mut e), [(210.0, 0.0, 50.0)]);
}

#[test]
fn soft_wrap_keeps_the_first_visible_line_when_resized() {
    let text: String = (0..500)
        .map(|i| format!("ligne {i} assez longue pour être coupée\n"))
        .collect();
    let mut e = wrapped(&text);
    e.scroll_by(0.0, 6000.0);
    let line = e.visible_lines().start;
    for width in [172.0, 900.0, 272.0] {
        e.set_viewport(width, 200.0);
        assert_eq!(e.visible_lines().start, line, "largeur {width}");
    }
}

/// Modifications au hasard : les rangées restent celles d'un éditeur neuf,
/// et chaque position se retrouve à partir de son point.
#[test]
fn soft_wrap_stays_consistent_under_random_edits() {
    let mut seed = 7u64;
    let mut random = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let pieces = [
        "mot ",
        "\n",
        "un_identifiant_vraiment_trop_long",
        "日本語",
        "\t",
        "    ",
        "a, b; ",
        "{\n    x\n}\n",
        "👩‍👩‍👧",
    ];
    let mut e = wrapped("");
    e.set_viewport(272.0, 4000.0);
    for step in 0..400 {
        let line = random(e.buffer().line_count());
        let column = random(e.buffer().line(line).len() + 1);
        let start = e.buffer().clamp(p(line, column));
        let end = if random(3) == 0 {
            e.buffer().clamp(p(line + random(3), random(20)))
        } else {
            start
        };
        match random(12) {
            0 => {
                e.execute(Command::Undo);
            }
            1 => e.fold(line),
            2 => e.unfold_all(),
            _ => e.replace(Range::new(start, end), pieces[random(pieces.len())]),
        }
        let mut fresh = wrapped(&e.text());
        fresh.set_viewport(272.0, 4000.0);
        for l in e.folded_lines() {
            fresh.fold(l);
        }
        if e.folded_lines() != fresh.folded_lines() {
            continue;
        }
        let mut column = 0;
        for l in 0..e.buffer().line_count() {
            let text = e.buffer().line(l).to_string();
            while column <= text.len() {
                let at = e.point_at(p(l, column));
                assert_eq!(
                    at,
                    fresh.point_at(p(l, column)),
                    "étape {step}, ({l}, {column})"
                );
                let back = e.position_at(at.0, at.1 + 1.0);
                assert_eq!(e.point_at(back), at, "étape {step}, ({l}, {column})");
                if column == text.len() {
                    break;
                }
                column = layout::next(&text, column);
            }
            column = 0;
        }
        e.render();
    }
}
