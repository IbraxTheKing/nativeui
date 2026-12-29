//! Texte de l'éditeur : un vecteur de lignes sans leur fin de ligne.

/// Position dans le texte. `column` est un décalage en **octets** UTF-8 dans
/// la ligne, toujours ramené à une frontière de caractère par le buffer.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Position {
    /// Ligne, à partir de 0.
    pub line: usize,
    /// Colonne, à partir de 0.
    pub column: usize,
}

impl Position {
    /// Construit une position.
    pub const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// Intervalle `start..end` (`start <= end`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Range {
    /// Début.
    pub start: Position,
    /// Fin, non comprise.
    pub end: Position,
}

impl Range {
    /// Plage entre deux positions, dans n'importe quel ordre.
    pub fn new(a: Position, b: Position) -> Self {
        Self {
            start: a.min(b),
            end: a.max(b),
        }
    }

    /// Plage vide.
    pub const fn empty(at: Position) -> Self {
        Self { start: at, end: at }
    }

    /// La plage est-elle vide ?
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    /// La position est-elle dans la plage ?
    pub fn contains(&self, p: Position) -> bool {
        self.start <= p && p < self.end
    }
}

/// Remplacement appliqué au texte : `removed` était à `start`, `inserted`
/// l'a remplacé.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Change {
    /// Début de la modification.
    pub start: Position,
    /// Texte retiré.
    pub removed: String,
    /// Texte inséré.
    pub inserted: String,
}

impl Change {
    /// Fin du texte retiré, dans les coordonnées d'avant.
    pub fn old_end(&self) -> Position {
        advance(self.start, &self.removed)
    }

    /// Fin du texte inséré, dans les coordonnées d'après.
    pub fn new_end(&self) -> Position {
        advance(self.start, &self.inserted)
    }

    /// Le remplacement qui annule celui-ci.
    pub fn inverse(&self) -> Change {
        Change {
            start: self.start,
            removed: self.inserted.clone(),
            inserted: self.removed.clone(),
        }
    }

    /// Où se retrouve `p` après le remplacement. Une position dans le texte
    /// retiré, ou à la fin de celui-ci, va à la fin du texte inséré.
    pub fn map(&self, p: Position) -> Position {
        if p < self.start || (p == self.start && !self.removed.is_empty()) {
            p
        } else {
            shift(p.max(self.old_end()), self.old_end(), self.new_end())
        }
    }
}

/// Position atteinte en écrivant `text` à partir de `from`.
pub fn advance(from: Position, text: &str) -> Position {
    match text.rfind('\n') {
        None => Position::new(from.line, from.column + text.len()),
        Some(last) => Position::new(
            from.line + text.matches('\n').count(),
            text.len() - last - 1,
        ),
    }
}

/// Déplace `p`, située après `old`, quand `old` devient `new`.
pub(crate) fn shift(p: Position, old: Position, new: Position) -> Position {
    let column = if p.line == old.line {
        new.column + (p.column - old.column)
    } else {
        p.column
    };
    Position::new(new.line + (p.line - old.line), column)
}

/// Texte modifiable. Contient toujours au moins une ligne ; les fins de
/// ligne `\r\n` sont lues comme `\n` et rétablies par [`TextBuffer::to_text`].
#[derive(Clone, Debug)]
pub struct TextBuffer {
    lines: Vec<String>,
    crlf: bool,
}

impl Default for TextBuffer {
    fn default() -> Self {
        Self {
            lines: vec![String::new()],
            crlf: false,
        }
    }
}

impl TextBuffer {
    /// Document rempli.
    pub fn new(text: &str) -> Self {
        let crlf = text
            .find('\n')
            .is_some_and(|i| i > 0 && text.as_bytes()[i - 1] == b'\r');
        let lines = text
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
            .collect();
        Self { lines, crlf }
    }

    /// Nombre de lignes, au moins une.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Texte d'une ligne, sans fin de ligne (vide si elle n'existe pas).
    pub fn line(&self, index: usize) -> &str {
        self.lines.get(index).map_or("", String::as_str)
    }

    /// Texte complet, avec les fins de ligne d'origine.
    pub fn to_text(&self) -> String {
        self.lines.join(if self.crlf { "\r\n" } else { "\n" })
    }

    /// Fin du texte.
    pub fn end(&self) -> Position {
        let line = self.lines.len() - 1;
        Position::new(line, self.lines[line].len())
    }

    /// Fin de la ligne `line`.
    pub fn line_end(&self, line: usize) -> Position {
        let line = line.min(self.lines.len() - 1);
        Position::new(line, self.lines[line].len())
    }

    /// Ramène `p` dans le texte, sur une frontière de caractère.
    pub fn clamp(&self, p: Position) -> Position {
        if p.line >= self.lines.len() {
            return self.end();
        }
        let line = &self.lines[p.line];
        let mut column = p.column.min(line.len());
        while !line.is_char_boundary(column) {
            column -= 1;
        }
        Position::new(p.line, column)
    }

    /// Ramène la plage dans le document.
    pub fn clamp_range(&self, r: Range) -> Range {
        Range::new(self.clamp(r.start), self.clamp(r.end))
    }

    /// Texte de `range`, lignes séparées par `\n`.
    pub fn slice(&self, range: Range) -> String {
        let Range { start, end } = self.clamp_range(range);
        if start.line == end.line {
            return self.lines[start.line][start.column..end.column].to_string();
        }
        let mut out = self.lines[start.line][start.column..].to_string();
        for l in &self.lines[start.line + 1..end.line] {
            out.push('\n');
            out.push_str(l);
        }
        out.push('\n');
        out.push_str(&self.lines[end.line][..end.column]);
        out
    }

    /// Remplace `range` par `text` et renvoie le changement effectué.
    pub fn replace(&mut self, range: Range, text: &str) -> Change {
        let range = self.clamp_range(range);
        let inserted = if text.contains('\r') {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text.to_string()
        };
        let removed = self.slice(range);
        let Range { start, end } = range;
        if start.line == end.line && !inserted.contains('\n') {
            self.lines[start.line].replace_range(start.column..end.column, &inserted);
        } else {
            let mut block = self.lines[start.line][..start.column].to_string();
            block.push_str(&inserted);
            block.push_str(&self.lines[end.line][end.column..]);
            self.lines
                .splice(start.line..=end.line, block.split('\n').map(str::to_string));
        }
        Change {
            start,
            removed,
            inserted,
        }
    }
}
