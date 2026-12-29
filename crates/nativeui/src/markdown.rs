//! Markdown rendu avec des contrôles natifs (pas de moteur web).
//!
//! [`parse`] découpe le texte en blocs (titres, paragraphes, listes, blocs
//! de code, citations, tableaux, filets) dont le texte est réduit à des
//! [`TextSpan`] (gras, italique, code, barré, liens). [`Markdown`] dessine
//! ces blocs avec des widgets NativeUI : [`RichText`] pour le texte,
//! cartes pour le code, grilles pour les tableaux.
//!
//! Le texte peut arriver par morceaux (réponse d'un modèle en flux) : un bloc
//! de code non fermé va jusqu'à la fin, et [`Markdown::set_markdown`] ne
//! recrée que les blocs qui ont changé.

use std::cell::RefCell;
use std::rc::Rc;

use nativeui_platform::{
    Align, ButtonStyle, Margins, Prop, StandardIcon, TextSpan, TextStyle, Tone, WidgetId,
};

use crate::layout::{GridLayout, HBoxLayout, VBoxLayout};
use crate::widget::{ctx, Widget, WidgetExt};
use crate::widgets::{Label, PushButton, RichText, Separator};
use nativeui_core::Signal;

// ── Modèle ──────────────────────────────────────────────────────────────

/// Bloc de Markdown.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Block {
    /// Paragraphe.
    Paragraph(Vec<TextSpan>),
    /// Titre de niveau 1 à 6.
    Heading(u8, Vec<TextSpan>),
    /// Liste : numéro de départ pour une liste numérotée ; chaque élément
    /// contient des blocs.
    /// Liste ; `start` est le premier numéro, `None` pour des puces.
    #[allow(missing_docs)]
    List {
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    /// Bloc de code : langage annoncé (peut être vide), texte.
    /// Bloc de code.
    #[allow(missing_docs)]
    Code { language: String, code: String },
    /// Citation.
    Quote(Vec<Block>),
    /// Trait horizontal.
    Rule,
    /// Tableau.
    #[allow(missing_docs)]
    Table {
        header: Vec<Vec<TextSpan>>,
        rows: Vec<Vec<Vec<TextSpan>>>,
    },
}

/// Découpe un texte Markdown en blocs.
pub fn parse(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    parse_lines(&lines)
}

fn indent_of(line: &str) -> usize {
    let mut n = 0;
    for c in line.chars() {
        match c {
            ' ' => n += 1,
            '\t' => n += 4 - n % 4,
            _ => break,
        }
    }
    n
}

