//! État complet d'un éditeur : texte, sélections, annulation, composition
//! IME, défilement, souris. Aucune dépendance à un toolkit.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use nativeui_platform::{CanvasMetrics, MouseButton, PointerEvent, PointerPhase, Preedit};

use crate::buffer::{advance, Change, Position, Range, TextBuffer};
use crate::command::{Command, Motion};
use crate::fold::Folds;
use crate::layout;
use crate::search::{Search, SearchQuery};
use crate::selection::{Selection, Selections};
use crate::syntax::{Highlighter, LineState, StateCache, Token};
use crate::theme::EditorTheme;
use crate::wrap::{Segment, Wraps};

/// Gravité d'un diagnostic, de la plus à la moins importante.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Severity {
    /// Erreur.
    Error,
    /// Avertissement.
    Warning,
    /// Information.
    Info,
    /// Conseil.
    Hint,
}

/// Problème souligné dans le texte, avec un repère dans la marge. Sa
/// position suit les modifications.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagnostic {
    /// Texte à souligner.
    pub range: Range,
    /// Gravité.
    pub severity: Severity,
    /// Explication.
    pub message: String,
}

/// Texte affiché après la fin d'une ligne, sans en faire partie (type
/// déduit, auteur, valeur au débogage…). Suit sa ligne.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Annotation {
    /// Ligne, à partir de 0.
    pub line: usize,
    /// Texte.
    pub text: String,
}

/// Réglages d'édition et d'affichage.
#[derive(Clone, PartialEq, Debug)]
pub struct EditorOptions {
    /// Largeur d'une tabulation et d'un niveau de retrait, en colonnes.
    pub tab_width: usize,
    /// Retrait avec des espaces plutôt qu'avec des tabulations.
    pub insert_spaces: bool,
    /// Garde le retrait à la ligne suivante.
    pub auto_indent: bool,
    /// Affiche les numéros de ligne.
    pub line_numbers: bool,
    /// Colore la ligne du curseur.
    pub highlight_current_line: bool,
    /// Montre la parenthèse associée.
    pub match_brackets: bool,
    /// Interdit les modifications.
    pub read_only: bool,
    /// Repères de repli dans la marge.
    pub folding: bool,
    /// Retour à la ligne automatique à la largeur de la vue. Le texte n'est
    /// pas modifié ; il n'y a plus de défilement horizontal.
    pub soft_wrap: bool,
    /// Préfixe de [`Command::ToggleLineComment`] (`//`, `#`).
    pub line_comment: Option<String>,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            tab_width: 4,
            insert_spaces: true,
            auto_indent: true,
            line_numbers: true,
            highlight_current_line: true,
            match_brackets: true,
            read_only: false,
            folding: true,
            soft_wrap: false,
            line_comment: None,
        }
    }
}

/// Texte copié : un morceau par sélection, dans l'ordre du texte.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CopiedText {
    /// Un texte par curseur.
    pub parts: Vec<String>,
}

