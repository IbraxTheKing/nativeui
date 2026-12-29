//! Coloration syntaxique ligne par ligne.
//!
//! Un [`Highlighter`] colore une ligne à partir de l'état laissé par la
//! précédente (commentaire de bloc ouvert…). `StateCache` retient l'état
//! d'entrée de chaque ligne : une modification ne fait relire que les lignes
//! dont l'état change vraiment.

use std::ops::Range as ByteRange;

use crate::buffer::{Change, TextBuffer};

/// Nature d'un jeton, traduite en couleur par le thème.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[non_exhaustive]
pub enum TokenKind {
    /// Texte ordinaire.
    #[default]
    Text,
    /// Commentaire.
    Comment,
    /// Mot-clé.
    Keyword,
    /// Chaîne.
    String,
    /// Nombre.
    Number,
    /// Type.
    Type,
    /// Fonction.
    Function,
    /// Constante.
    Constant,
    /// Attribut ou annotation.
    Attribute,
    /// Ponctuation.
    Punctuation,
}

/// Jeton d'une ligne : octets `range`, frontières de caractère.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Token {
    /// Place dans la ligne, en octets.
    pub range: ByteRange<usize>,
    /// Nature.
    pub kind: TokenKind,
}

/// État de l'analyseur entre deux lignes (0 : début du texte). Sa
/// signification appartient au [`Highlighter`].
pub type LineState = u32;

/// Coloration d'un langage.
pub trait Highlighter {
    /// Ajoute à `out` les jetons de `line`, triés et sans recouvrement, et
    /// renvoie l'état pour la ligne suivante. Doit être déterministe.
    fn highlight(&self, line: &str, state: LineState, out: &mut Vec<Token>) -> LineState;
}

/// États d'entrée des lignes, calculés au besoin.
#[derive(Clone, Debug, Default)]
pub(crate) struct StateCache {
    /// `states[i]` : état d'entrée de la ligne `i`.
    states: Vec<LineState>,
    /// Les états `0..=valid` sont justes.
    valid: usize,
    /// Les états jusqu'ici étaient justes avant la modification : ils le
    /// redeviennent dès que l'analyse retombe sur l'un d'eux…
    known: usize,
    /// … à partir de cette ligne, au-delà de tout le texte modifié.
    resume: usize,
}

impl StateCache {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Répercute un changement du texte (déjà appliqué).
    pub fn edit(&mut self, c: &Change) {
        if self.states.is_empty() {
            return;
        }
        let (first, old_last, new_last) = (c.start.line, c.old_end().line, c.new_end().line);
        let move_line = |l: usize| {
            if l > old_last {
                l - old_last + new_last
            } else {
                l.min(new_last)
            }
        };
        // États d'entrée des lignes après la première ligne touchée.
        let from = (first + 1).min(self.states.len());
        let to = (old_last + 1).min(self.states.len());
        self.states
            .splice(from..to, std::iter::repeat_n(0, new_last - first));
        // Analyse en cours : ce qui suit `valid` ne s'enchaîne pas avec ce qui
        // le précède, il ne faut pas reprendre avant.
        let resume = if self.valid < self.known {
            self.resume.max(self.valid + 1)
        } else {
            0
        };
        self.resume = move_line(resume).max(new_last + 1);
        self.known = move_line(self.known.max(self.valid));
        self.valid = self.valid.min(first);
        if self.known < self.resume {
            self.known = self.valid;
        }
    }

    /// Avance l'analyse jusqu'à la ligne `line`, en lisant au plus `budget`
    /// lignes. Renvoie vrai si l'état de `line` est juste.
    pub fn advance(
        &mut self,
        buffer: &TextBuffer,
        h: &dyn Highlighter,
        line: usize,
        budget: usize,
    ) -> bool {
        self.states.resize(buffer.line_count(), 0);
        let line = line.min(buffer.line_count() - 1);
        let mut scratch = Vec::new();
        for _ in 0..budget {
            if self.valid >= line {
                break;
            }
            scratch.clear();
            let out = h.highlight(
                buffer.line(self.valid),
                self.states[self.valid],
                &mut scratch,
            );
            self.valid += 1;
            if self.valid >= self.resume
                && self.valid <= self.known
                && self.states[self.valid] == out
            {
                self.valid = self.known.min(buffer.line_count() - 1);
                self.resume = 0;
                self.known = self.valid;
            } else {
                self.states[self.valid] = out;
            }
        }
        self.valid >= line
    }

    /// État d'entrée de `line` (approximatif au-delà de l'analyse faite).
    pub fn state(&self, line: usize) -> LineState {
        self.states.get(line).copied().unwrap_or(0)
    }

    #[cfg(test)]
    pub fn valid(&self) -> usize {
        self.valid
    }
}

/// Coloration paramétrable pour les langages à la C : mots-clés, chaînes,
/// nombres, commentaires de ligne et de bloc. Un vrai analyseur (Tree-sitter,
/// serveur de langage…) se branche en implémentant [`Highlighter`].
#[derive(Clone, Debug, Default)]
pub struct SimpleHighlighter {
    /// Mots-clés.
    pub keywords: Vec<String>,
    /// Constantes (`true`, `None`…).
    pub constants: Vec<String>,
    /// Début de commentaire de ligne (`//`, `#`).
    pub line_comment: Option<String>,
    /// Bornes de commentaire de bloc (`/*`, `*/`).
    pub block_comment: Option<(String, String)>,
    /// Délimiteurs de chaîne sur une ligne, avec `\` comme échappement.
    pub quotes: Vec<char>,
}

