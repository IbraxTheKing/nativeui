//! Sélections multiples.

use crate::buffer::{Position, Range};

/// Une sélection et son curseur. `anchor == head` : simple curseur.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Selection {
    /// Extrémité fixe.
    pub anchor: Position,
    /// Extrémité mobile : le curseur.
    pub head: Position,
    /// Colonne visuelle visée par les déplacements verticaux.
    pub(crate) goal: Option<usize>,
}

impl Selection {
    /// Curseur sans sélection.
    pub const fn caret(at: Position) -> Self {
        Self {
            anchor: at,
            head: at,
            goal: None,
        }
    }

    /// Sélection de `anchor` (fixe) à `head` (le curseur).
    pub const fn new(anchor: Position, head: Position) -> Self {
        Self {
            anchor,
            head,
            goal: None,
        }
    }

    /// Plage couverte.
    pub fn range(&self) -> Range {
        Range::new(self.anchor, self.head)
    }

    /// Est-ce un simple curseur ?
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    fn with_range(self, r: Range) -> Self {
        let (anchor, head) = if self.head < self.anchor {
            (r.end, r.start)
        } else {
            (r.start, r.end)
        };
        Self {
            anchor,
            head,
            goal: self.goal,
        }
    }
}

/// Sélections triées, sans recouvrement, jamais vides. La **principale** est
/// celle que la vue garde visible et où s'affiche la composition IME.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Selections {
    list: Vec<Selection>,
    primary: usize,
}

impl Default for Selections {
    fn default() -> Self {
        Self {
            list: vec![Selection::default()],
            primary: 0,
        }
    }
}

impl Selections {
    /// Trie et fusionne `list` ; `primary` est un indice dans `list`.
    pub fn new(list: Vec<Selection>, primary: usize) -> Self {
        if list.is_empty() {
            return Self::default();
        }
        let main = list[primary.min(list.len() - 1)];
        let mut sorted = list;
        sorted.sort_by_key(|s| (s.range().start, s.range().end));
        let mut merged: Vec<Selection> = Vec::with_capacity(sorted.len());
        for s in sorted {
            if let Some(last) = merged.last_mut() {
                let (a, b) = (last.range(), s.range());
                // Deux sélections pleines qui se touchent restent distinctes ;
                // un curseur collé à une sélection y est absorbé.
                if b.start < a.end || (b.start == a.end && (a.is_empty() || b.is_empty())) {
                    let direction = if last.is_empty() { s } else { *last };
                    *last = direction.with_range(Range::new(a.start, a.end.max(b.end)));
                    continue;
                }
            }
            merged.push(s);
        }
        let primary = merged
            .iter()
            .position(|s| {
                s.range().start <= main.head
                    && main.head <= s.range().end
                    && (*s == main || !s.is_empty() || s.head == main.head)
            })
            .unwrap_or(0);
        Self {
            list: merged,
            primary,
        }
    }

    /// Une seule sélection.
    pub fn single(s: Selection) -> Self {
        Self {
            list: vec![s],
            primary: 0,
        }
    }

    /// Toutes les sélections, dans l'ordre du texte.
    pub fn all(&self) -> &[Selection] {
        &self.list
    }

    /// Sélection principale.
    pub fn primary(&self) -> Selection {
        self.list[self.primary]
    }

    /// Index de la sélection principale.
    pub fn primary_index(&self) -> usize {
        self.primary
    }

    /// Nombre de sélections.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Toujours faux : il y a au moins un curseur.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Transforme chaque sélection, puis retrie et fusionne.
    pub fn map(&self, f: impl FnMut(&Selection) -> Selection) -> Self {
        Self::new(self.list.iter().map(f).collect(), self.primary)
    }

    /// Ajoute une sélection, qui devient la principale.
    pub fn with(&self, s: Selection) -> Self {
        let mut list = self.list.clone();
        list.push(s);
        let last = list.len() - 1;
        Self::new(list, last)
    }
}