impl CopiedText {
    /// Contenu à placer dans le presse-papiers.
    pub fn text(&self) -> String {
        self.parts.join("\n")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EditKind {
    Typing,
    Deleting,
    Other,
}

#[derive(Clone, Debug)]
struct Transaction {
    id: u64,
    kind: EditKind,
    changes: Vec<Change>,
    before: Selections,
    after: Selections,
}

/// Remplacement voulu : intervalle, texte, puis octet du texte inséré où se
/// place le curseur.
struct Edit {
    range: Range,
    text: String,
    caret: usize,
}

impl Edit {
    fn new(range: Range, text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            range,
            caret: text.len(),
            text,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Granularity {
    Character,
    Word,
    Line,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag {
    /// Sélection à partir de `origin`.
    Select {
        granularity: Granularity,
        origin: Range,
    },
    /// Sélection en colonnes (Alt) : rangée et colonne de départ, à l'écran.
    Column { row: usize, column: usize },
    /// Ascenseur : écart entre le pointeur et le haut du curseur.
    Scrollbar { grab: f64 },
}

/// Largeur minimale du retour à la ligne, en colonnes.
const MIN_WRAP: f64 = 10.0;

/// Rangée affichée : une ligne, ou une partie de ligne coupée.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row {
    pub line: usize,
    pub y: f64,
    pub part: Segment,
}

impl Row {
    /// Octets de `range` présents sur cette rangée. À une coupure, une
    /// position appartient à la rangée qui suit. Un intervalle vide reste
    /// présent là où est son curseur.
    pub fn clip(&self, range: Range) -> Option<(usize, usize)> {
        let part = &self.part;
        let start = if range.start.line < self.line {
            0
        } else {
            range.start.column
        };
        let end = if range.end.line > self.line {
            part.end
        } else {
            range.end.column
        };
        if range.start.line > self.line || range.end.line < self.line {
            return None;
        }
        let (a, b) = (start.max(part.start), end.min(part.end));
        let here = a < b
            || (a == b && start == end && (a < part.end || part.last))
            || (a == b && part.last && range.end.line > self.line);
        here.then_some((a, b))
    }
}

pub(crate) const SCROLLBAR_WIDTH: f64 = 12.0;

/// Moteur d'édition. Voir le [module](crate).
pub struct EditorEngine {
    pub(crate) buffer: TextBuffer,
    pub(crate) selections: Selections,
    undo: Vec<Transaction>,
    redo: Vec<Transaction>,
    next_id: u64,
    saved_id: u64,
    /// La prochaine frappe peut rejoindre la dernière transaction.
    coalesce: bool,
    revision: u64,
    pub(crate) options: EditorOptions,
    pub(crate) theme: EditorTheme,
    highlighter: Option<Box<dyn Highlighter>>,
    states: StateCache,
    /// Jetons des lignes affichées récemment.
    tokens: HashMap<usize, (LineState, Rc<[Token]>)>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) annotations: BTreeMap<usize, String>,
    pub(crate) search: Search,
    pub(crate) folds: Folds,
    wraps: Wraps,
    pub(crate) preedit: Preedit,
    pub(crate) scroll: (f64, f64),
    pub(crate) viewport: (f64, f64),
    pub(crate) metrics: CanvasMetrics,
    pub(crate) focused: bool,
    drag: Option<Drag>,
}

impl EditorEngine {
    /// Moteur et son document.
    pub fn new(text: &str) -> Self {
        Self {
            buffer: TextBuffer::new(text),
            selections: Selections::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            next_id: 1,
            saved_id: 0,
            coalesce: false,
            revision: 0,
            options: EditorOptions::default(),
            theme: EditorTheme::light(nativeui_platform::CanvasAppearance::default().accent),
            highlighter: None,
            states: StateCache::default(),
            tokens: HashMap::new(),
            diagnostics: Vec::new(),
            annotations: BTreeMap::new(),
            search: Search::default(),
            folds: Folds::default(),
            wraps: Wraps::default(),
            preedit: Preedit::default(),
            scroll: (0.0, 0.0),
            viewport: (0.0, 0.0),
            metrics: CanvasMetrics {
                char_width: 8.0,
                line_height: 18.0,
                ascent: 14.0,
            },
            focused: false,
            drag: None,
        }
    }

    // ── Texte ──────────────────────────────────────────────────

    /// Document.
    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }

    /// Texte complet.
    pub fn text(&self) -> String {
        self.buffer.to_text()
    }

    /// Remplace tout le document (ouverture d'un fichier) : l'historique, les
    /// diagnostics, les annotations et le défilement repartent de zéro.
    pub fn set_text(&mut self, text: &str) {
        self.buffer = TextBuffer::new(text);
        self.selections = Selections::default();
        self.undo.clear();
        self.redo.clear();
        self.saved_id = 0;
        self.coalesce = false;
        self.states.reset();
        self.tokens.clear();
        self.diagnostics.clear();
        self.annotations.clear();
        self.folds.clear();
        self.wraps.measure_all(&self.buffer);
        self.search.scan_all(&self.buffer);
        self.preedit = Preedit::default();
        self.scroll = (0.0, 0.0);
        self.refresh_rows();
        self.drag = None;
        self.revision += 1;
    }

    /// Augmente à chaque modification du texte.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Le texte diffère-t-il de la dernière version enregistrée ?
    /// Annuler jusqu'à l'enregistrement rend de nouveau `false`.
    pub fn is_modified(&self) -> bool {
        self.undo.last().map_or(0, |t| t.id) != self.saved_id
    }

    /// À appeler quand le document vient d'être enregistré.
    pub fn mark_saved(&mut self) {
        self.saved_id = self.undo.last().map_or(0, |t| t.id);
        self.coalesce = false;
    }

    /// Remplace un intervalle (correction rapide, renommage…), annulable ;
    /// les curseurs suivent le texte.
    pub fn replace(&mut self, range: Range, text: &str) {
        self.replace_all(vec![(range, text.to_string())]);
    }

    /// Plusieurs remplacements en une seule étape d'annulation. Les
    /// intervalles sont donnés dans le texte actuel ; ceux qui se recouvrent
    /// sont rognés.
    pub fn replace_all(&mut self, edits: Vec<(Range, String)>) {
        let edits = edits
            .into_iter()
            .map(|(r, t)| Edit::new(self.buffer.clamp_range(r), t))
            .collect();
        self.edit_mapped(edits);
    }

    // ── Réglages ───────────────────────────────────────────────

    /// Réglages.
    pub fn options(&self) -> &EditorOptions {
        &self.options
    }

    /// Change les réglages.
    pub fn set_options(&mut self, options: EditorOptions) {
        self.options = options;
        self.refresh_rows();
    }

    /// Couleurs.
    pub fn theme(&self) -> &EditorTheme {
        &self.theme
    }

    /// Change les couleurs.
    pub fn set_theme(&mut self, theme: EditorTheme) {
        self.theme = theme;
    }

    /// Change la coloration du langage.
    pub fn set_highlighter(&mut self, h: Option<Box<dyn Highlighter>>) {
        self.highlighter = h;
        self.states.reset();
        self.tokens.clear();
    }

    /// Problèmes soulignés.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Remplace les problèmes soulignés.
    pub fn set_diagnostics(&mut self, mut list: Vec<Diagnostic>) {
        for d in &mut list {
            d.range = self.buffer.clamp_range(d.range);
        }
        list.sort_by_key(|d| d.range.start);
        self.diagnostics = list;
    }

    /// Diagnostics au point donné (infobulle).
    pub fn diagnostics_at(&self, x: f64, y: f64) -> Vec<&Diagnostic> {
        let p = self.position_at(x, y);
        self.diagnostics
            .iter()
            .filter(|d| d.range.contains(p) || (d.range.is_empty() && d.range.start == p))
            .collect()
    }

    /// Une annotation par ligne au plus : la dernière donnée l'emporte.
    pub fn set_annotations(&mut self, list: Vec<Annotation>) {
        self.annotations = list.into_iter().map(|a| (a.line, a.text)).collect();
    }

    // ── Sélections ─────────────────────────────────────────────

    /// Sélections, une par curseur.
    pub fn selections(&self) -> &[Selection] {
        self.selections.all()
    }

    /// Sélection principale.
    pub fn selection(&self) -> Selection {
        self.selections.primary()
    }

    /// Remplace les sélections ; la dernière de la liste est la principale.
    /// Une liste vide laisse un curseur au début du texte.
    pub fn set_selections(&mut self, list: Vec<Selection>) {
        let list: Vec<_> = list
            .iter()
            .map(|s| Selection::new(self.buffer.clamp(s.anchor), self.buffer.clamp(s.head)))
            .collect();
        let last = list.len().saturating_sub(1);
        self.select(Selections::new(list, last));
    }

    fn select(&mut self, s: Selections) {
        self.selections = s;
        self.coalesce = false;
        // Un curseur n'est jamais dans un bloc replié.
        let mut revealed = false;
        for s in self.selections.all() {
            revealed |= self.folds.reveal(s.head.line);
        }
        if revealed {
            self.refresh_rows();
        }
    }

    // ── Commandes ──────────────────────────────────────────────

    /// Exécute une commande. Renvoie faux si elle ne s'applique pas ici :
    /// presse-papiers (traité par la vue) ou modification en lecture seule.
    pub fn execute(&mut self, command: Command) -> bool {
        use Command::*;
        let navigates = matches!(
            command,
            Move { .. }
                | SelectAll
                | SelectNextOccurrence
                | AddCaretAbove
                | AddCaretBelow
                | SingleCaret
                | FindNext
                | FindPrevious
                | Fold
                | Unfold
                | FoldAll
                | UnfoldAll
        );
        if matches!(command, Copy | Cut | Paste | Find) || (self.options.read_only && !navigates) {
            return false;
        }
        match command {
            Move { motion, extend } => {
                let s = self.selections.map(|s| self.moved(s, motion, extend));
                self.select(s);
            }
            SelectAll => {
                let s = Selection::new(Position::default(), self.buffer.end());
                // Les blocs restent repliés.
                self.selections = Selections::single(s);
                self.coalesce = false;
                // La vue ne bouge pas : tout est sélectionné.
                return true;
            }
            SelectNextOccurrence => self.select_next_occurrence(),
            AddCaretAbove => self.add_caret(Motion::Up),
            AddCaretBelow => self.add_caret(Motion::Down),
            SingleCaret => {
                let p = self.selections.primary();
                let one = self.selections.len() == 1;
                self.select(Selections::single(if one {
                    Selection::caret(p.head)
                } else {
                    p
                }));
            }
            Backspace => self.delete_with(|e, p| e.backspace_target(p)),
            Delete => self.delete_with(|e, p| e.step(p, Motion::Right)),
            DeleteWordLeft => self.delete_with(|e, p| e.step(p, Motion::WordLeft)),
            DeleteWordRight => self.delete_with(|e, p| e.step(p, Motion::WordRight)),
            Newline => self.newline(),
            Indent => self.indent(),
            Outdent => self.outdent(),
            Undo => self.undo(),
            Redo => self.redo(),
            DuplicateLines => self.duplicate_lines(),
            DeleteLines => self.delete_lines(),
            MoveLinesUp => self.move_lines(true),
            MoveLinesDown => self.move_lines(false),
            ToggleLineComment => self.toggle_comment(),
            FindNext => return self.find_next(),
            FindPrevious => return self.find_previous(),
            Fold => self.fold(self.selections.primary().head.line),
            Unfold => self.unfold(self.selections.primary().head.line),
            FoldAll => self.fold_all(),
            UnfoldAll => self.unfold_all(),
            Copy | Cut | Paste | Find => unreachable!("filtrées plus haut"),
        }
        self.reveal_caret();
        true
    }

    /// Texte tapé ou validé par la méthode de saisie, à chaque curseur.
    pub fn insert_text(&mut self, text: &str) {
        if self.options.read_only || text.is_empty() {
            return;
        }
        self.preedit = Preedit::default();
        // Un pas d'annulation par mot : on coupe quand un mot commence.
        let after_space = self
            .undo
            .last()
            .and_then(|t| t.changes.last())
            .is_some_and(|c| c.inserted.ends_with(char::is_whitespace));
        if after_space && !text.starts_with(char::is_whitespace) {
            self.coalesce = false;
        }
        let edits = self
            .selections
            .all()
            .iter()
            .map(|s| Edit::new(s.range(), text))
            .collect();
        self.edit_at_carets(EditKind::Typing, edits);
        self.reveal_caret();
    }

    /// Composition IME en cours, dessinée au curseur principal sans toucher
    /// au texte. Vide : terminée.
    pub fn set_preedit(&mut self, preedit: Preedit) {
        if !self.options.read_only {
            self.preedit = preedit;
        }
    }

    /// Texte des sélections ; sans sélection, la ligne entière du curseur.
    pub fn copy(&self) -> CopiedText {
        let mut parts: Vec<String> = self
            .selections
            .all()
            .iter()
            .filter(|s| !s.is_empty())
            .map(|s| self.buffer.slice(s.range()))
            .collect();
        if parts.is_empty() {
            parts = self
                .touched_lines()
                .into_iter()
                .map(|l| format!("{}\n", self.buffer.line(l)))
                .collect();
        }
        CopiedText { parts }
    }

    /// Comme [`copy`](Self::copy), puis retire le texte copié.
    pub fn cut(&mut self) -> CopiedText {
        let copied = self.copy();
        if self.options.read_only {
            return copied;
        }
        if self.selections.all().iter().all(Selection::is_empty) {
            self.delete_lines();
        } else {
            let edits = self
                .selections
                .all()
                .iter()
                .map(|s| Edit::new(s.range(), ""))
                .collect();
            self.edit_at_carets(EditKind::Other, edits);
        }
        self.reveal_caret();
        copied
    }

    /// Colle `text`. S'il a autant de lignes que l'éditeur a de curseurs,
    /// chacun reçoit la sienne.
    pub fn paste(&mut self, text: &str) {
        if self.options.read_only || text.is_empty() {
            return;
        }
        let text = text.replace("\r\n", "\n");
        let lines: Vec<&str> = text
            .strip_suffix('\n')
            .unwrap_or(&text)
            .split('\n')
            .collect();
        let spread = self.selections.len() > 1 && lines.len() == self.selections.len();
        let edits = self
            .selections
            .all()
            .iter()
            .enumerate()
            .map(|(i, s)| Edit::new(s.range(), if spread { lines[i] } else { &text }))
            .collect();
        self.edit_at_carets(EditKind::Other, edits);
        self.reveal_caret();
    }

    // ── Application des modifications ──────────────────────────

    /// Applique des remplacements triés et renvoie les curseurs voulus.
    fn apply(&mut self, mut edits: Vec<Edit>) -> (Vec<Change>, Vec<Position>) {
        edits.sort_by_key(|e| e.range.start);
        let mut changes = Vec::with_capacity(edits.len());
        let mut carets = Vec::with_capacity(edits.len());
        // Fin de l'édition précédente, avant et après toutes les éditions.
        let mut old = Position::default();
        let mut new = Position::default();
        for e in edits {
            let start = e.range.start.max(old);
            let end = e.range.end.max(start);
            let range = Range {
                start: crate::buffer::shift(start, old, new),
                end: crate::buffer::shift(end, old, new),
            };
            let c = self.buffer.replace(range, &e.text);
            self.changed(&c);
            carets.push(advance(c.start, &e.text[..e.caret]));
            (old, new) = (end, c.new_end());
            changes.push(c);
        }
        self.search.edited(&changes, &self.buffer);
        self.refresh_rows();
        (changes, carets)
    }

    /// Répercute un changement sur tout ce qui a une position.
    fn changed(&mut self, c: &Change) {
        self.states.edit(c);
        self.folds.edit(c);
        self.wraps.edit(c, &self.buffer);
        self.tokens.clear();
        for d in &mut self.diagnostics {
            d.range = Range::new(c.map(d.range.start), c.map(d.range.end));
        }
        let (old, new) = (c.old_end().line, c.new_end().line);
        if old != new && !self.annotations.is_empty() {
            // Texte retiré à partir d'un début de ligne : c'est la dernière
            // ligne touchée qui survit ; sinon, la première.
            let whole = c.start.column == 0;
            let gone = if whole {
                c.start.line..old
            } else {
                c.start.line + 1..old + 1
            };
            let moved = std::mem::take(&mut self.annotations);
            self.annotations = moved
                .into_iter()
                .filter(|(l, _)| !gone.contains(l))
                .map(|(l, t)| (if l >= gone.end { l - old + new } else { l }, t))
                .collect();
        }
        self.revision += 1;
    }

    /// Une édition par sélection ; chaque curseur finit après son texte.
    fn edit_at_carets(&mut self, kind: EditKind, edits: Vec<Edit>) {
        let before = self.selections.clone();
        let (changes, carets) = self.apply(edits);
        self.selections = Selections::new(
            carets.into_iter().map(Selection::caret).collect(),
            before.primary_index(),
        );
        self.record(kind, changes, before);
    }

    /// Éditions sans rapport direct avec les curseurs, qui suivent le texte.
    fn edit_mapped(&mut self, edits: Vec<Edit>) {
        if edits.is_empty() {
            return;
        }
        let before = self.selections.clone();
        let (changes, _) = self.apply(edits);
        let follow = |p: Position| changes.iter().fold(p, |p, c| c.map(p));
        self.selections = before.map(|s| Selection::new(follow(s.anchor), follow(s.head)));
        self.record(EditKind::Other, changes, before);
    }

    fn record(&mut self, kind: EditKind, mut changes: Vec<Change>, before: Selections) {
        changes.retain(|c| c.removed != c.inserted);
        if changes.is_empty() {
            return;
        }
        self.redo.clear();
        let after = self.selections.clone();
        let saved = self.saved_id;
        match self.undo.last_mut() {
            Some(t)
                if self.coalesce && kind != EditKind::Other && t.kind == kind && t.id != saved =>
            {
                t.changes.extend(changes);
                t.after = after;
            }
            _ => {
                self.undo.push(Transaction {
                    id: self.next_id,
                    kind,
                    changes,
                    before,
                    after,
                });
                self.next_id += 1;
            }
        }
        self.coalesce = true;
    }

    fn undo(&mut self) {
        let Some(t) = self.undo.pop() else { return };
        for c in t.changes.iter().rev() {
            self.replay(&c.inverse());
        }
        self.search.scan_all(&self.buffer);
        self.refresh_rows();
        self.select(t.before.clone());
        self.redo.push(t);
    }

    fn redo(&mut self) {
        let Some(t) = self.redo.pop() else { return };
        for c in &t.changes {
            self.replay(c);
        }
        self.search.scan_all(&self.buffer);
        self.refresh_rows();
        self.select(t.after.clone());
        self.undo.push(t);
    }

    fn replay(&mut self, c: &Change) {
        let c = self.buffer.replace(
            Range {
                start: c.start,
                end: c.old_end(),
            },
            &c.inserted,
        );
        self.changed(&c);
    }

    /// Y a-t-il une modification à annuler ?
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Y a-t-il une modification à rétablir ?
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    // ── Édition ────────────────────────────────────────────────

    fn delete_with(&mut self, target: impl Fn(&Self, Position) -> Position) {
        let edits = self
            .selections
            .all()
            .iter()
            .map(|s| {
                Edit::new(
                    if s.is_empty() {
                        Range::new(target(self, s.head), s.head)
                    } else {
                        s.range()
                    },
                    "",
                )
            })
            .collect();
        self.edit_at_carets(EditKind::Deleting, edits);
    }

    /// Dans le retrait en espaces, efface jusqu'au taquet précédent.
    fn backspace_target(&self, p: Position) -> Position {
        let before = &self.buffer.line(p.line)[..p.column];
        if self.options.insert_spaces && p.column > 0 && before.bytes().all(|b| b == b' ') {
            let tab = self.options.tab_width.max(1);
            return Position::new(p.line, (p.column - 1) / tab * tab);
        }
        self.step(p, Motion::Left)
    }

    fn indent_unit(&self) -> String {
        if self.options.insert_spaces {
            " ".repeat(self.options.tab_width.max(1))
        } else {
            "\t".into()
        }
    }

    fn newline(&mut self) {
        let unit = self.indent_unit();
        let edits = self
            .selections
            .all()
            .iter()
            .map(|s| {
                let r = s.range();
                if !self.options.auto_indent {
                    return Edit::new(r, "\n");
                }
                let before = &self.buffer.line(r.start.line)[..r.start.column];
                let after = &self.buffer.line(r.end.line)[r.end.column..];
                let blank = before.len() - before.trim_start_matches([' ', '\t']).len();
                let indent = &before[..blank];
                let closer = match before.trim_end().chars().next_back() {
                    Some('{') => '}',
                    Some('(') => ')',
                    Some('[') => ']',
                    _ => return Edit::new(r, format!("\n{indent}")),
                };
                let inner = format!("\n{indent}{unit}");
                let caret = inner.len();
                let text = if after.starts_with(closer) {
                    format!("{inner}\n{indent}")
                } else {
                    inner
                };
                Edit {
                    range: r,
                    text,
                    caret,
                }
            })
            .collect();
        self.edit_at_carets(EditKind::Other, edits);
    }

    /// Lignes touchées par une sélection. Une sélection de plusieurs lignes
    /// qui finit au début d'une ligne ne touche pas cette dernière.
    fn touched_lines(&self) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for s in self.selections.all() {
            let r = s.range();
            let last = if r.end.line > r.start.line && r.end.column == 0 {
                r.end.line - 1
            } else {
                r.end.line
            };
            let first = out.last().map_or(r.start.line, |l| r.start.line.max(l + 1));
            out.extend(first..=last);
        }
        out
    }

    /// Lignes touchées, en blocs contigus `(première, dernière)`.
    fn touched_blocks(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for l in self.touched_lines() {
            match out.last_mut() {
                Some(b) if b.1 + 1 == l => b.1 = l,
                _ => out.push((l, l)),
            }
        }
        out
    }

    fn indent(&mut self) {
        let unit = self.indent_unit();
        if self
            .selections
            .all()
            .iter()
            .all(|s| s.anchor.line == s.head.line)
        {
            let tab = self.options.tab_width.max(1);
            let edits = self
                .selections
                .all()
                .iter()
                .map(|s| {
                    let r = s.range();
                    let at =
                        layout::visual_column(self.buffer.line(r.start.line), r.start.column, tab);
                    Edit::new(
                        r,
                        if self.options.insert_spaces {
                            " ".repeat(tab - at % tab)
                        } else {
                            unit.clone()
                        },
                    )
                })
                .collect();
            self.edit_at_carets(EditKind::Other, edits);
            return;
        }
        let lines = self.touched_lines();
        let edits = lines
            .into_iter()
            .filter(|&l| !self.buffer.line(l).trim().is_empty())
            .map(|l| Edit::new(Range::empty(Position::new(l, 0)), unit.clone()))
            .collect();
        self.edit_mapped(edits);
    }

    fn outdent(&mut self) {
        let tab = self.options.tab_width.max(1);
        let edits = self
            .touched_lines()
            .into_iter()
            .filter_map(|l| {
                let line = self.buffer.line(l);
                let n = if line.starts_with('\t') {
                    1
                } else {
                    line.bytes().take(tab).take_while(|b| *b == b' ').count()
                };
                (n > 0).then(|| Edit::new(Range::new(Position::new(l, 0), Position::new(l, n)), ""))
            })
            .collect();
        self.edit_mapped(edits);
    }

    fn toggle_comment(&mut self) {
        let Some(mark) = self.options.line_comment.clone() else {
            return;
        };
        let blank = |s: &str| s.len() - s.trim_start().len();
        let lines: Vec<usize> = self
            .touched_lines()
            .into_iter()
            .filter(|&l| !self.buffer.line(l).trim().is_empty())
            .collect();
        let commented = lines
            .iter()
            .all(|&l| self.buffer.line(l).trim_start().starts_with(&mark));
        let column = lines
            .iter()
            .map(|&l| blank(self.buffer.line(l)))
            .min()
            .unwrap_or(0);
        let edits = lines
            .into_iter()
            .map(|l| {
                if !commented {
                    return Edit::new(Range::empty(Position::new(l, column)), format!("{mark} "));
                }
                let line = self.buffer.line(l);
                let start = blank(line);
                let mut end = start + mark.len();
                if line[end..].starts_with(' ') {
                    end += 1;
                }
                Edit::new(
                    Range::new(Position::new(l, start), Position::new(l, end)),
                    "",
                )
            })
            .collect();
        self.edit_mapped(edits);
    }

    fn duplicate_lines(&mut self) {
        let edits = self
            .touched_blocks()
            .into_iter()
            .map(|(a, b)| {
                let start = Position::new(a, 0);
                Edit::new(
                    Range::empty(start),
                    format!(
                        "{}\n",
                        self.buffer
                            .slice(Range::new(start, self.buffer.line_end(b)))
                    ),
                )
            })
            .collect();
        self.edit_mapped(edits);
    }

    fn delete_lines(&mut self) {
        let last = self.buffer.line_count() - 1;
        let edits = self
            .touched_blocks()
            .into_iter()
            .map(|(a, b)| {
                let r = if b < last {
                    Range::new(Position::new(a, 0), Position::new(b + 1, 0))
                } else if a > 0 {
                    Range::new(self.buffer.line_end(a - 1), self.buffer.line_end(b))
                } else {
                    Range::new(Position::default(), self.buffer.end())
                };
                Edit::new(r, "")
            })
            .collect();
        self.edit_at_carets(EditKind::Other, edits);
    }

    fn move_lines(&mut self, up: bool) {
        let last = self.buffer.line_count() - 1;
        let blocks: Vec<_> = self
            .touched_blocks()
            .into_iter()
            .filter(|&(a, b)| if up { a > 0 } else { b < last })
            .collect();
        if blocks.is_empty() {
            return;
        }
        let edits = blocks
            .iter()
            .map(|&(a, b)| {
                let block = self
                    .buffer
                    .slice(Range::new(Position::new(a, 0), self.buffer.line_end(b)));
                if up {
                    let r = Range::new(Position::new(a - 1, 0), self.buffer.line_end(b));
                    Edit::new(r, format!("{block}\n{}", self.buffer.line(a - 1)))
                } else {
                    let r = Range::new(Position::new(a, 0), self.buffer.line_end(b + 1));
                    Edit::new(r, format!("{}\n{block}", self.buffer.line(b + 1)))
                }
            })
            .collect();
        let before = self.selections.clone();
        let (changes, _) = self.apply(edits);
        let shifted = before.map(|s| {
            let first = s.range().start.line;
            if !blocks.iter().any(|&(a, b)| (a..=b).contains(&first)) {
                return *s;
            }
            let go = |p: Position| {
                self.buffer.clamp(Position::new(
                    if up { p.line - 1 } else { p.line + 1 },
                    p.column,
                ))
            };
            Selection::new(go(s.anchor), go(s.head))
        });
        self.selections = shifted;
        self.record(EditKind::Other, changes, before);
    }

    // ── Déplacements ───────────────────────────────────────────

    /// Position atteinte par un déplacement horizontal.
    fn step(&self, p: Position, motion: Motion) -> Position {
        let line = self.buffer.line(p.line);
        let left = matches!(motion, Motion::Left | Motion::WordLeft);
        if left && p.column == 0 {
            return if p.line == 0 {
                p
            } else {
                self.buffer.line_end(p.line - 1)
            };
        }
        if !left && p.column >= line.len() {
            return if p.line + 1 >= self.buffer.line_count() {
                p
            } else {
                Position::new(p.line + 1, 0)
            };
        }
        let column = match motion {
            Motion::Left => layout::previous(line, p.column),
            Motion::Right => layout::next(line, p.column),
            Motion::WordLeft => layout::word_left(line, p.column),
            Motion::WordRight => layout::word_right(line, p.column),
            _ => p.column,
        };
        Position::new(p.line, column)
    }

    fn moved(&self, s: &Selection, motion: Motion, extend: bool) -> Selection {
        let mut goal = None;
        let head = match motion {
            Motion::Left if !extend && !s.is_empty() => s.range().start,
            Motion::Right if !extend && !s.is_empty() => s.range().end,
            Motion::Left | Motion::Right | Motion::WordLeft | Motion::WordRight => {
                self.skip_fold(self.step(s.head, motion), s.head)
            }
            Motion::LineStart => {
                let start = self.row_of(s.head).1.part.start;
                let line = self.buffer.line(s.head.line);
                let blank = line.len() - line.trim_start().len();
                // D'abord le début de la rangée, puis celui de la ligne.
                let column = if start > 0 && s.head.column > start {
                    start
                } else if s.head.column == blank {
                    0
                } else {
                    blank
                };
                Position::new(s.head.line, column)
            }
            Motion::LineEnd => {
                // D'abord la fin de la rangée, puis celle de la ligne.
                let row = self.row_of(s.head).1;
                let end = self.row_end(&row);
                if s.head.column < end {
                    Position::new(row.line, end)
                } else {
                    self.buffer.line_end(row.line)
                }
            }
            Motion::DocumentStart => Position::default(),
            Motion::DocumentEnd => self.buffer.end(),
            Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown => {
                let page = ((self.viewport.1 / self.line_height()) as usize)
                    .saturating_sub(1)
                    .max(1);
                let n = if matches!(motion, Motion::Up | Motion::Down) {
                    1
                } else {
                    page
                };
                let up = matches!(motion, Motion::Up | Motion::PageUp);
                let ((index, row), last) = (self.row_of(s.head), self.row_count() - 1);
                if up && index == 0 {
                    Position::default()
                } else if !up && index == last {
                    self.buffer.line_end(row.line)
                } else {
                    let to = self.row(if up {
                        index.saturating_sub(n)
                    } else {
                        (index + n).min(last)
                    });
                    let column = s
                        .goal
                        .unwrap_or_else(|| self.column_in(&row, s.head.column));
                    goal = Some(column);
                    self.position_in(&to, column as f32)
                }
            }
        };
        Selection {
            anchor: if extend { s.anchor } else { head },
            head,
            goal,
        }
    }

    fn add_caret(&mut self, motion: Motion) {
        let all = self.selections.all();
        let from = if motion == Motion::Up {
            all[0]
        } else {
            all[all.len() - 1]
        };
        let new = self.moved(&from, motion, false);
        if self.row_of(new.head).0 != self.row_of(from.head).0 {
            let s = self.selections.with(new);
            self.select(s);
        }
    }

    fn select_next_occurrence(&mut self) {
        if self.selections.all().iter().any(Selection::is_empty) {
            let s = self.selections.map(|s| {
                if !s.is_empty() {
                    return *s;
                }
                let (a, b) = layout::word_at(self.buffer.line(s.head.line), s.head.column);
                Selection::new(Position::new(s.head.line, a), Position::new(s.head.line, b))
            });
            return self.select(s);
        }
        let from = self.selections.primary().range();
        let needle = self.buffer.slice(from);
        // Une occurrence tient sur une ligne ; une sélection plus longue
        // n'en cherche pas d'autre.
        if needle.contains('\n') {
            return;
        }
        let count = self.buffer.line_count();
        let taken = |r: Range| {
            self.selections
                .all()
                .iter()
                .any(|s| s.range().start < r.end && r.start < s.range().end)
        };
        // `count + 1` : la ligne de départ est relue depuis son début.
        for i in 0..=count {
            let line = (from.end.line + i) % count;
            let skip = if i == 0 { from.end.column } else { 0 };
            let found = self.buffer.line(line)[skip..]
                .match_indices(&needle)
                .map(|(at, _)| {
                    Range::new(
                        Position::new(line, skip + at),
                        Position::new(line, skip + at + needle.len()),
                    )
                });
            if let Some(r) = found.into_iter().find(|r| !taken(*r)) {
                let s = self.selections.with(Selection::new(r.start, r.end));
                return self.select(s);
            }
        }
    }

    // ── Recherche ──────────────────────────────────────────────

    /// Texte à chercher ; `None` ou vide termine la recherche. Les
    /// occurrences suivent ensuite les modifications.
    pub fn set_search(&mut self, query: Option<SearchQuery>) {
        self.search.set(query, &self.buffer);
    }

    /// Recherche en cours.
    pub fn search(&self) -> Option<&SearchQuery> {
        self.search.query.as_ref()
    }

    /// Occurrences, triées.
    pub fn matches(&self) -> &[Range] {
        &self.search.matches
    }

    /// Rang de l'occurrence sélectionnée (« 3 sur 12 »).
    pub fn current_match(&self) -> Option<usize> {
        self.search
            .matches
            .binary_search_by_key(
                &(
                    self.selections.primary().range().start,
                    self.selections.primary().range().end,
                ),
                |m| (m.start, m.end),
            )
            .ok()
    }

    /// Sélectionne l'occurrence du curseur ou la première après lui : pour
    /// suivre la frappe dans le champ de recherche.
    pub fn find_from_caret(&mut self) -> bool {
        let at = self.selections.primary().range().start;
        self.go_to_match(self.search.matches.partition_point(|m| m.start < at))
    }

    /// Occurrence suivante ; après la dernière, la première.
    pub fn find_next(&mut self) -> bool {
        let at = self.selections.primary().range().end;
        self.go_to_match(self.search.matches.partition_point(|m| m.start < at))
    }

    /// Occurrence précédente ; avant la première, la dernière.
    pub fn find_previous(&mut self) -> bool {
        let at = self.selections.primary().range().start;
        let n = self.search.matches.len();
        self.go_to_match(
            (self.search.matches.partition_point(|m| m.end <= at) + n).saturating_sub(1),
        )
    }

    fn go_to_match(&mut self, index: usize) -> bool {
        let n = self.search.matches.len();
        if n == 0 {
            return false;
        }
        let m = self.search.matches[index % n];
        let y = self.point_at(m.start).1;
        let seen = y > -self.line_height() && y < self.viewport.1;
        self.select(Selections::single(Selection::new(m.start, m.end)));
        if !seen {
            self.center(m.start);
        }
        self.reveal_caret();
        true
    }

    /// Remplace l'occurrence sélectionnée, puis va à la suivante. Si aucune
    /// ne l'est, va seulement à la suivante. Faux s'il n'y a rien à trouver.
    pub fn replace_match(&mut self, text: &str) -> bool {
        if !self.options.read_only && self.current_match().is_some() {
            let range = self.selections.primary().range();
            self.selections = Selections::single(self.selections.primary());
            self.edit_at_carets(EditKind::Other, vec![Edit::new(range, text)]);
        }
        self.find_next()
    }

    /// Remplace toutes les occurrences en une étape d'annulation ; renvoie
    /// leur nombre.
    pub fn replace_matches(&mut self, text: &str) -> usize {
        if self.options.read_only {
            return 0;
        }
        let edits: Vec<_> = self
            .search
            .matches
            .iter()
            .map(|m| Edit::new(*m, text))
            .collect();
        let count = edits.len();
        self.edit_mapped(edits);
        self.reveal_caret();
        count
    }

    // ── Repli ──────────────────────────────────────────────────

    /// Retrait d'une ligne en colonnes, `None` si elle est vide.
    fn indent_of(&self, line: usize) -> Option<usize> {
        let text = self.buffer.line(line);
        let blank = text.len() - text.trim_start().len();
        (blank < text.len()).then(|| layout::width(&text[..blank], self.options.tab_width))
    }

    /// La ligne commence-t-elle un bloc ? C'est le cas si la ligne non vide
    /// qui la suit est plus en retrait.
    pub fn is_foldable(&self, line: usize) -> bool {
        let Some(indent) = self.indent_of(line) else {
            return false;
        };
        (line + 1..self.buffer.line_count())
            .find_map(|l| self.indent_of(l))
            .is_some_and(|i| i > indent)
    }

    /// Dernière ligne du bloc que commence `header`.
    fn fold_end(&self, header: usize) -> Option<usize> {
        let indent = self.indent_of(header)?;
        let mut last = None;
        for l in header + 1..self.buffer.line_count() {
            match self.indent_of(l) {
                Some(i) if i > indent => last = Some(l),
                Some(_) => break,
                None => {}
            }
        }
        last
    }

    /// Bloc que commence `line`, ou le plus petit qui l'entoure.
    fn block_around(&self, line: usize) -> Option<(usize, usize)> {
        if let Some(last) = self.fold_end(line).filter(|_| !self.folds.is_folded(line)) {
            return Some((line, last));
        }
        let indent = self.indent_of(line).unwrap_or(usize::MAX);
        let header = (0..line)
            .rev()
            .find(|&l| self.indent_of(l).is_some_and(|i| i < indent))?;
        self.fold_end(header)
            .filter(|&last| last >= line)
            .map(|last| (header, last))
    }

    /// Replie le bloc de `line` ; les curseurs qu'il contient vont à la fin
    /// de sa première ligne.
    pub fn fold(&mut self, line: usize) {
        if let Some(block) = self.block_around(line) {
            self.folds.add([block]);
            self.refresh_rows();
            self.leave_folds();
        }
    }

    /// Déplie le bloc que commence `line`.
    pub fn unfold(&mut self, line: usize) {
        self.folds.remove(line);
        self.refresh_rows();
    }

    /// Replie tous les blocs.
    pub fn fold_all(&mut self) {
        // Blocs ouverts : en-tête et retrait. Un seul passage.
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut blocks = Vec::new();
        let mut previous = 0;
        for line in 0..self.buffer.line_count() {
            let Some(indent) = self.indent_of(line) else {
                continue;
            };
            while let Some(&(header, _)) = open.last().filter(|b| b.1 >= indent) {
                open.pop();
                if previous > header {
                    blocks.push((header, previous));
                }
            }
            open.push((line, indent));
            previous = line;
        }
        blocks.extend(
            open.into_iter()
                .filter(|b| previous > b.0)
                .map(|b| (b.0, previous)),
        );
        self.folds.add(blocks);
        self.refresh_rows();
        self.leave_folds();
    }

    /// Déplie tous les blocs.
    pub fn unfold_all(&mut self) {
        self.folds.clear();
        self.refresh_rows();
    }

    /// Premières lignes des blocs repliés.
    pub fn folded_lines(&self) -> Vec<usize> {
        self.folds.headers().collect()
    }

    fn leave_folds(&mut self) {
        let out = |p: Position| {
            if self.folds.is_hidden(p.line) {
                self.buffer.line_end(self.folds.shown(p.line))
            } else {
                p
            }
        };
        let s = self.selections.map(|s| {
            if out(s.head) == s.head && out(s.anchor) == s.anchor {
                *s
            } else {
                Selection::new(out(s.anchor), out(s.head))
            }
        });
        self.select(s);
        self.clamp_scroll();
    }

    /// Un déplacement qui entre dans un bloc replié le traverse.
    fn skip_fold(&self, p: Position, from: Position) -> Position {
        if !self.folds.is_hidden(p.line) {
            return p;
        }
        let header = self.folds.shown(p.line);
        let after = self.folds.next_shown(header);
        if p > from && after < self.buffer.line_count() {
            Position::new(after, 0)
        } else {
            self.buffer.line_end(header)
        }
    }

    /// Ligne dont le repère de repli (marge), ou le « … » d'un bloc replié,
    /// est sous le point.
    fn fold_marker_at(&self, x: f64, y: f64) -> Option<usize> {
        if !self.options.folding
            || y + self.scroll.1 >= self.row_count() as f64 * self.line_height()
        {
            return None;
        }
        let (row, cw) = (self.row(self.row_at(y)), self.char_width());
        let (line, gutter) = (row.line, self.gutter_width());
        if (gutter - 1.5 * cw..gutter).contains(&x) {
            return (row.part.first && (self.folds.is_folded(line) || self.is_foldable(line)))
                .then_some(line);
        }
        let badge = self.fold_badge_x(&row)?;
        (x >= gutter && (badge..badge + 3.0 * cw).contains(&x)).then_some(line)
    }

    /// Bord gauche du « … » (3 colonnes) d'un bloc replié, à la fin de sa
    /// première ligne.
    pub(crate) fn fold_badge_x(&self, row: &Row) -> Option<f64> {
        (row.part.last && self.folds.is_folded(row.line))
            .then(|| self.column_x(self.column_in(row, row.part.end) + 1))
    }

    // ── Géométrie ──────────────────────────────────────────────

    /// Dimensions de la police.
    pub fn set_metrics(&mut self, m: CanvasMetrics) {
        if m.char_width > 0.0 && m.line_height > 0.0 {
            // Garde la première ligne visible en place (changement de police).
            let ratio = m.line_height as f64 / self.line_height();
            self.metrics = m;
            self.scroll.1 *= ratio;
            self.refresh_rows();
        }
    }

    /// Taille de la zone visible, en pixels logiques.
    pub fn set_viewport(&mut self, width: f64, height: f64) {
        self.viewport = (width, height);
        self.refresh_rows();
    }

    /// L'éditeur a-t-il le focus ?
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if !focused {
            self.preedit = Preedit::default();
        }
    }

