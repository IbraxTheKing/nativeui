//! Commandes d'édition et leurs raccourcis.

use nativeui_platform::{Key, KeyEvent, Modifiers, Shortcut};

/// Déplacement du curseur.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordLeft,
    WordRight,
    /// Premier caractère non blanc, puis début réel de la ligne.
    LineStart,
    LineEnd,
    PageUp,
    PageDown,
    DocumentStart,
    DocumentEnd,
}

/// Commande de l'éditeur. `Copy`, `Cut` et `Paste` passent par le
/// presse-papiers du système : c'est la vue qui les traite
/// ([`EditorEngine::copy`](crate::EditorEngine::copy), `cut`, `paste`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Command {
    Move { motion: Motion, extend: bool },
    Backspace,
    Delete,
    DeleteWordLeft,
    DeleteWordRight,
    Newline,
    Indent,
    Outdent,
    SelectAll,
    /// Sélectionne le mot, puis ajoute l'occurrence suivante.
    SelectNextOccurrence,
    AddCaretAbove,
    AddCaretBelow,
    /// Revient à un seul curseur, puis abandonne la sélection.
    SingleCaret,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    DuplicateLines,
    DeleteLines,
    MoveLinesUp,
    MoveLinesDown,
    ToggleLineComment,
    /// Ouvre la recherche : traitée par la vue, l'application la dessine.
    Find,
    /// Occurrence suivante ou précédente de la recherche en cours.
    FindNext,
    FindPrevious,
    /// Replie le bloc du curseur, ou celui qui l'entoure.
    Fold,
    Unfold,
    FoldAll,
    UnfoldAll,
}

/// Conventions clavier. Une donnée, pas une dépendance à l'OS : la vue la
/// choisit d'après `Capabilities::platform`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum KeyProfile {
    /// Windows, Linux : mots avec Ctrl, document avec Ctrl+Origine.
    #[default]
    Pc,
    /// macOS : mots avec ⌥, lignes et document avec ⌘ et les flèches.
    Mac,
}

impl Command {
    /// Commande associée à une touche, `None` si l'éditeur ne la traite pas.
    pub fn from_key(event: KeyEvent, profile: KeyProfile) -> Option<Command> {
        use Command::*;
        use Motion::*;
        let Modifiers { primary, shift, alt } = event.modifiers;
        let mac = profile == KeyProfile::Mac;
        // Modificateur « mot » et modificateur « ligne ou document ».
        let word = if mac { alt && !primary } else { primary && !alt };
        let go = |motion| Some(Move { motion, extend: shift });
        match (event.key, primary, alt) {
            (Key::Up, true, true) => Some(AddCaretAbove),
            (Key::Down, true, true) => Some(AddCaretBelow),
            (Key::Up, false, true) => Some(MoveLinesUp),
            (Key::Down, false, true) => Some(MoveLinesDown),
            (Key::Left, ..) if word => go(WordLeft),
            (Key::Right, ..) if word => go(WordRight),
            (Key::Left, true, false) => go(LineStart),
            (Key::Right, true, false) => go(LineEnd),
            (Key::Up, true, false) if mac => go(DocumentStart),
            (Key::Down, true, false) if mac => go(DocumentEnd),
            (Key::Home, true, false) => go(DocumentStart),
            (Key::End, true, false) => go(DocumentEnd),
            (Key::Backspace, ..) if word => Some(DeleteWordLeft),
            (Key::Delete, ..) if word => Some(DeleteWordRight),
            (Key::Left, false, false) => go(Left),
            (Key::Right, false, false) => go(Right),
            (Key::Up, false, false) => go(Up),
            (Key::Down, false, false) => go(Down),
            (Key::Home, false, false) => go(LineStart),
            (Key::End, false, false) => go(LineEnd),
            (Key::PageUp, false, false) => go(PageUp),
            (Key::PageDown, false, false) => go(PageDown),
            (Key::Backspace, false, false) => Some(Backspace),
            (Key::Delete, false, false) => Some(Delete),
            (Key::Enter, false, false) => Some(Newline),
            (Key::Tab, false, false) => Some(if shift { Outdent } else { Indent }),
            (Key::Escape, false, false) => Some(SingleCaret),
            (Key::F(3), false, false) => Some(if shift { FindPrevious } else { FindNext }),
            (Key::Char(c), true, false) => match (c.to_ascii_lowercase(), shift) {
                ('a', false) => Some(SelectAll),
                ('c', false) => Some(Copy),
                ('x', false) => Some(Cut),
                ('v', false) => Some(Paste),
                ('z', false) => Some(Undo),
                ('z', true) => Some(Redo),
                ('y', false) if !mac => Some(Redo),
                ('d', false) => Some(SelectNextOccurrence),
                ('d', true) => Some(DuplicateLines),
                ('k', true) => Some(DeleteLines),
                ('f', false) => Some(Find),
                ('g', _) if mac => Some(if shift { FindPrevious } else { FindNext }),
                ('-', false) => Some(Fold),
                // « + » demande Maj sur plusieurs dispositions (QWERTY).
                ('=', false) | ('+', _) => Some(Unfold),
                // « / » demande Maj sur plusieurs dispositions (AZERTY).
                ('/', _) => Some(ToggleLineComment),
                _ => None,
            },
            _ => None,
        }
    }

    /// Raccourcis avec Ctrl/⌘ ou Alt que la surface doit garder quand elle a
    /// le focus (`Prop::CapturedShortcuts`) : ceux de [`Command::from_key`].
    pub fn captured_shortcuts(profile: KeyProfile) -> Vec<Shortcut> {
        let keys = [
            Key::Left, Key::Right, Key::Up, Key::Down, Key::Home, Key::End, Key::Backspace, Key::Delete,
            Key::Char('a'), Key::Char('c'), Key::Char('x'), Key::Char('v'), Key::Char('z'), Key::Char('y'),
            Key::Char('d'), Key::Char('k'), Key::Char('/'),
            Key::Char('f'), Key::Char('g'), Key::Char('-'), Key::Char('='), Key::Char('+'),
        ];
        let mut out = Vec::new();
        for key in keys {
            for bits in 0..8u8 {
                let (primary, shift, alt) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
                let event = KeyEvent { key, modifiers: Modifiers { primary, shift, alt } };
                if (primary || alt) && Command::from_key(event, profile).is_some() {
                    out.push(Shortcut { primary, shift, alt, key });
                }
            }
        }
        out
    }
}