/// Retire jusqu'à `n` colonnes d'indentation.
fn dedent(line: &str, n: usize) -> &str {
    let mut col = 0;
    for (i, c) in line.char_indices() {
        if col >= n {
            return &line[i..];
        }
        match c {
            ' ' => col += 1,
            '\t' => col += 4 - col % 4,
            _ => return &line[i..],
        }
    }
    ""
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// Ouverture de bloc de code : (marque, langage).
fn fence(line: &str) -> Option<(String, String)> {
    if indent_of(line) > 3 {
        return None;
    }
    let t = line.trim_start();
    let ch = t.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let n = t.chars().take_while(|&c| c == ch).count();
    if n < 3 {
        return None;
    }
    let info = t[n..].trim();
    if ch == '`' && info.contains('`') {
        return None;
    }
    Some((
        t[..n].to_string(),
        info.split_whitespace().next().unwrap_or("").to_string(),
    ))
}

fn heading(line: &str) -> Option<(u8, &str)> {
    if indent_of(line) > 3 {
        return None;
    }
    let t = line.trim_start();
    let n = t.chars().take_while(|&c| c == '#').count();
    if n == 0 || n > 6 {
        return None;
    }
    let rest = &t[n..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let rest = rest.trim();
    // « ## Titre ## » : les dièses de fin sont décoratifs.
    let rest = rest.trim_end_matches('#').trim_end();
    Some((n as u8, rest))
}

fn is_rule(line: &str) -> bool {
    if indent_of(line) > 3 {
        return false;
    }
    let t: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 3
        && (t.chars().all(|c| c == '-')
            || t.chars().all(|c| c == '*')
            || t.chars().all(|c| c == '_'))
}

/// Élément de liste : (indentation, numéro, colonne du contenu, contenu).
fn list_item(line: &str) -> Option<(usize, Option<u64>, usize, &str)> {
    let indent = indent_of(line);
    let t = line.trim_start();
    let (marker_len, number) = if t.starts_with(['-', '*', '+']) {
        (1, None)
    } else {
        let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 || digits > 9 || !t[digits..].starts_with(['.', ')']) {
            return None;
        }
        (digits + 1, t[..digits].parse().ok())
    };
    let after = &t[marker_len..];
    if !after.is_empty() && !after.starts_with([' ', '\t']) {
        return None;
    }
    let content = after.trim_start();
    let spaces = after.len() - content.len();
    // Contenu à plus de 4 espaces du marqueur : une seule espace compte.
    let gap = if spaces > 4 || content.is_empty() {
        1
    } else {
        spaces
    };
    Some((indent, number, indent + marker_len + gap, content))
}

fn table_cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cur.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

fn is_table_separator(line: &str) -> bool {
    let t = line.trim();
    t.contains('-') && t.contains('|')
        || t.starts_with(":-")
        || t.starts_with("--") && table_cells(t).len() > 1 && t.contains('|')
}

fn starts_block(line: &str) -> bool {
    fence(line).is_some()
        || heading(line).is_some()
        || is_rule(line)
        || line.trim_start().starts_with('>')
        || list_item(line).is_some()
}

fn parse_lines(lines: &[&str]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if is_blank(line) {
            i += 1;
            continue;
        }
        if let Some((mark, language)) = fence(line) {
            let indent = indent_of(line);
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() {
                let l = lines[i];
                let t = l.trim();
                if t.starts_with(&mark)
                    && t.chars().all(|c| c == mark.chars().next().unwrap_or('`'))
                {
                    i += 1;
                    break;
                }
                code.push(dedent(l, indent));
                i += 1;
            }
            out.push(Block::Code {
                language,
                code: code.join("\n"),
            });
            continue;
        }
        if let Some((level, text)) = heading(line) {
            out.push(Block::Heading(level, inline(text)));
            i += 1;
            continue;
        }
        if is_rule(line)
            && list_item(line).is_none_or(|_| {
                line.trim()
                    .chars()
                    .all(|c| c == '-' || c == '_' || c == ' ')
            })
        {
            out.push(Block::Rule);
            i += 1;
            continue;
        }
        if line.trim_start().starts_with('>') {
            let mut inner = Vec::new();
            while i < lines.len() && !is_blank(lines[i]) {
                let t = lines[i].trim_start();
                match t.strip_prefix('>') {
                    Some(rest) => inner.push(rest.strip_prefix(' ').unwrap_or(rest)),
                    None if !starts_block(lines[i]) => inner.push(lines[i]),
                    None => break,
                }
                i += 1;
            }
            out.push(Block::Quote(parse_lines(&inner)));
            continue;
        }
        if let Some((indent, number, _, _)) = list_item(line) {
            let ordered = number.is_some();
            let mut items: Vec<Vec<Block>> = Vec::new();
            while i < lines.len() {
                let Some((ind, num, content_col, first)) = list_item(lines[i]) else {
                    break;
                };
                if ind != indent && !(ind < indent + 2 && ind + 2 > indent)
                    || num.is_some() != ordered
                {
                    break;
                }
                let mut body: Vec<&str> = vec![first];
                i += 1;
                // Lignes de l'élément : plus indentées que son marqueur, ou
                // suite de paragraphe (« paresseuse ») ; une ligne vide garde
                // l'élément ouvert si la suivante est indentée.
                while i < lines.len() {
                    let l = lines[i];
                    if is_blank(l) {
                        let next = lines[i + 1..].iter().find(|l| !is_blank(l));
                        match next {
                            Some(n) if indent_of(n) > indent => {
                                body.push("");
                                i += 1;
                                continue;
                            }
                            _ => break,
                        }
                    }
                    let li = indent_of(l);
                    if li > indent {
                        body.push(dedent(l, content_col.min(li)));
                        i += 1;
                    } else if !starts_block(l) && !body.last().is_some_and(|b| b.is_empty()) {
                        body.push(l.trim_start());
                        i += 1;
                    } else {
                        break;
                    }
                }
                items.push(parse_lines(&body));
                // Lignes vides entre deux éléments de la même liste.
                let mut j = i;
                while j < lines.len() && is_blank(lines[j]) {
                    j += 1;
                }
                if j < lines.len()
                    && list_item(lines[j])
                        .is_some_and(|(ind, n, _, _)| ind == indent && n.is_some() == ordered)
                {
                    i = j;
                }
            }
            out.push(Block::List {
                start: if ordered {
                    Some(number.unwrap_or(1))
                } else {
                    None
                },
                items,
            });
            continue;
        }
        if line.contains('|')
            && i + 1 < lines.len()
            && is_table_separator(lines[i + 1])
            && table_cells(lines[i + 1]).iter().all(|c| {
                let c = c.trim().trim_matches(':');
                !c.is_empty() && c.chars().all(|x| x == '-')
            })
        {
            let header = table_cells(line).iter().map(|c| inline(c)).collect();
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() && lines[i].contains('|') && !is_blank(lines[i]) {
                rows.push(table_cells(lines[i]).iter().map(|c| inline(c)).collect());
                i += 1;
            }
            out.push(Block::Table { header, rows });
            continue;
        }
        // Paragraphe : jusqu'à une ligne vide ou un autre bloc.
        let mut para = vec![line.trim()];
        i += 1;
        while i < lines.len() && !is_blank(lines[i]) && !starts_block(lines[i]) {
            para.push(lines[i].trim());
            i += 1;
        }
        // Les retours à la ligne sont gardés (texte des modèles, adresses).
        out.push(Block::Paragraph(inline(&para.join("\n"))));
    }
    out
}

// ── Texte en ligne ──────────────────────────────────────────────────────

#[derive(Clone, Copy, Default)]
struct Style {
    bold: bool,
    italic: bool,
    strike: bool,
}

/// Réduit le texte d'un bloc à des morceaux mis en forme.
pub fn inline(text: &str) -> Vec<TextSpan> {
    let mut out = Vec::new();
    inline_into(text, Style::default(), None, &mut out);
    merge(out)
}

fn push(out: &mut Vec<TextSpan>, text: &str, st: Style, link: Option<&str>) {
    if text.is_empty() {
        return;
    }
    out.push(TextSpan {
        text: text.to_string(),
        bold: st.bold,
        italic: st.italic,
        strike: st.strike,
        code: false,
        link: link.map(String::from),
    });
}

/// Fusionne les morceaux voisins de même forme.
fn merge(spans: Vec<TextSpan>) -> Vec<TextSpan> {
    let mut out: Vec<TextSpan> = Vec::with_capacity(spans.len());
    for s in spans {
        match out.last_mut() {
            Some(l)
                if l.bold == s.bold
                    && l.italic == s.italic
                    && l.code == s.code
                    && l.strike == s.strike
                    && l.link == s.link =>
            {
                l.text.push_str(&s.text)
            }
            _ => out.push(s),
        }
    }
    out
}

/// Fermeture de `delim` après `from` : pas précédée d'une espace, et pour
/// `_`, pas suivie d'une lettre (mots_composés).
fn closing(s: &str, from: usize, delim: &str) -> Option<usize> {
    let mut k = from;
    while let Some(p) = s[k..].find(delim) {
        let at = k + p;
        let before = s[..at].chars().next_back();
        let after = s[at + delim.len()..].chars().next();
        let ok = at > from
            && before.is_some_and(|c| !c.is_whitespace())
            && !(delim.starts_with('_') && after.is_some_and(|c| c.is_alphanumeric()))
            // « **gras** » : un « * » seul ne ferme pas sur un « ** ».
            && !(delim == "*" && (after == Some('*') || before == Some('*')) && !s[at..].starts_with("***"));
        // Un code en ligne à l'intérieur n'est pas coupé.
        if ok {
            return Some(at);
        }
        k = at + delim.len().max(1);
        if k >= s.len() {
            break;
        }
    }
    None
}

fn inline_into(s: &str, st: Style, link: Option<&str>, out: &mut Vec<TextSpan>) {
    let mut plain = String::new();
    let mut i = 0;
    let flush = |plain: &mut String, out: &mut Vec<TextSpan>| {
        push(out, plain, st, link);
        plain.clear();
    };
    while i < s.len() {
        let rest = &s[i..];
        let c = rest.chars().next().unwrap_or(' ');
        // Échappement.
        if c == '\\' {
            if let Some(n) = rest[1..].chars().next() {
                if n.is_ascii_punctuation() {
                    plain.push(n);
                    i += 1 + n.len_utf8();
                    continue;
                }
            }
        }
        // Code en ligne : même nombre d'accents graves pour fermer.
        if c == '`' {
            let n = rest.chars().take_while(|&c| c == '`').count();
            let mark = &rest[..n];
            if let Some(end) = rest[n..].find(mark) {
                let code = &rest[n..n + end];
                let code = if code.len() >= 2
                    && code.starts_with(' ')
                    && code.ends_with(' ')
                    && code.trim() != ""
                {
                    &code[1..code.len() - 1]
                } else {
                    code
                };
                flush(&mut plain, out);
                out.push(TextSpan {
                    text: code.replace('\n', " "),
                    code: true,
                    bold: st.bold,
                    italic: st.italic,
                    strike: st.strike,
                    link: link.map(String::from),
                });
                i += n + end + n;
                continue;
            }
            plain.push_str(mark);
            i += n;
            continue;
        }
        // Lien [texte](adresse).
        if c == '[' && link.is_none() {
            if let Some(close) = matching_bracket(rest) {
                if rest[close + 1..].starts_with('(') {
                    if let Some(end) = rest[close + 2..].find(')') {
                        let target = rest[close + 2..close + 2 + end].trim();
                        let target = target
                            .split_whitespace()
                            .next()
                            .unwrap_or("")
                            .trim_matches(['<', '>']);
                        flush(&mut plain, out);
                        inline_into(&rest[1..close], st, Some(target), out);
                        i += close + 3 + end;
                        continue;
                    }
                }
            }
        }
        // Lien automatique <https://…> ou adresse nue.
        if c == '<' {
            if let Some(end) = rest.find('>') {
                let inner = &rest[1..end];
                if (inner.starts_with("http://") || inner.starts_with("https://"))
                    && !inner.contains(' ')
                {
                    flush(&mut plain, out);
                    push(out, inner, st, Some(inner));
                    i += end + 1;
                    continue;
                }
            }
        }
        if link.is_none()
            && (rest.starts_with("https://") || rest.starts_with("http://"))
            && plain
                .chars()
                .next_back()
                .is_none_or(|p| !p.is_alphanumeric())
        {
            let end = rest
                .find(|c: char| c.is_whitespace() || c == '<' || c == '>')
                .unwrap_or(rest.len());
            let url = rest[..end].trim_end_matches(['.', ',', ';', ':', ')', '!', '?', '\'', '"']);
            flush(&mut plain, out);
            push(out, url, st, Some(url));
            i += url.len();
            continue;
        }
        // Emphase : ***, **, __, ~~, *, _.
        let mut matched = false;
        for (delim, set) in [
            ("***", 3u8),
            ("**", 1),
            ("__", 1),
            ("~~", 4),
            ("*", 2),
            ("_", 2),
        ] {
            if !rest.starts_with(delim) {
                continue;
            }
            let after = rest[delim.len()..].chars().next();
            if after.is_none_or(char::is_whitespace) {
                break;
            }
            // « _ » au milieu d'un mot (nom_de_variable) : texte.
            if delim.starts_with('_')
                && plain
                    .chars()
                    .next_back()
                    .is_some_and(|p| p.is_alphanumeric())
            {
                break;
            }
            if let Some(end) = closing(rest, delim.len(), delim) {
                let mut inner = st;
                match set {
                    1 => inner.bold = true,
                    2 => inner.italic = true,
                    3 => {
                        inner.bold = true;
                        inner.italic = true;
                    }
                    _ => inner.strike = true,
                }
                flush(&mut plain, out);
                inline_into(&rest[delim.len()..end], inner, link, out);
                i += end + delim.len();
                matched = true;
            }
            break;
        }
        if matched {
            continue;
        }
        if rest.starts_with("<br>") || rest.starts_with("<br/>") || rest.starts_with("<br />") {
            plain.push('\n');
            i += rest.find('>').unwrap_or(0) + 1;
            continue;
        }
        plain.push(c);
        i += c.len_utf8();
    }
    flush(&mut plain, out);
}

fn matching_bracket(s: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            '\n' if depth > 0 && s[..i].ends_with('\n') => return None,
            _ => {}
        }
    }
    None
}