    pub(crate) fn line_height(&self) -> f64 {
        self.metrics.line_height as f64
    }

    pub(crate) fn char_width(&self) -> f64 {
        self.metrics.char_width as f64
    }

    /// Largeur de la marge (repères et numéros de ligne).
    pub fn gutter_width(&self) -> f64 {
        let digits = if self.options.line_numbers {
            self.buffer.line_count().to_string().len().max(3)
        } else {
            0
        };
        (digits + 3) as f64 * self.char_width()
    }

    /// Défilement courant `(x, y)` en pixels logiques.
    pub fn scroll(&self) -> (f64, f64) {
        self.scroll
    }

    pub(crate) fn max_scroll_y(&self) -> f64 {
        (self.row_count() as f64 * self.line_height() - self.viewport.1).max(0.0)
    }

    fn clamp_scroll(&mut self) {
        self.scroll.1 = self.scroll.1.clamp(0.0, self.max_scroll_y());
        self.scroll.0 = if self.options.soft_wrap {
            0.0
        } else {
            self.scroll.0.max(0.0)
        };
    }

    /// Fait défiler de `(dx, dy)` pixels. À droite, s'arrête à la fin de la
    /// plus longue ligne **visible** : mesurer tout le texte coûterait trop.
    pub fn scroll_by(&mut self, dx: f64, dy: f64) {
        self.scroll.1 += dy;
        self.clamp_scroll();
        if dx != 0.0 && !self.options.soft_wrap {
            let widest = self
                .drawn_rows()
                .iter()
                .map(|r| self.column_in(r, r.part.end))
                .max();
            let content = (widest.unwrap_or(0) + 4) as f64 * self.char_width();
            let max = (content - (self.viewport.0 - self.gutter_width())).max(0.0);
            self.scroll.0 = (self.scroll.0 + dx).clamp(0.0, max);
        }
    }

