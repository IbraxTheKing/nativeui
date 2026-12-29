//! Retour à la ligne automatique : coupures des lignes trop longues et
//! rangées supplémentaires qu'elles occupent.
//!
//! Seules les lignes coupées sont retenues. Sans retour à la ligne, tout est
//! vide et les rangées sont celles de [`Folds`].

use crate::buffer::{Change, TextBuffer};
use crate::fold::Folds;
use crate::layout;

/// Début d'une rangée de suite : octet et colonne visuelle dans la ligne.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Break {
    byte: usize,
    column: usize,
}

#[derive(Debug)]
struct Wrapped {
    line: usize,
    /// Retrait des rangées de suite, en colonnes.
    hang: usize,
    breaks: Vec<Break>,
}

/// Ligne coupée et visible.
#[derive(Debug)]
struct Shown {
    line: usize,
    /// Rangée de son début.
    top: usize,
    /// Rangées ajoutées par les coupures, celles-ci comprises.
    through: usize,
}

/// Partie d'une ligne qui occupe une rangée.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Segment {
    pub start: usize,
    /// Fin exclue.
    pub end: usize,
    /// Colonne visuelle de `start` dans la ligne entière.
    pub column: usize,
    /// Colonne où la rangée commence à l'écran.
    pub hang: usize,
    pub first: bool,
    pub last: bool,
}

#[derive(Default, Debug)]
pub(crate) struct Wraps {
    /// Colonnes disponibles et largeur des tabulations ; `None` : inactif.
    limits: Option<(usize, usize)>,
    lines: Vec<Wrapped>,
    shown: Vec<Shown>,
}

impl Wraps {
    /// Change la largeur. Vrai si les coupures ont été recalculées.
    pub fn set_limits(&mut self, limits: Option<(usize, usize)>, buffer: &TextBuffer) -> bool {
        if self.limits == limits {
            return false;
        }
        self.limits = limits;
        self.measure_all(buffer);
        true
    }

    pub fn measure_all(&mut self, buffer: &TextBuffer) {
        self.lines = self.measure(buffer, 0..buffer.line_count());
    }

    fn measure(&self, buffer: &TextBuffer, lines: std::ops::Range<usize>) -> Vec<Wrapped> {
        let Some((columns, tab)) = self.limits else {
            return Vec::new();
        };
        lines
            .filter_map(|line| {
                wrap(buffer.line(line), columns, tab).map(|(hang, breaks)| Wrapped {
                    line,
                    hang,
                    breaks,
                })
            })
            .collect()
    }

    /// Suit une modification déjà appliquée à `buffer`. Appeler ensuite
    /// [`refresh`](Self::refresh).
    pub fn edit(&mut self, c: &Change, buffer: &TextBuffer) {
        if self.limits.is_none() {
            return;
        }
        let (first, old, new) = (c.start.line, c.old_end().line, c.new_end().line);
        let from = self.lines.partition_point(|w| w.line < first);
        let to = self.lines.partition_point(|w| w.line <= old);
        if old != new {
            for w in &mut self.lines[to..] {
                w.line = w.line - old + new;
            }
        }
        let measured = self.measure(buffer, first..new + 1);
        self.lines.splice(from..to, measured);
    }

    /// Recalcule les rangées, une fois les lignes et les blocs à jour.
    pub fn refresh(&mut self, folds: &Folds) {
        self.shown.clear();
        let mut through = 0;
        for w in self.lines.iter().filter(|w| !folds.is_hidden(w.line)) {
            let top = folds.row(w.line) + through;
            through += w.breaks.len();
            self.shown.push(Shown {
                line: w.line,
                top,
                through,
            });
        }
    }

    /// Rangées ajoutées en tout.
    pub fn extra(&self) -> usize {
        self.shown.last().map_or(0, |s| s.through)
    }

    /// Première rangée de `line`, qui doit être visible.
    pub fn row(&self, folds: &Folds, line: usize) -> usize {
        let i = self.shown.partition_point(|s| s.line < line);
        folds.row(line) + self.shown[..i].last().map_or(0, |s| s.through)
    }

    /// Ligne affichée à `row`, et rang de cette rangée dans la ligne.
    pub fn at(&self, folds: &Folds, row: usize) -> (usize, usize) {
        let i = self.shown.partition_point(|s| s.top <= row);
        let Some(s) = self.shown[..i].last() else {
            return (folds.line(row), 0);
        };
        let rows = s.through - i.checked_sub(2).map_or(0, |p| self.shown[p].through);
        if row - s.top <= rows {
            (s.line, row - s.top)
        } else {
            (folds.line(row - s.through), 0)
        }
    }

    fn wrapped(&self, line: usize) -> Option<&Wrapped> {
        self.lines
            .binary_search_by_key(&line, |w| w.line)
            .ok()
            .map(|i| &self.lines[i])
    }