impl SimpleHighlighter {
    fn words(list: &str) -> Vec<String> {
        list.split_whitespace().map(str::to_string).collect()
    }

    /// Coloration de Rust.
    pub fn rust() -> Self {
        Self {
            keywords: Self::words(
                "as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait type unsafe use where while",
            ),
            constants: Self::words("true false None Some Ok Err"),
            line_comment: Some("//".into()),
            block_comment: Some(("/*".into(), "*/".into())),
            quotes: vec!['"'],
        }
    }
}

const IN_BLOCK: LineState = 1;

impl Highlighter for SimpleHighlighter {
    fn highlight(&self, line: &str, state: LineState, out: &mut Vec<Token>) -> LineState {
        let mut push = |range: ByteRange<usize>, kind| out.push(Token { range, kind });
        let mut i = 0;
        let mut in_block = state == IN_BLOCK;
        while i < line.len() {
            let rest = &line[i..];
            if let Some((open, close)) = &self.block_comment {
                if in_block || rest.starts_with(open.as_str()) {
                    let skip = if in_block { 0 } else { open.len() };
                    let end = rest[skip..]
                        .find(close.as_str())
                        .map(|p| skip + p + close.len());
                    in_block = end.is_none();
                    let end = i + end.unwrap_or(rest.len());
                    push(i..end, TokenKind::Comment);
                    i = end;
                    continue;
                }
            }
            if self
                .line_comment
                .as_deref()
                .is_some_and(|c| rest.starts_with(c))
            {
                push(i..line.len(), TokenKind::Comment);
                break;
            }
            let c = rest.chars().next().unwrap_or(' ');
            let end = if self.quotes.contains(&c) {
                let mut escaped = false;
                let close = rest.char_indices().skip(1).find(|&(_, d)| {
                    let hit = d == c && !escaped;
                    escaped = d == '\\' && !escaped;
                    hit
                });
                let end = i + close.map_or(rest.len(), |(p, d)| p + d.len_utf8());
                push(i..end, TokenKind::String);
                end
            } else if c.is_ascii_digit() {
                let end = line.len()
                    - rest
                        .trim_start_matches(|d: char| d.is_alphanumeric() || d == '_')
                        .len();
                push(i..end, TokenKind::Number);
                end
            } else if c.is_alphabetic() || c == '_' {
                let end = line.len()
                    - rest
                        .trim_start_matches(|d: char| d.is_alphanumeric() || d == '_')
                        .len();
                let word = &line[i..end];
                let kind = if self.constants.iter().any(|k| k == word) {
                    TokenKind::Constant
                } else if self.keywords.iter().any(|k| k == word) {
                    TokenKind::Keyword
                } else if line[end..].starts_with(['(', '!']) {
                    TokenKind::Function
                } else if c.is_uppercase() {
                    TokenKind::Type
                } else {
                    TokenKind::Text
                };
                if kind != TokenKind::Text {
                    push(i..end, kind);
                }
                end
            } else {
                i + c.len_utf8()
            };
            i = end;
        }
        if in_block {
            IN_BLOCK
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::{Position, Range};
    use std::cell::Cell;

    struct Counting(SimpleHighlighter, Cell<usize>);
    impl Highlighter for Counting {
        fn highlight(&self, l: &str, s: LineState, out: &mut Vec<Token>) -> LineState {
            self.1.set(self.1.get() + 1);
            self.0.highlight(l, s, out)
        }
    }

    /// Compare le cache à une analyse complète après chaque modification.
    #[test]
    fn cache_equals_full_analysis_and_rereads_little() {
        let h = Counting(SimpleHighlighter::rust(), Cell::new(0));
        let mut b = TextBuffer::new(&"let x = 1;\n".repeat(1000));
        let mut cache = StateCache::default();
        assert!(cache.advance(&b, &h, 1000, usize::MAX));

        h.1.set(0);
        let c = b.replace(Range::empty(Position::new(10, 0)), "y\nz\n");
        cache.edit(&c);
        assert!(cache.advance(&b, &h, 1002, usize::MAX));
        assert!(h.1.get() <= 5, "{} lignes relues", h.1.get());

        // Suite pseudo-aléatoire d'éditions qui ouvrent et ferment des blocs.
        let mut seed = 7u64;
        let mut rnd = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for step in 0..400 {
            let l = rnd(b.line_count());
            let e = (l + rnd(3)).min(b.line_count() - 1);
            let t = ["/*", "*/", "a\nb", "", "\n/*\n", "x"][rnd(6)];
            let r = b.clamp_range(Range::new(
                Position::new(l, rnd(4)),
                Position::new(e, rnd(4)),
            ));
            let c = b.replace(r, t);
            cache.edit(&c);
            // Parfois une analyse partielle, parfois plusieurs éditions de suite.
            if step % 3 != 0 {
                cache.advance(&b, &h, rnd(b.line_count()), 1 + rnd(400));
            }
            let mut s = 0;
            let mut o = Vec::new();
            for i in 0..=cache.valid().min(b.line_count() - 1) {
                assert_eq!(cache.state(i), s, "étape {step}, ligne {i}");
                s = h.0.highlight(b.line(i), s, &mut o);
            }
        }
    }
}