    /// À appeler dès que les lignes, les blocs repliés ou la largeur
    /// changent. Si les coupures changent toutes, la première ligne visible
    /// reste en place.
    fn refresh_rows(&mut self) {
        let room = self.viewport.0 - self.gutter_width() - SCROLLBAR_WIDTH;
        let limits = (self.options.soft_wrap && self.viewport.0 > 0.0).then(|| {
            (
                (room / self.char_width()).max(MIN_WRAP) as usize,
                self.options.tab_width,
            )
        });
        let position = self.scroll.1 / self.line_height();
        let top = self.row((position as usize).min(self.row_count().saturating_sub(1)));
        if self.wraps.set_limits(limits, &self.buffer) {
            self.wraps.refresh(&self.folds);
            let row = self.row_of(Position::new(top.line, top.part.start)).0;
            self.scroll.1 = (row as f64 + position.fract()) * self.line_height();
        } else {
            self.wraps.refresh(&self.folds);
        }
        self.clamp_scroll();
    }

    /// Nombre de rangées : lignes visibles et suites des lignes coupées.
    fn row_count(&self) -> usize {
        self.buffer.line_count() - self.folds.hidden_count() + self.wraps.extra()
    }

    fn row(&self, index: usize) -> Row {
        let (line, part) = self.wraps.at(&self.folds, index);
        Row {
            line,
            y: index as f64 * self.line_height() - self.scroll.1,
            part: self.wraps.segment(line, self.buffer.line(line).len(), part),
        }
    }