    /// Partie de `line` affichée à sa rangée de rang `index` ; la dernière
    /// si l'indice dépasse.
    pub fn segment(&self, line: usize, len: usize, index: usize) -> Segment {
        let Some(w) = self.wrapped(line) else {
            return Segment {
                start: 0,
                end: len,
                column: 0,
                hang: 0,
                first: true,
                last: true,
            };
        };
        let index = index.min(w.breaks.len());
        let end = w.breaks.get(index).map_or(len, |b| b.byte);
        let last = index == w.breaks.len();
        match index.checked_sub(1).map(|i| w.breaks[i]) {
            Some(b) => Segment {
                start: b.byte,
                end,
                column: b.column,
                hang: w.hang,
                first: false,
                last,
            },
            None => Segment {
                start: 0,
                end,
                column: 0,
                hang: 0,
                first: true,
                last,
            },
        }
    }

    /// Rang de la rangée qui contient `byte`. À une coupure : la suivante.
    pub fn index_of(&self, line: usize, byte: usize) -> usize {
        self.wrapped(line)
            .map_or(0, |w| w.breaks.partition_point(|b| b.byte <= byte))
    }
}

/// Coupe après une espace ou autour d'un caractère large ; à défaut, au
/// milieu du mot. Les rangées de suite reprennent le retrait de la ligne,
/// sans dépasser la moitié de la largeur. `None` : la ligne tient.
fn wrap(text: &str, columns: usize, tab: usize) -> Option<(usize, Vec<Break>)> {
    // Un graphème n'a jamais plus de colonnes que d'octets, sauf tabulation.
    if text.len() <= columns && !text.contains('\t') {
        return None;
    }
    let mut breaks: Vec<Break> = Vec::new();
    let mut hang = 0;
    let mut start = Break { byte: 0, column: 0 };
    let mut candidate = start;
    let (mut blank, mut previous) = (true, (true, false));
    for (byte, g, column, width) in layout::cells(text, tab) {
        let here = Break { byte, column };
        let (space, wide) = (g.starts_with(char::is_whitespace), width == 2 && g != "\t");
        if blank && !space {
            blank = false;
            hang = column.min(columns / 2);
        } else if !blank && !space && (previous.0 || previous.1 || wide) {
            candidate = here;
        }
        previous = (space, wide);
        // L'espace qui termine un mot peut déborder d'une colonne.
        let room = columns + usize::from(g == " ");
        loop {
            let shift = if breaks.is_empty() { 0 } else { hang };
            if column + width - start.column + shift <= room || here == start {
                break;
            }
            start = if candidate.byte > start.byte {
                candidate
            } else {
                here
            };
            breaks.push(start);
        }
    }
    (!breaks.is_empty()).then_some((hang, breaks))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str, columns: usize) -> Vec<&str> {
        let breaks = wrap(text, columns, 4).map_or(Vec::new(), |w| w.1);
        let mut at: Vec<usize> = breaks.iter().map(|b| b.byte).collect();
        at.insert(0, 0);
        at.push(text.len());
        at.windows(2).map(|w| &text[w[0]..w[1]]).collect()
    }

    #[test]
    fn breaks_after_spaces_then_inside_long_words() {
        assert_eq!(rows("un deux trois", 7), ["un deux ", "trois"]);
        assert_eq!(rows("court", 7), ["court"]);
        assert_eq!(rows("abcdefghij kl", 4), ["abcd", "efgh", "ij ", "kl"]);
        // Retrait repris : il reste quatre colonnes aux rangées de suite.
        assert_eq!(rows("  ab cdef gh", 6), ["  ab ", "cdef ", "gh"]);
        assert_eq!(rows("日本語日本", 5), ["日本", "語日", "本"]);
        assert_eq!(rows("\tab", 3), ["\t", "ab"]);
    }

    #[test]
    fn rows_and_lines_are_inverse() {
        let buffer = TextBuffer::new("aa bb cc\nx\n  y\nzz zz zz\nfin");
        let mut folds = Folds::default();
        let mut w = Wraps::default();
        w.set_limits(Some((3, 4)), &buffer);
        w.refresh(&folds);
        let all: Vec<_> = (0..buffer.line_count() + w.extra())
            .map(|r| w.at(&folds, r))
            .collect();
        assert_eq!(
            all,
            [
                (0, 0),
                (0, 1),
                (0, 2),
                (1, 0),
                (2, 0),
                (3, 0),
                (3, 1),
                (3, 2),
                (4, 0)
            ]
        );
        for (row, (line, index)) in all.into_iter().enumerate() {
            assert_eq!(w.row(&folds, line) + index, row);
        }
        folds.add([(1, 3)]);
        w.refresh(&folds);
        assert_eq!(
            (w.extra(), w.at(&folds, 3), w.at(&folds, 4)),
            (2, (1, 0), (4, 0))
        );
    }
}
