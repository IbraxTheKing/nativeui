//! Colonnes visuelles d'une ligne sur la grille de la police à chasse fixe.
//!
//! L'unité est le **graphème** (accent combiné, emoji composé), jamais
//! l'octet ni le `char` : le curseur ne s'arrête pas au milieu. Un graphème
//! occupe 1 ou 2 colonnes (idéogrammes, emoji), une tabulation va au
//! prochain taquet.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Largeur en colonnes d'un graphème placé à la colonne `at`.
pub fn cell_width(grapheme: &str, at: usize, tab: usize) -> usize {
    if grapheme == "\t" {
        let tab = tab.max(1);
        return tab - at % tab;
    }
    if grapheme.len() == 1 {
        return 1;
    }
    grapheme.width().clamp(1, 2)
}

/// Graphèmes d'une ligne : décalage en octets, texte, colonne, largeur.
pub fn cells(line: &str, tab: usize) -> impl Iterator<Item = (usize, &str, usize, usize)> {
    cells_from(line, 0, tab)
}

/// Comme [`cells`], pour un morceau de ligne qui commence à `column`.
pub fn cells_from(
    text: &str,
    column: usize,
    tab: usize,
) -> impl Iterator<Item = (usize, &str, usize, usize)> {
    text.grapheme_indices(true)
        .scan(column, move |column, (byte, g)| {
            let at = *column;
            let w = cell_width(g, at, tab);
            *column += w;
            Some((byte, g, at, w))
        })
}

/// Colonne visuelle du décalage `byte`.
pub fn visual_column(line: &str, byte: usize, tab: usize) -> usize {
    cells(line, tab)
        .find(|(b, g, ..)| byte < b + g.len())
        .map_or_else(|| width(line, tab), |(_, _, at, _)| at)
}

/// Largeur totale de la ligne, en colonnes.
pub fn width(line: &str, tab: usize) -> usize {
    cells(line, tab).last().map_or(0, |(_, _, at, w)| at + w)
}

/// Frontière de graphème la plus proche de la colonne visuelle `column`.
pub fn byte_at(line: &str, column: f32, tab: usize) -> usize {
    cells(line, tab)
        .find(|&(_, _, at, w)| column < at as f32 + w as f32 / 2.0)
        .map_or(line.len(), |(b, ..)| b)
}

/// Frontière de graphème précédente.
pub fn previous(line: &str, byte: usize) -> usize {
    line[..byte]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(i, _)| i)
}

/// Frontière de graphème suivante.
pub fn next(line: &str, byte: usize) -> usize {
    line[byte..]
        .graphemes(true)
        .next()
        .map_or(line.len(), |g| byte + g.len())
}

/// Classe d'un caractère pour les déplacements par mot.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    Space,
    Word,
    Punctuation,
}

pub(crate) fn class(c: char) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if c.is_alphanumeric() || c == '_' {
        Class::Word
    } else {
        Class::Punctuation
    }
}

/// Début du mot à gauche de `byte`.
pub fn word_left(line: &str, byte: usize) -> usize {
    let head = line[..byte].trim_end();
    let Some(last) = head.chars().next_back() else {
        return 0;
    };
    head.trim_end_matches(|c| class(c) == class(last)).len()
}

/// Fin du mot à droite de `byte`.
pub fn word_right(line: &str, byte: usize) -> usize {
    let tail = line[byte..].trim_start();
    let Some(first) = tail.chars().next() else {
        return line.len();
    };
    line.len() - tail.trim_start_matches(|c| class(c) == class(first)).len()
}

/// Mot (ou suite de ponctuation, d'espaces) qui contient `byte`.
pub fn word_at(line: &str, byte: usize) -> (usize, usize) {
    let after = line[byte..].chars().next().map(class);
    let before = line[..byte].chars().next_back().map(class);
    // En fin de mot, le mot l'emporte sur l'espace qui le suit.
    let wanted = match (before, after) {
        (Some(Class::Word), Some(a)) if a != Class::Word => Class::Word,
        (_, Some(a)) => a,
        (Some(b), None) => b,
        (None, None) => return (byte, byte),
    };
    let start = line[..byte].trim_end_matches(|c| class(c) == wanted).len();
    let end = line.len()
        - line[byte..]
            .trim_start_matches(|c| class(c) == wanted)
            .len();
    (start, end)
}