/// Texte brut d'un Markdown (copie sans balises).
pub fn plain_text(blocks: &[Block]) -> String {
    fn spans(s: &[TextSpan]) -> String {
        TextSpan::concat(s)
    }
    let mut out = Vec::new();
    for b in blocks {
        out.push(match b {
            Block::Paragraph(s) | Block::Heading(_, s) => spans(s),
            Block::List { start, items } => items
                .iter()
                .enumerate()
                .map(|(i, it)| {
                    let mark = start
                        .map(|n| format!("{}.", n + i as u64))
                        .unwrap_or_else(|| "•".into());
                    format!("{mark} {}", plain_text(it).replace('\n', "\n   "))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Block::Code { code, .. } => code.clone(),
            Block::Quote(b) => plain_text(b),
            Block::Rule => "———".into(),
            Block::Table { header, rows } => std::iter::once(header)
                .chain(rows)
                .map(|r| r.iter().map(|c| spans(c)).collect::<Vec<_>>().join("\t"))
                .collect::<Vec<_>>()
                .join("\n"),
        });
    }
    out.join("\n\n")
}

// ── Widget ──────────────────────────────────────────────────────────────

/// Action sur un bloc de code : (identifiant de l'action, code).
pub type CodeAction = (String, String);

struct Rendered {
    block: Block,
    root: WidgetId,
    /// Texte modifiable sur place (paragraphe, titre, code).
    text: Option<RichText>,
    /// Code du bloc (copie, actions).
    code: Option<Rc<RefCell<String>>>,
}

struct State {
    blocks: Vec<Rendered>,
    actions: Vec<(String, String, Option<StandardIcon>)>,
    tone: Tone,
}

/// Markdown dessiné avec des widgets natifs.
#[derive(Clone)]
pub struct Markdown {
    root: VBoxLayout,
    state: Rc<RefCell<State>>,
    code_action: Signal<CodeAction>,
}

impl Default for Markdown {
    fn default() -> Self {
        Self::new()
    }
}

impl Markdown {
    /// Texte vide.
    pub fn new() -> Self {
        let root = VBoxLayout::with_spacing(6);
        root.add_class("markdown");
        Self {
            root,
            state: Rc::new(RefCell::new(State {
                blocks: Vec::new(),
                actions: vec![("copy".into(), "Copier".into(), Some(StandardIcon::Copy))],
                tone: Tone::Neutral,
            })),
            code_action: Signal::new(),
        }
    }

    /// Boutons des blocs de code : (identifiant, titre, icône). « copy »
    /// copie aussi le code dans le presse-papiers. À régler avant le texte.
    pub fn set_code_actions(&self, actions: Vec<(String, String, Option<StandardIcon>)>) {
        self.state.borrow_mut().actions = actions;
        let text = self.text_blocks();
        self.clear();
        self.render(text);
    }

    /// Bouton d'un bloc de code cliqué : (action, code).
    pub fn code_action(&self) -> &Signal<CodeAction> {
        &self.code_action
    }

    /// Ton du texte (`Dim` pour un texte secondaire).
    pub fn set_tone(&self, tone: Tone) {
        self.state.borrow_mut().tone = tone;
        let text = self.text_blocks();
        self.clear();
        self.render(text);
    }

    /// Remplace le contenu ; seuls les blocs modifiés sont recréés.
    pub fn set_markdown(&self, text: &str) {
        self.render(parse(text));
    }

    /// Blocs affichés.
    pub fn blocks(&self) -> Vec<Block> {
        self.text_blocks()
    }

    fn text_blocks(&self) -> Vec<Block> {
        self.state
            .borrow()
            .blocks
            .iter()
            .map(|r| r.block.clone())
            .collect()
    }

    fn clear(&self) {
        let c = ctx();
        for r in self.state.borrow_mut().blocks.drain(..) {
            c.destroy(r.root);
        }
    }

    fn render(&self, blocks: Vec<Block>) {
        let c = ctx();
        let mut st = self.state.borrow_mut();
        // Blocs identiques en tête : gardés.
        let same = st
            .blocks
            .iter()
            .zip(&blocks)
            .take_while(|(r, b)| r.block == **b)
            .count();
        let mut i = same;
        // Premier bloc différent de même nature : mis à jour sur place (texte
        // qui s'allonge pendant une réponse en flux).
        if let (Some(r), Some(b)) = (st.blocks.get_mut(i), blocks.get(i)) {
            let in_place = match (&r.block, b) {
                (Block::Paragraph(_), Block::Paragraph(s)) => {
                    r.text.as_ref().map(|t| t.set_spans(s.clone())).is_some()
                }
                (Block::Heading(a, _), Block::Heading(l, s)) if a == l => {
                    r.text.as_ref().map(|t| t.set_spans(s.clone())).is_some()
                }
                (Block::Code { language: a, .. }, Block::Code { language: l, code }) if a == l => {
                    if let (Some(t), Some(cell)) = (&r.text, &r.code) {
                        t.set_spans(vec![TextSpan::plain(code.clone())]);
                        *cell.borrow_mut() = code.clone();
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            };
            if in_place {
                r.block = b.clone();
                i += 1;
            }
        }
        for r in st.blocks.drain(i..) {
            c.destroy(r.root);
        }
        let actions = st.actions.clone();
        let tone = st.tone;
        drop(st);
        for b in &blocks[i.min(blocks.len())..] {
            let r = self.build(b, &actions, tone, 0);
            self.root.add_widget(&WidgetRef(r.root));
            self.state.borrow_mut().blocks.push(r);
        }
    }

    fn build(
        &self,
        b: &Block,
        actions: &[(String, String, Option<StandardIcon>)],
        tone: Tone,
        depth: usize,
    ) -> Rendered {
        match b {
            Block::Paragraph(spans) => {
                let t = RichText::new();
                t.set_spans(spans.clone());
                t.set_tone(tone);
                Rendered {
                    block: b.clone(),
                    root: t.widget_id(),
                    text: Some(t),
                    code: None,
                }
            }
            Block::Heading(level, spans) => {
                let t = RichText::new();
                t.set_spans(spans.clone());
                t.set_text_style(if *level <= 2 {
                    TextStyle::Heading
                } else {
                    TextStyle::Strong
                });
                t.set_tone(tone);
                t.add_class("md-heading");
                t.add_class(&format!("md-h{level}"));
                Rendered {
                    block: b.clone(),
                    root: t.widget_id(),
                    text: Some(t),
                    code: None,
                }
            }
            Block::Rule => {
                let s = Separator::new();
                Rendered {
                    block: b.clone(),
                    root: s.widget_id(),
                    text: None,
                    code: None,
                }
            }
            Block::Code { language, code } => {
                let card = VBoxLayout::with_spacing(2);
                card.add_class("md-code");
                ctx().set(
                    card.widget_id(),
                    Prop::Margins(Margins {
                        left: 8,
                        top: 4,
                        right: 4,
                        bottom: 6,
                    }),
                );
                let head = HBoxLayout::with_spacing(2);
                let lang = Label::styled(language, TextStyle::Caption);
                lang.set_tone(Tone::Dim);
                head.add_widget(&lang);
                head.add_stretch();
                let cell = Rc::new(RefCell::new(code.clone()));
                for (id, title, icon) in actions {
                    let btn = match icon {
                        Some(i) => PushButton::with_icon(*i, ""),
                        None => PushButton::new(title),
                    };
                    btn.set_style(ButtonStyle::Flat);
                    btn.set_compact(true);
                    btn.set_tool_tip(title);
                    let (sig, id, cell) = (self.code_action.clone(), id.clone(), cell.clone());
                    btn.clicked().connect(move |_| {
                        let code = cell.borrow().clone();
                        if id == "copy" {
                            if let Err(e) = crate::clipboard::set_text(&code) {
                                eprintln!("NativeUI : copie impossible : {e}");
                            }
                        }
                        sig.emit(&(id.clone(), code));
                    });
                    head.add_widget(&btn);
                }
                card.add_widget(&head);
                let t = RichText::new();
                t.set_text_style(TextStyle::Monospace);
                t.set_spans(vec![TextSpan::plain(code.clone())]);
                t.add_class("md-code-text");
                card.add_widget(&t);
                Rendered {
                    block: b.clone(),
                    root: card.widget_id(),
                    text: Some(t),
                    code: Some(cell),
                }
            }
            Block::Quote(inner) => {
                let q = VBoxLayout::with_spacing(4);
                q.add_class("md-quote");
                ctx().set(
                    q.widget_id(),
                    Prop::Margins(Margins {
                        left: 12,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    }),
                );
                for b in inner {
                    let r = self.build(b, actions, Tone::Dim, depth);
                    q.add_widget(&WidgetRef(r.root));
                }
                Rendered {
                    block: b.clone(),
                    root: q.widget_id(),
                    text: None,
                    code: None,
                }
            }
            Block::List { start, items } => {
                let list = VBoxLayout::with_spacing(3);
                list.add_class("md-list");
                for (n, item) in items.iter().enumerate() {
                    let row = HBoxLayout::with_spacing(6);
                    let mark = match start {
                        Some(s) => format!("{}.", s + n as u64),
                        None if depth % 2 == 0 => "•".to_string(),
                        None => "◦".to_string(),
                    };
                    let m = Label::new(&mark);
                    m.set_tone(if tone == Tone::Dim {
                        Tone::Dim
                    } else {
                        Tone::Neutral
                    });
                    ctx().set(m.widget_id(), Prop::VAlign(Align::Start));
                    ctx().set(
                        m.widget_id(),
                        Prop::MinSize {
                            width: if start.is_some() { 16 } else { 8 },
                            height: 0,
                        },
                    );
                    m.add_class("md-list-marker");
                    row.add_widget(&m);
                    let body = VBoxLayout::with_spacing(3);
                    body.set_hexpand(true);
                    for b in item {
                        let r = self.build(b, actions, tone, depth + 1);
                        body.add_widget(&WidgetRef(r.root));
                    }
                    row.add_widget(&body);
                    list.add_widget(&row);
                }
                Rendered {
                    block: b.clone(),
                    root: list.widget_id(),
                    text: None,
                    code: None,
                }
            }
            Block::Table { header, rows } => {
                let g = GridLayout::new();
                g.set_horizontal_spacing(14);
                g.set_vertical_spacing(3);
                g.add_class("md-table");
                for (col, cell) in header.iter().enumerate() {
                    let t = RichText::new();
                    t.set_spans(cell.clone());
                    t.set_text_style(TextStyle::Strong);
                    g.add_widget(&t, 0, col as i32);
                }
                for (r, row) in rows.iter().enumerate() {
                    for (col, cell) in row.iter().enumerate().take(header.len().max(1)) {
                        let t = RichText::new();
                        t.set_spans(cell.clone());
                        t.set_tone(tone);
                        g.add_widget(&t, r as i32 + 1, col as i32);
                    }
                }
                Rendered {
                    block: b.clone(),
                    root: g.widget_id(),
                    text: None,
                    code: None,
                }
            }
        }
    }
}

/// Widget désigné par son identifiant (enfant d'un bloc).
struct WidgetRef(WidgetId);

impl Widget for WidgetRef {
    fn widget_id(&self) -> WidgetId {
        self.0
    }
}

impl Widget for Markdown {
    fn widget_id(&self) -> WidgetId {
        self.root.widget_id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> TextSpan {
        TextSpan::plain(t)
    }

    #[test]
    fn inline_emphasis_code_and_links() {
        let v = inline("Le **mot de passe** est *vérifié* par `PasswordPolicy` (voir [la doc](https://x.y/a_b)).");
        assert_eq!(v[0], s("Le "));
        assert_eq!(
            v[1],
            TextSpan {
                text: "mot de passe".into(),
                bold: true,
                ..Default::default()
            }
        );
        assert_eq!(
            v[3],
            TextSpan {
                text: "vérifié".into(),
                italic: true,
                ..Default::default()
            }
        );
        assert_eq!(
            v[5],
            TextSpan {
                text: "PasswordPolicy".into(),
                code: true,
                ..Default::default()
            }
        );
        assert_eq!(
            v[7],
            TextSpan {
                text: "la doc".into(),
                link: Some("https://x.y/a_b".into()),
                ..Default::default()
            }
        );
        assert_eq!(
            TextSpan::concat(&v),
            "Le mot de passe est vérifié par PasswordPolicy (voir la doc)."
        );
    }

    #[test]
    fn underscores_inside_words_and_unclosed_marks_stay_text() {
        assert_eq!(
            inline("nom_de_variable et 2 * 3 = 6"),
            vec![s("nom_de_variable et 2 * 3 = 6")]
        );
        assert_eq!(inline("**pas fermé"), vec![s("**pas fermé")]);
        assert_eq!(inline("\\*littéral\\*"), vec![s("*littéral*")]);
        assert_eq!(
            inline("a ~~b~~")[1],
            TextSpan {
                text: "b".into(),
                strike: true,
                ..Default::default()
            }
        );
        assert_eq!(
            inline("***x***")[0],
            TextSpan {
                text: "x".into(),
                bold: true,
                italic: true,
                ..Default::default()
            }
        );
    }

    #[test]
    fn bare_urls_become_links() {
        let v = inline("Voir https://example.org/page. Fin");
        assert_eq!(v[1].link.as_deref(), Some("https://example.org/page"));
        assert_eq!(TextSpan::concat(&v), "Voir https://example.org/page. Fin");
    }

    #[test]
    fn blocks_of_a_typical_model_answer() {
        let md = "Voici ce que fait **f** :\n\n1. **Vérification** : il compare.\n2. **Validation** :\n   * règle A\n   * règle B\n3. Fin.\n\n```java\nint x = 1;\n```\n\n> Attention.\n\n---\n## Titre";
        let b = parse(md);
        assert!(matches!(&b[0], Block::Paragraph(_)));
        let Block::List {
            start: Some(1),
            items,
        } = &b[1]
        else {
            panic!("{b:?}")
        };
        assert_eq!(items.len(), 3);
        // Sous-liste dans le deuxième élément.
        assert!(
            matches!(&items[1][1], Block::List { start: None, items } if items.len() == 2),
            "{:?}",
            items[1]
        );
        assert_eq!(
            b[2],
            Block::Code {
                language: "java".into(),
                code: "int x = 1;".into()
            }
        );
        assert!(matches!(&b[3], Block::Quote(q) if q.len() == 1));
        assert_eq!(b[4], Block::Rule);
        assert!(matches!(&b[5], Block::Heading(2, _)));
    }

    #[test]
    fn unclosed_code_fence_runs_to_the_end_while_streaming() {
        let b = parse("Texte\n```python\ndef f():\n    return 1");
        assert_eq!(
            b[1],
            Block::Code {
                language: "python".into(),
                code: "def f():\n    return 1".into()
            }
        );
    }

    #[test]
    fn tables_and_loose_lists() {
        let b = parse("| A | B |\n|---|:-:|\n| 1 | `x` |\n\n- un\n\n- deux\n");
        let Block::Table { header, rows } = &b[0] else {
            panic!("{b:?}")
        };
        assert_eq!(header.len(), 2);
        assert!(rows[0][1][0].code);
        assert!(
            matches!(&b[1], Block::List { items, .. } if items.len() == 2),
            "{b:?}"
        );
    }

    #[test]
    fn streaming_updates_only_touch_the_last_block() {
        use nativeui_core::testing::{presets, RecordingBackend};
        use nativeui_platform::{Mutation, WidgetKind};
        let b = RecordingBackend::new(presets::linux_gtk());
        let _app = crate::Application::with_backend("test", b.clone());
        let md = Markdown::new();
        md.set_markdown("Premier paragraphe.\n\nDeuxième en co");
        b.take_log();
        md.set_markdown("Premier paragraphe.\n\nDeuxième en cours **de** frappe");
        let log = b.take_log();
        // Aucun widget créé ni détruit : le texte du deuxième paragraphe change.
        assert!(
            !log.iter()
                .any(|m| matches!(m, Mutation::Create { .. } | Mutation::Destroy { .. })),
            "{log:?}"
        );
        assert_eq!(
            log.iter()
                .filter(|m| matches!(
                    m,
                    Mutation::Set {
                        prop: Prop::Spans(_),
                        ..
                    }
                ))
                .count(),
            1
        );
        // Un bloc de code qui arrive : seul lui est créé.
        md.set_markdown(
            "Premier paragraphe.\n\nDeuxième en cours **de** frappe\n\n```rust\nfn main() {",
        );
        let log = b.take_log();
        assert!(log.iter().any(|m| matches!(
            m,
            Mutation::Create {
                kind: WidgetKind::RichText,
                ..
            }
        )));
        assert!(!log.iter().any(|m| matches!(m, Mutation::Destroy { .. })));
        md.set_markdown(
            "Premier paragraphe.\n\nDeuxième en cours **de** frappe\n\n```rust\nfn main() {}\n```",
        );
        let log = b.take_log();
        assert!(
            !log.iter().any(|m| matches!(m, Mutation::Create { .. })),
            "{log:?}"
        );
        assert_eq!(md.blocks().len(), 3);
        // Bouton « Copier » du bloc de code.
        let got = Rc::new(RefCell::new(Vec::new()));
        let g = got.clone();
        md.code_action()
            .connect(move |a| g.borrow_mut().push(a.clone()));
        let button = md_buttons(&b, &md);
        b.fire(nativeui_platform::UiEvent::Clicked(button));
        assert_eq!(
            got.borrow()[0],
            ("copy".to_string(), "fn main() {}".to_string())
        );
    }

    fn md_buttons(_b: &nativeui_core::testing::RecordingBackend, md: &Markdown) -> WidgetId {
        fn walk(id: WidgetId) -> Option<WidgetId> {
            if ctx().kind(id) == Some(nativeui_platform::WidgetKind::Button) {
                return Some(id);
            }
            ctx().children(id).into_iter().find_map(walk)
        }
        walk(md.widget_id()).expect("bouton")
    }

    #[test]
    fn plain_text_keeps_list_markers() {
        let b = parse("- a\n- **b**");
        assert_eq!(plain_text(&b), "• a\n• b");
    }
}