    /// Rangée d'une position, et son rang. Dans un bloc replié : la fin de
    /// sa première ligne.
    fn row_of(&self, p: Position) -> (usize, Row) {
        let p = self.shown_position(p);
        let index = self.wraps.row(&self.folds, p.line) + self.wraps.index_of(p.line, p.column);
        (index, self.row(index))
    }

    fn shown_position(&self, p: Position) -> Position {
        if self.folds.is_hidden(p.line) {
            self.buffer.line_end(self.folds.shown(p.line))
        } else {
            p
        }
    }

    /// Colonne à l'écran d'un octet de la ligne, compté sur `row`.
    pub(crate) fn column_in(&self, row: &Row, byte: usize) -> usize {
        let part = &row.part;
        let text = &self.buffer.line(row.line)[part.start..];
        let byte = byte.saturating_sub(part.start);
        let mut end = part.column;
        for (b, g, at, width) in layout::cells_from(text, part.column, self.options.tab_width) {
            if byte < b + g.len() {
                end = at;
                break;
            }
            end = at + width;
        }
        end - part.column + part.hang
    }

    /// Dernière place du curseur sur une rangée : la fin de la ligne, ou le
    /// caractère qui précède la coupure.
    fn row_end(&self, row: &Row) -> usize {
        if row.part.last {
            row.part.end
        } else {
            layout::previous(self.buffer.line(row.line), row.part.end)
        }
    }

