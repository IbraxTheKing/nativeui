//! Dessin : seules les lignes et les colonnes visibles deviennent des
//! opérations.

use std::ops::Range as ByteRange;

use nativeui_platform::{Color, DrawOp, Path, Stroke};

use crate::buffer::{Position, Range};
use crate::engine::{EditorEngine, Row, Severity, SCROLLBAR_WIDTH};
use crate::layout;
use crate::syntax::{Token, TokenKind};

/// Lignes analysées au plus par dessin, pour ne pas bloquer l'interface en
/// sautant à la fin d'un très grand fichier.
const HIGHLIGHT_BUDGET: usize = 20_000;

/// Résultat d'un dessin.
pub struct Frame {
    /// Opérations de dessin.
    pub ops: Vec<DrawOp>,
    /// La coloration des lignes visibles est encore provisoire : redessiner
    /// dès que l'interface est libre.
    pub pending: bool,
}

/// Morceau de texte dessiné d'un seul tenant : le toolkit y applique le
/// façonnage et les ligatures de la police.
struct Run {
    column: usize,
    text: String,
    color: Color,
}

impl EditorEngine {
    /// Dessine l'éditeur pour la surface courante.
    pub fn render(&mut self) -> Frame {
        let pending = self.analyse_visible(HIGHLIGHT_BUDGET);
        let mut ops = Vec::new();
        let (w, h) = self.viewport;
        rect(&mut ops, 0.0, 0.0, w, h, self.theme.background);
        let rows = &self.drawn_rows();
        self.render_backgrounds(&mut ops, rows);
        for row in rows {
            self.render_text(&mut ops, row);
        }
        self.render_diagnostics(&mut ops, rows);
        self.render_carets(&mut ops);
        // Après le texte : la marge recouvre ce qui a défilé sous elle.
        self.render_gutter(&mut ops, rows);
        if let Some((top, height)) = self.scroll_thumb() {
            rect(
                &mut ops,
                w - SCROLLBAR_WIDTH + 3.0,
                top,
                SCROLLBAR_WIDTH - 6.0,
                height,
                self.theme.scrollbar,
            );
        }
        Frame { ops, pending }
    }

    /// Rangée telle qu'affichée : la composition IME est insérée au curseur,
    /// sans recalculer les coupures. Renvoie aussi l'intervalle qu'elle
    /// occupe, compté depuis le début de la ligne.
    fn displayed(&self, row: &Row) -> (std::borrow::Cow<'_, str>, ByteRange<usize>) {
        let text = &self.buffer.line(row.line)[row.part.start..row.part.end];
        let head = self.selections.primary().head;
        if self.preedit.is_empty() || row.clip(Range::empty(head)).is_none() {
            return (text.into(), 0..0);
        }
        let (a, b) = text.split_at(head.column - row.part.start);
        (
            [a, &self.preedit.text, b].concat().into(),
            head.column..head.column + self.preedit.text.len(),
        )
    }

    /// Colonnes visibles (`fin` exclue), arrondies vers l'extérieur.
    fn visible_columns(&self) -> ByteRange<usize> {
        let cw = self.char_width();
        let first = (self.scroll.0 / cw) as usize;
        let last =
            ((self.scroll.0 + self.viewport.0 - self.gutter_width()).max(0.0) / cw).ceil() as usize;
        first..last
    }

    /// Abscisse d'un octet de la ligne, sur cette rangée.
    fn byte_x(&self, row: &Row, byte: usize) -> f64 {
        self.column_x(self.column_in(row, byte))
    }

