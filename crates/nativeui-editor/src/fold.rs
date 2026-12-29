//! Blocs repliés : la première ligne reste visible, les suivantes sont
//! cachées. Les **rangées** sont les lignes affichées, numérotées sans trou.

use crate::buffer::Change;

/// Lignes cachées d'un seul tenant (blocs imbriqués réunis).
#[derive(Clone, Copy, Debug)]
struct Hidden {
    first: usize,
    last: usize,
    /// Lignes cachées avant celles-ci.
    before: usize,
}

impl Hidden {
    fn through(&self) -> usize {
        self.before + self.last - self.first + 1
    }
}

#[derive(Default, Debug)]
pub(crate) struct Folds {
    /// Ligne d'en-tête et dernière ligne cachée, triées.
    list: Vec<(usize, usize)>,
    hidden: Vec<Hidden>,
}

impl Folds {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn headers(&self) -> impl Iterator<Item = usize> + '_ {
        self.list.iter().map(|f| f.0)
    }

    pub fn is_folded(&self, header: usize) -> bool {
        self.list.binary_search_by_key(&header, |f| f.0).is_ok()
    }

    pub fn add(&mut self, folds: impl IntoIterator<Item = (usize, usize)>) {
        self.list.extend(folds);
        self.list.sort_unstable();
        self.list.dedup_by_key(|f| f.0);
        self.rebuild();
    }

    pub fn remove(&mut self, header: usize) {
        self.list.retain(|f| f.0 != header);
        self.rebuild();
    }

    /// Déplie tout ce qui cache `line`. Vrai si quelque chose a changé.
    pub fn reveal(&mut self, line: usize) -> bool {
        let hidden = self.is_hidden(line);
        if hidden {
            self.list.retain(|&(h, last)| !(h < line && line <= last));
            self.rebuild();
        }
        hidden
    }

    fn rebuild(&mut self) {
        self.hidden.clear();
        for &(header, last) in &self.list {
            match self.hidden.last_mut() {
                // En-tête lui-même caché.
                Some(h) if header <= h.last => h.last = h.last.max(last),
                previous => {
                    let before = previous.map_or(0, |h| h.through());
                    self.hidden.push(Hidden {
                        first: header + 1,
                        last,
                        before,
                    });
                }
            }
        }
    }

    /// Suit une modification. Un bloc dont l'intérieur ou la structure
    /// change se déplie ; taper dans l'en-tête le laisse replié.
    pub fn edit(&mut self, c: &Change) {
        if self.list.is_empty() {
            return;
        }
        let (a, b, n) = (c.start.line, c.old_end().line, c.new_end().line);
        self.list.retain_mut(|(header, last)| {
            let h = *header;
            if a > *last || (a == h && b == h && n == h) {
                true
            } else if b < h || (b == h && (a < h || c.start.column == 0)) {
                (*header, *last) = (h - b + n, *last - b + n);
                true
            } else {
                false
            }
        });
        self.list.dedup_by_key(|f| f.0);
        self.rebuild();
    }

    /// Nombre de lignes cachées.
    pub fn hidden_count(&self) -> usize {
        self.hidden.last().map_or(0, Hidden::through)
    }

    fn block(&self, line: usize) -> Option<&Hidden> {
        let i = self.hidden.partition_point(|h| h.first <= line);
        self.hidden[..i].last()
    }

    pub fn is_hidden(&self, line: usize) -> bool {
        self.block(line).is_some_and(|h| line <= h.last)
    }

    /// Ligne visible qui représente `line` : elle-même, ou l'en-tête du bloc.
    pub fn shown(&self, line: usize) -> usize {
        self.block(line)
            .filter(|h| line <= h.last)
            .map_or(line, |h| h.first - 1)
    }

    /// Première ligne visible après `line` (peut dépasser la fin du texte).
    pub fn next_shown(&self, line: usize) -> usize {
        self.block(line + 1)
            .filter(|h| line < h.last)
            .map_or(line + 1, |h| h.last + 1)
    }

    /// Rangée de `line` ; celle de l'en-tête si elle est cachée.
    pub fn row(&self, line: usize) -> usize {
        let line = self.shown(line);
        line - self.block(line).map_or(0, Hidden::through)
    }

    /// Ligne affichée à la rangée `row`.
    pub fn line(&self, row: usize) -> usize {
        let i = self.hidden.partition_point(|h| h.first - h.before <= row);
        row + self.hidden[..i].last().map_or(0, Hidden::through)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_and_lines_are_inverse() {
        let mut f = Folds::default();
        // Le bloc 5 est imbriqué dans le 3.
        f.add([(3, 8), (5, 7), (10, 11)]);
        let lines: Vec<usize> = (0..8).map(|r| f.line(r)).collect();
        assert_eq!(lines, [0, 1, 2, 3, 9, 10, 12, 13]);
        for (row, line) in lines.into_iter().enumerate() {
            assert_eq!(f.row(line), row);
            assert!(!f.is_hidden(line));
        }
        assert_eq!(
            (f.shown(7), f.row(7), f.next_shown(3), f.next_shown(9)),
            (3, 3, 9, 10)
        );
        assert_eq!(f.hidden_count(), 6);
        // Déplier le bloc du dehors garde celui du dedans.
        f.remove(3);
        assert_eq!((f.line(5), f.line(6)), (5, 8));
        f.reveal(6);
        assert_eq!(f.headers().collect::<Vec<_>>(), [10]);
    }
}