    /// Position la plus proche d'une colonne à l'écran.
    fn position_in(&self, row: &Row, column: f32) -> Position {
        let part = &row.part;
        let column = (column - part.hang as f32).max(0.0) + part.column as f32;
        let end = self.row_end(row);
        let byte = layout::cells_from(
            &self.buffer.line(row.line)[part.start..part.end],
            part.column,
            self.options.tab_width,
        )
        .find(|&(_, _, at, w)| column < at as f32 + w as f32 / 2.0)
        .map_or(end, |(b, ..)| part.start + b);
        Position::new(row.line, byte.min(end))
    }

    fn visible_rows(&self) -> std::ops::Range<usize> {
        let lh = self.line_height();
        let first = (self.scroll.1 / lh) as usize;
        let last = ((self.scroll.1 + self.viewport.1) / lh).ceil() as usize;
        let count = self.row_count();
        first.min(count)..last.min(count)
    }

    /// De la première à la dernière ligne au moins en partie visible. Des
    /// blocs repliés peuvent en cacher entre les deux.
    pub fn visible_lines(&self) -> std::ops::Range<usize> {
        let rows = self.visible_rows();
        if rows.is_empty() {
            return 0..0;
        }
        self.row(rows.start).line..self.row(rows.end - 1).line + 1
    }

