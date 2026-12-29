//! Recherche dans le texte, ligne par ligne.

use crate::buffer::{Change, Position, Range, TextBuffer};
use crate::layout::{class, Class};

/// Texte cherché. Une occurrence tient sur une ligne : un texte de plusieurs
/// lignes n'en a aucune.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SearchQuery {
    /// Texte cherché.
    pub text: String,
    /// Distingue majuscules et minuscules.
    pub case_sensitive: bool,
    /// Seulement les mots entiers.
    pub whole_word: bool,
}

impl SearchQuery {
    /// Recherche qui ignore la casse.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
}

/// Recherche en cours et ses occurrences, triées et disjointes.
#[derive(Default)]
pub(crate) struct Search {
    pub query: Option<SearchQuery>,
    pub matches: Vec<Range>,
}

impl Search {
    pub fn set(&mut self, query: Option<SearchQuery>, buffer: &TextBuffer) {
        self.query = query.filter(|q| !q.text.is_empty());
        self.scan_all(buffer);
    }

    pub fn scan_all(&mut self, buffer: &TextBuffer) {
        self.matches.clear();
        if let Some(q) = &self.query {
            let finder = Finder::new(q);
            for line in 0..buffer.line_count() {
                finder.scan(buffer.line(line), line, &mut self.matches);
            }
        }
    }

    /// Après des modifications déjà faites dans `buffer`. Une seule (la
    /// frappe) ne relit que les lignes touchées.
    pub fn edited(&mut self, changes: &[Change], buffer: &TextBuffer) {
        let Some(q) = &self.query else { return };
        let [c] = changes else {
            if !changes.is_empty() {
                self.scan_all(buffer);
            }
            return;
        };
        let (first, old, new) = (c.start.line, c.old_end().line, c.new_end().line);
        let from = self.matches.partition_point(|m| m.start.line < first);
        let to = self.matches.partition_point(|m| m.start.line <= old);
        if old != new {
            for m in &mut self.matches[to..] {
                let line = m.start.line - old + new;
                (m.start.line, m.end.line) = (line, line);
            }
        }
        let finder = Finder::new(q);
        let mut found = Vec::new();
        for line in first..=new {
            finder.scan(buffer.line(line), line, &mut found);
        }
        self.matches.splice(from..to, found);
    }
}

struct Finder<'a> {
    query: &'a SearchQuery,
    /// Texte cherché en minuscules, si la casse est ignorée.
    folded: Vec<char>,
}

impl<'a> Finder<'a> {
    fn new(query: &'a SearchQuery) -> Self {
        let folded = if query.case_sensitive {
            Vec::new()
        } else {
            query.text.chars().flat_map(char::to_lowercase).collect()
        };
        Self { query, folded }
    }

    fn scan(&self, text: &str, line: usize, out: &mut Vec<Range>) {
        let mut at = 0;
        while let Some((a, b)) = self.next(text, at) {
            if !self.query.whole_word || is_word(text, a, b) {
                out.push(Range::new(Position::new(line, a), Position::new(line, b)));
                at = b;
            } else {
                at = a + text[a..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }

    /// Première occurrence à partir de l'octet `from`.
    fn next(&self, text: &str, from: usize) -> Option<(usize, usize)> {
        let needle = &self.query.text;
        if self.query.case_sensitive {
            return text[from..]
                .find(needle.as_str())
                .map(|i| (from + i, from + i + needle.len()));
        }
        if needle.is_ascii() && text.is_ascii() {
            let i = text.as_bytes()[from..]
                .windows(needle.len())
                .position(|w| w.eq_ignore_ascii_case(needle.as_bytes()))?;
            return Some((from + i, from + i + needle.len()));
        }
        text[from..]
            .char_indices()
            .find_map(|(i, _)| Some((from + i, self.folded_end(text, from + i)?)))
    }

    /// Fin de l'occurrence qui commence en `at`, casse ignorée. La mise en
    /// minuscules peut changer le nombre d'octets : on avance par caractère.
    fn folded_end(&self, text: &str, at: usize) -> Option<usize> {
        let mut wanted = self.folded.iter();
        for (i, c) in text[at..].char_indices() {
            if wanted.as_slice().is_empty() {
                return Some(at + i);
            }
            for l in c.to_lowercase() {
                if wanted.next() != Some(&l) {
                    return None;
                }
            }
        }
        wanted.as_slice().is_empty().then_some(text.len())
    }
}

fn is_word(text: &str, a: usize, b: usize) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| class(c) == Class::Word);
    let (inside, before, after) = (
        &text[a..b],
        text[..a].chars().next_back(),
        text[b..].chars().next(),
    );
    !(word(before) && word(inside.chars().next()))
        && !(word(after) && word(inside.chars().next_back()))
}