    fn render_backgrounds(&self, ops: &mut Vec<DrawOp>, rows: &[Row]) {
        let (w, lh, cw) = (self.viewport.0, self.line_height(), self.char_width());
        let left = self.gutter_width();
        let all = self.selections.all();
        if self.options.highlight_current_line && all.iter().all(|s| s.is_empty()) {
            for row in all
                .iter()
                .flat_map(|s| between(rows, s.head.line, s.head.line))
            {
                rect(ops, 0.0, row.y, w, lh, self.theme.current_line);
            }
        }
        let (Some(start), Some(end)) = (rows.first().map(|r| r.line), rows.last().map(|r| r.line))
        else {
            return;
        };
        // Sous la sélection : l'occurrence courante garde les deux couleurs.
        let matches = &self.search.matches;
        let first = matches.partition_point(|m| m.start.line < start);
        for m in matches[first..].iter().take_while(|m| m.start.line <= end) {
            for row in between(rows, m.start.line, m.start.line) {
                let Some((a, b)) = row.clip(*m) else { continue };
                let (from, to) = (self.byte_x(row, a).max(left), self.byte_x(row, b).min(w));
                if to > from {
                    rect(ops, from, row.y, to - from, lh, self.theme.search_match);
                }
            }
        }
        let color = if self.focused {
            self.theme.selection
        } else {
            self.theme.inactive_selection
        };
        // Triées et disjointes : on saute celles d'avant la zone visible.
        let first = all.partition_point(|s| s.range().end.line < start);
        for s in all[first..]
            .iter()
            .take_while(|s| s.range().start.line <= end)
            .filter(|s| !s.is_empty())
        {
            let r = s.range();
            for row in between(rows, r.start.line, r.end.line) {
                let Some((a, b)) = row.clip(r) else { continue };
                // Depuis la marge si la sélection vient de la rangée d'avant.
                let inside = r.start.line == row.line && r.start.column >= row.part.start;
                let from = if inside {
                    self.byte_x(row, a).max(left)
                } else {
                    left
                };
                // La fin de ligne sélectionnée se voit, même sur une ligne vide.
                let newline = if row.part.last && r.end.line > row.line {
                    cw / 2.0
                } else {
                    0.0
                };
                let to = self.byte_x(row, b) + newline;
                if to > from {
                    rect(ops, from, row.y, to.min(w) - from, lh, color);
                }
            }
        }
        if let Some((a, b)) = self.matching_brackets() {
            for (x, y) in [a, b]
                .map(|p| self.point_at(p))
                .into_iter()
                .filter(|p| self.on_screen(p.1))
            {
                rect(ops, x, y, cw, lh, self.theme.bracket);
            }
        }
    }

    fn on_screen(&self, y: f64) -> bool {
        y > -self.line_height() && y < self.viewport.1
    }

    fn render_text(&mut self, ops: &mut Vec<DrawOp>, row: &Row) {
        let tokens = self.tokens(row.line);
        let columns = self.visible_columns();
        let y = row.y;
        let (text, preedit) = self.displayed(row);
        let kinds = Kinds::new(&tokens, preedit.clone());
        let mut run: Option<Run> = None;
        let mut end = row.part.hang;
        let flush = |run: &mut Option<Run>, ops: &mut Vec<DrawOp>| {
            if let Some(r) = run.take() {
                let text = r.text.trim_end();
                self.text_op(ops, self.column_x(r.column), y, text, r.color, false);
            }
        };
        let mut underline: Option<(usize, usize)> = None;
        for (byte, g, at, width) in
            layout::cells_from(&text, row.part.column, self.options.tab_width)
        {
            let (byte, at) = (byte + row.part.start, at - row.part.column + row.part.hang);
            if at >= columns.end {
                end = columns.end;
                break;
            }
            end = at + width;
            if preedit.contains(&byte) {
                underline = Some((underline.map_or(at, |u| u.0), end));
            }
            if end <= columns.start {
                continue;
            }
            let color = self.theme.token(kinds.at(byte));
            // Un caractère large est placé seul : la police de repli n'a pas
            // exactement deux chasses, l'écart ne doit pas s'accumuler.
            let alone = width != 1 || g == "\t";
            if alone || run.as_ref().is_some_and(|r| r.color != color) {
                flush(&mut run, ops);
            }
            if g == "\t" || (run.is_none() && g == " ") {
                continue;
            }
            run.get_or_insert_with(|| Run {
                column: at,
                text: String::new(),
                color,
            })
            .text
            .push_str(g);
            if alone {
                flush(&mut run, ops);
            }
        }
        flush(&mut run, ops);
        if let Some((a, b)) = underline {
            let (x, to) = (self.column_x(a), self.column_x(b));
            rect(
                ops,
                x,
                y + self.line_height() - 2.0,
                to - x,
                1.0,
                self.theme.text,
            );
        }
        if let Some(x) = self.fold_badge_x(row).filter(|_| end < columns.end) {
            let (cw, lh) = (self.char_width(), self.line_height());
            rect(ops, x, y + 2.0, 3.0 * cw, lh - 4.0, self.theme.bracket);
            self.text_op(ops, x + cw, y, "…", self.theme.text, false);
            end += 4;
        }
        if let Some(note) = self
            .annotations
            .get(&row.line)
            .filter(|_| row.part.last && end < columns.end)
        {
            self.text_op(
                ops,
                self.column_x(end + 2),
                y,
                note.lines().next().unwrap_or(""),
                self.theme.annotation,
                true,
            );
        }
    }