    /// Rangées à dessiner, de haut en bas.
    pub(crate) fn drawn_rows(&self) -> Vec<Row> {
        self.visible_rows().map(|r| self.row(r)).collect()
    }

    /// Coin haut gauche d'une position, dans la surface. Dans un bloc
    /// replié : la fin de sa première ligne.
    pub fn point_at(&self, p: Position) -> (f64, f64) {
        let p = self.shown_position(self.buffer.clamp(p));
        let row = self.row_of(p).1;
        (self.column_x(self.column_in(&row, p.column)), row.y)
    }

    pub(crate) fn column_x(&self, column: usize) -> f64 {
        self.gutter_width() + column as f64 * self.char_width() - self.scroll.0
    }

    /// Position du texte la plus proche d'un point de la surface.
    pub fn position_at(&self, x: f64, y: f64) -> Position {
        self.position_in(&self.row(self.row_at(y)), self.column_at(x) as f32)
    }

    fn row_at(&self, y: f64) -> usize {
        let row = ((y + self.scroll.1) / self.line_height()).max(0.0) as usize;
        row.min(self.row_count() - 1)
    }

    fn column_at(&self, x: f64) -> f64 {
        ((x - self.gutter_width() + self.scroll.0) / self.char_width()).max(0.0)
    }

    /// Rectangle `(x, y, largeur, hauteur)` du curseur principal, pour la
    /// fenêtre de la méthode de saisie.
    pub fn caret_rect(&self) -> (f64, f64, f64, f64) {
        let (x, y) = self.point_at(self.selections.primary().head);
        let shift = layout::width(
            &self.preedit.text[..self.preedit_cursor()],
            self.options.tab_width,
        );
        (
            x + shift as f64 * self.char_width(),
            y,
            2.0,
            self.line_height(),
        )
    }

    pub(crate) fn preedit_cursor(&self) -> usize {
        let p = &self.preedit;
        if p.text.is_char_boundary(p.cursor) {
            p.cursor
        } else {
            p.text.len()
        }
    }

    /// Défile juste assez pour montrer le curseur principal.
    pub fn reveal_caret(&mut self) {
        if self.viewport.1 <= 0.0 {
            return;
        }
        let (x, y) = self.point_at(self.selections.primary().head);
        let (lh, cw) = (self.line_height(), self.char_width());
        if y < 0.0 || self.viewport.1 < lh {
            self.scroll.1 += y;
        } else if y + lh > self.viewport.1 {
            self.scroll.1 += y + lh - self.viewport.1;
        }
        let (left, right) = (
            self.gutter_width(),
            self.viewport.0 - SCROLLBAR_WIDTH - 2.0 * cw,
        );
        if x < left {
            self.scroll.0 += x - left;
        } else if x > right && right > left {
            self.scroll.0 += x - right;
        }
        self.clamp_scroll();
    }

    /// Place le curseur sur `line` et la centre (aller à la ligne, à l'erreur).
    pub fn go_to(&mut self, p: Position) {
        let p = self.buffer.clamp(p);
        self.select(Selections::single(Selection::caret(p)));
        self.center(p);
        self.reveal_caret();
    }

    fn center(&mut self, p: Position) {
        self.scroll.1 = self.row_of(p).0 as f64 * self.line_height()
            - (self.viewport.1 - self.line_height()) / 2.0;
        self.clamp_scroll();
    }

    /// Ascenseur : position et hauteur du curseur, `None` si tout tient.
    pub(crate) fn scroll_thumb(&self) -> Option<(f64, f64)> {
        let max = self.max_scroll_y();
        let h = self.viewport.1;
        if max <= 0.0 || h <= 0.0 {
            return None;
        }
        let thumb = (h * h / (h + max)).max(24.0).min(h);
        Some((self.scroll.1 / max * (h - thumb), thumb))
    }

    // ── Souris ─────────────────────────────────────────────────

    /// Clic, double et triple clic, glisser, marge, ascenseur. Alt ajoute un
    /// curseur, ou sélectionne en colonnes en glissant. Renvoie vrai si
    /// l'événement a été utilisé.
    pub fn pointer(&mut self, e: &PointerEvent) -> bool {
        let (x, y) = (e.x as f64, e.y as f64);
        match e.phase {
            PointerPhase::Down if e.button == MouseButton::Primary => {
                self.pointer_down(x, y, e);
                true
            }
            PointerPhase::Move => {
                let Some(d) = self.drag else { return false };
                self.pointer_drag(x, y, d);
                true
            }
            PointerPhase::Up | PointerPhase::Cancel => self.drag.take().is_some(),
            _ => false,
        }
    }

    /// Un glisser est en cours (sélection ou ascenseur).
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    fn pointer_down(&mut self, x: f64, y: f64, e: &PointerEvent) {
        if let Some((top, height)) = self
            .scroll_thumb()
            .filter(|_| x >= self.viewport.0 - SCROLLBAR_WIDTH)
        {
            // Hors du curseur de l'ascenseur, il se centre sous le pointeur.
            let grab = if (top..top + height).contains(&y) {
                y - top
            } else {
                height / 2.0
            };
            self.drag = Some(Drag::Scrollbar { grab });
            return self.pointer_drag(x, y, Drag::Scrollbar { grab });
        }
        if let Some(line) = self.fold_marker_at(x, y) {
            if self.folds.is_folded(line) {
                self.unfold(line);
            } else {
                self.fold(line);
            }
            return;
        }
        let p = self.position_at(x, y);
        let granularity = match e.clicks {
            _ if x < self.gutter_width() => Granularity::Line,
            0 | 1 => Granularity::Character,
            2 => Granularity::Word,
            _ => Granularity::Line,
        };
        if e.modifiers.alt && granularity == Granularity::Character {
            self.drag = Some(Drag::Column {
                row: self.row_at(y),
                column: self.column_at(x).round() as usize,
            });
            let s = self.selections.with(Selection::caret(p));
            return self.select(s);
        }
        let origin = if e.modifiers.shift {
            Range::empty(self.selections.primary().anchor)
        } else {
            self.unit(p, granularity)
        };
        self.drag = Some(Drag::Select {
            granularity,
            origin,
        });
        self.select(Selections::single(self.selection_between(
            origin,
            p,
            granularity,
        )));
    }

    fn pointer_drag(&mut self, x: f64, y: f64, d: Drag) {
        match d {
            Drag::Select {
                granularity,
                origin,
            } => {
                let s = self.selection_between(origin, self.position_at(x, y), granularity);
                self.select(Selections::single(s));
                self.reveal_caret();
            }
            Drag::Column { row, column } => {
                let (to, end) = (self.row_at(y), self.column_at(x).round() as usize);
                if (to, end) == (row, column) {
                    return;
                }
                let rows: Vec<usize> = if to >= row {
                    (row..=to).collect()
                } else {
                    (to..=row).rev().collect()
                };
                let list: Vec<_> = rows
                    .into_iter()
                    .map(|r| {
                        let r = self.row(r);
                        Selection::new(
                            self.position_in(&r, column as f32),
                            self.position_in(&r, end as f32),
                        )
                    })
                    .collect();
                let last = list.len() - 1;
                self.select(Selections::new(list, last));
                self.reveal_caret();
            }
            Drag::Scrollbar { grab } => {
                if let Some((_, height)) = self.scroll_thumb() {
                    let room = (self.viewport.1 - height).max(1.0);
                    self.scroll.1 = (y - grab) / room * self.max_scroll_y();
                    self.clamp_scroll();
                }
            }
        }
    }

    /// Unité de texte (caractère, mot, ligne) sous une position.
    fn unit(&self, p: Position, g: Granularity) -> Range {
        match g {
            Granularity::Character => Range::empty(p),
            Granularity::Word => {
                let (a, b) = layout::word_at(self.buffer.line(p.line), p.column);
                Range::new(Position::new(p.line, a), Position::new(p.line, b))
            }
            Granularity::Line => {
                // Un bloc replié est pris en entier.
                let next = Position::new(self.folds.next_shown(p.line), 0);
                let end = if next.line < self.buffer.line_count() {
                    next
                } else {
                    self.buffer.end()
                };
                Range::new(Position::new(p.line, 0), end)
            }
        }
    }

    fn selection_between(&self, origin: Range, p: Position, g: Granularity) -> Selection {
        let u = self.unit(p, g);
        if u.start < origin.start {
            Selection::new(origin.end, u.start)
        } else {
            Selection::new(origin.start, u.end.max(origin.end))
        }
    }

    // ── Coloration ─────────────────────────────────────────────

    /// Avance l'analyse jusqu'à la dernière ligne visible, sans dépasser
    /// `budget` lignes. Renvoie vrai s'il en reste : la vue redemande alors
    /// un dessin un peu plus tard, sans bloquer l'interface.
    pub(crate) fn analyse_visible(&mut self, budget: usize) -> bool {
        let last = self.visible_lines().end.saturating_sub(1);
        match &self.highlighter {
            Some(h) => !self.states.advance(&self.buffer, &**h, last, budget),
            None => false,
        }
    }

    pub(crate) fn tokens(&mut self, line: usize) -> Rc<[Token]> {
        let Some(h) = &self.highlighter else {
            return Rc::from([]);
        };
        let state = self.states.state(line);
        if let Some((_, t)) = self.tokens.get(&line).filter(|(s, _)| *s == state) {
            return t.clone();
        }
        let mut out = Vec::new();
        h.highlight(self.buffer.line(line), state, &mut out);
        if self.tokens.len() > 1000 {
            self.tokens.clear();
        }
        let out: Rc<[Token]> = out.into();
        self.tokens.insert(line, (state, out.clone()));
        out
    }

    /// Parenthèse, crochet ou accolade au curseur, et son vis-à-vis.
    pub(crate) fn matching_brackets(&self) -> Option<(Position, Position)> {
        const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];
        /// Au-delà, on renonce : la recherche a lieu à chaque dessin.
        const MAX_LINES: usize = 2000;
        let s = self.selections.primary();
        if !self.options.match_brackets || !s.is_empty() || self.selections.len() > 1 {
            return None;
        }
        let head = s.head;
        let line = self.buffer.line(head.line);
        let bracket = |c: char| PAIRS.iter().find(|p| p.0 == c || p.1 == c).copied();
        let after = line[head.column..].chars().next();
        let before = line[..head.column].chars().next_back();
        let (at, c, pair) = match (
            after.and_then(|c| Some((c, bracket(c)?))),
            before.and_then(|c| Some((c, bracket(c)?))),
        ) {
            (Some((c, p)), _) => (head, c, p),
            (None, Some((c, p))) => (Position::new(head.line, head.column - 1), c, p),
            _ => return None,
        };
        let mut depth = 0i32;
        let mut hit = |d: char| {
            depth += if d == c {
                1
            } else if d == pair.0 || d == pair.1 {
                -1
            } else {
                0
            };
            depth == 0
        };
        if c == pair.0 {
            for l in at.line..self.buffer.line_count().min(at.line + MAX_LINES) {
                let skip = if l == at.line { at.column } else { 0 };
                if let Some((i, _)) = self.buffer.line(l)[skip..]
                    .char_indices()
                    .find(|&(_, d)| hit(d))
                {
                    return Some((at, Position::new(l, skip + i)));
                }
            }
        } else {
            for l in (at.line.saturating_sub(MAX_LINES)..=at.line).rev() {
                let text = self.buffer.line(l);
                let end = if l == at.line {
                    at.column + 1
                } else {
                    text.len()
                };
                if let Some((i, _)) = text[..end].char_indices().rev().find(|&(_, d)| hit(d)) {
                    return Some((at, Position::new(l, i)));
                }
            }
        }
        None
    }
}