    fn text_op(
        &self,
        ops: &mut Vec<DrawOp>,
        x: f64,
        y: f64,
        text: &str,
        color: Color,
        italic: bool,
    ) {
        if !text.is_empty() {
            ops.push(DrawOp::Text {
                x: x as f32,
                y: y as f32,
                text: text.to_string(),
                color,
                bold: false,
                italic,
            });
        }
    }

    fn render_diagnostics(&self, ops: &mut Vec<DrawOp>, rows: &[Row]) {
        let (left, right) = (self.gutter_width(), self.viewport.0);
        // Du moins au plus grave : l'erreur reste au-dessus.
        let mut list: Vec<_> = self
            .diagnostics
            .iter()
            .filter(|d| !between(rows, d.range.start.line, d.range.end.line).is_empty())
            .collect();
        list.sort_by_key(|d| std::cmp::Reverse(d.severity));
        for d in list {
            for row in between(rows, d.range.start.line, d.range.end.line) {
                let Some((a, b)) = row.clip(d.range) else {
                    continue;
                };
                // Le retrait des lignes suivantes n'est pas souligné.
                let text = self.buffer.line(row.line);
                let blank = text.len() - text.trim_start().len();
                let a = if row.line > d.range.start.line {
                    a.max(blank.min(b))
                } else {
                    a
                };
                let x = self.byte_x(row, a);
                // Au moins une colonne, pour voir un problème de fin de ligne.
                let to = self.byte_x(row, b).max(x + self.char_width());
                let (x, to) = (x.max(left), to.min(right));
                if to > x {
                    let y = row.y + self.line_height() - 2.5;
                    ops.push(squiggle(x, to, y, self.theme.severity(d.severity)));
                }
            }
        }
    }

    fn render_carets(&self, ops: &mut Vec<DrawOp>) {
        if !self.focused {
            return;
        }
        let primary = self.selections.primary_index();
        let visible = self.visible_lines();
        for (i, s) in self
            .selections
            .all()
            .iter()
            .enumerate()
            .filter(|(_, s)| visible.contains(&s.head.line))
        {
            let (x, y) = if i == primary {
                let (x, y, ..) = self.caret_rect();
                (x, y)
            } else {
                self.point_at(s.head)
            };
            if self.on_screen(y) {
                rect(ops, x - 0.5, y, 2.0, self.line_height(), self.theme.caret);
            }
        }
    }

    fn render_gutter(&self, ops: &mut Vec<DrawOp>, rows: &[Row]) {
        let (width, lh, cw) = (self.gutter_width(), self.line_height(), self.char_width());
        rect(
            ops,
            0.0,
            0.0,
            width - cw / 2.0,
            self.viewport.1,
            self.theme.background,
        );
        for &Row { line, y, .. } in rows.iter().filter(|r| r.part.first) {
            if let Some(s) = self.worst(line) {
                let size = (cw * 0.8).min(lh * 0.5);
                rect(
                    ops,
                    cw * 0.4,
                    y + (lh - size) / 2.0,
                    size,
                    size,
                    self.theme.severity(s),
                );
            }
            if self.options.line_numbers {
                let active = self.selections.all().iter().any(|s| s.head.line == line);
                let label = (line + 1).to_string();
                let x = width - cw * (label.len() as f64 + 1.5);
                let color = if active {
                    self.theme.active_line_number
                } else {
                    self.theme.line_number
                };
                self.text_op(ops, x, y, &label, color, false);
            }
            if self.options.folding {
                let folded = self.folds.is_folded(line);
                if folded || self.is_foldable(line) {
                    ops.push(chevron(
                        width - cw,
                        y + lh / 2.0,
                        cw * 0.28,
                        folded,
                        self.theme.line_number,
                    ));
                }
            }
        }
    }

    /// Diagnostic le plus grave qui commence sur la ligne.
    fn worst(&self, line: usize) -> Option<Severity> {
        let from = self
            .diagnostics
            .partition_point(|d| d.range.start < Position::new(line, 0));
        self.diagnostics[from..]
            .iter()
            .take_while(|d| d.range.start.line == line)
            .map(|d| d.severity)
            .min()
    }
}

/// Nature des octets d'une ligne affichée, composition IME comprise.
struct Kinds<'a> {
    tokens: &'a [Token],
    preedit: ByteRange<usize>,
}

impl<'a> Kinds<'a> {
    fn new(tokens: &'a [Token], preedit: ByteRange<usize>) -> Self {
        Self { tokens, preedit }
    }

    fn at(&self, byte: usize) -> TokenKind {
        if self.preedit.contains(&byte) {
            return TokenKind::Text;
        }
        let byte = if byte >= self.preedit.end {
            byte - self.preedit.len()
        } else {
            byte
        };
        let i = self.tokens.partition_point(|t| t.range.end <= byte);
        self.tokens
            .get(i)
            .filter(|t| t.range.contains(&byte))
            .map_or(TokenKind::Text, |t| t.kind)
    }
}

fn rect(ops: &mut Vec<DrawOp>, x: f64, y: f64, width: f64, height: f64, color: Color) {
    ops.push(DrawOp::Rect {
        x: x as f32,
        y: y as f32,
        width: width as f32,
        height: height as f32,
        color,
    });
}

/// Rangées des lignes `first` à `last` comprises.
fn between(rows: &[Row], first: usize, last: usize) -> &[Row] {
    let from = rows.partition_point(|r| r.line < first);
    &rows[from..rows.partition_point(|r| r.line <= last).max(from)]
}

/// Repère de repli centré sur `(x, y)` : vers la droite, plié ; vers le bas,
/// déplié.
fn chevron(x: f64, y: f64, r: f64, folded: bool, color: Color) -> DrawOp {
    let mut path = Path::new();
    let points = if folded {
        [(-0.5, -1.0), (0.5, 0.0), (-0.5, 1.0)]
    } else {
        [(-1.0, -0.5), (0.0, 0.5), (1.0, -0.5)]
    };
    path.move_to(x + points[0].0 * r, y + points[0].1 * r);
    for (dx, dy) in &points[1..] {
        path.line_to(x + dx * r, y + dy * r);
    }
    DrawOp::Path {
        path,
        fill: None,
        stroke: Some(Stroke::new(1.2, color)),
    }
}

fn squiggle(x: f64, to: f64, y: f64, color: Color) -> DrawOp {
    let mut path = Path::new();
    path.move_to(x, y);
    let (mut at, mut up) = (x, true);
    while at < to {
        at = (at + 2.5).min(to);
        path.line_to(at, if up { y - 2.0 } else { y });
        up = !up;
    }
    DrawOp::Path {
        path,
        fill: None,
        stroke: Some(Stroke::new(1.2, color)),
    }
}
