//! Lecture d'une vue `.nuiv` sans perte : chaque élément garde sa place dans
//! le texte, et une faute n'empêche pas de lire le reste.
//!
//! La bibliothèque `nativeui` a son propre lecteur, qui s'arrête à la
//! première faute ; les tests vérifient que les deux acceptent les mêmes vues.

use std::ops::Range;

/// Attribut, avec sa place dans le texte.
#[derive(Clone, Debug, PartialEq)]
pub struct Attribute {
    /// Nom, préfixe compris (`on:click`).
    pub name: String,
    /// Valeur, entités remplacées.
    pub value: String,
    /// `nom="valeur"`.
    pub span: Range<usize>,
    /// Entre les guillemets.
    pub value_span: Range<usize>,
}

/// Élément, avec sa place dans le texte.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Balise.
    pub name: String,
    /// Place de la balise ouvrante, `<` et `>` compris.
    pub open: Range<usize>,
    /// Place du nom dans la balise ouvrante.
    pub name_span: Range<usize>,
    /// Place de `</Nom>` ; `None` pour `<Nom/>`.
    pub close: Option<Range<usize>>,
    /// Attributs.
    pub attrs: Vec<Attribute>,
    /// Éléments contenus.
    pub children: Vec<Node>,
    /// Texte contenu, blancs regroupés.
    pub text: String,
    /// Places des morceaux de texte qui ne sont pas des blancs.
    pub text_spans: Vec<Range<usize>>,
}

impl Node {
    /// Place de tout l'élément.
    pub fn span(&self) -> Range<usize> {
        self.open.start..self.close.as_ref().map_or(self.open.end, |c| c.end)
    }

    /// Attribut de ce nom.
    pub fn attribute(&self, name: &str) -> Option<&Attribute> {
        self.attrs.iter().find(|a| a.name == name)
    }

    /// Valeur d'un attribut.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attribute(name).map(|a| a.value.as_str())
    }

    /// Parcourt l'élément et ses descendants, avec leur chemin.
    pub fn walk<'a>(&'a self, f: &mut impl FnMut(&[usize], &'a Node, Option<&'a Node>)) {
        fn go<'a>(n: &'a Node, parent: Option<&'a Node>, path: &mut Vec<usize>, f: &mut impl FnMut(&[usize], &'a Node, Option<&'a Node>)) {
            f(path, n, parent);
            for (i, c) in n.children.iter().enumerate() {
                path.push(i);
                go(c, Some(n), path, f);
                path.pop();
            }
        }
        go(self, None, &mut Vec::new(), f);
    }
}

/// Faute de syntaxe.
#[derive(Clone, Debug, PartialEq)]
pub struct SyntaxError {
    /// Place de la faute.
    pub span: Range<usize>,
    /// Explication.
    pub message: String,
}

/// Vue lue depuis son texte.
#[derive(Clone, Debug)]
pub struct Document {
    /// Texte d'origine.
    pub text: String,
    /// Élément racine ; `None` si le texte n'en contient pas.
    pub root: Option<Node>,
    /// Fautes, dans l'ordre du texte.
    pub errors: Vec<SyntaxError>,
    /// Places des commentaires.
    pub comments: Vec<Range<usize>>,
}

/// Plus profond, une vue est refusée : la pile y passerait.
const MAX_DEPTH: usize = 200;

impl Document {
    /// Lit une vue. Les fautes sont dans [`Document::errors`].
    pub fn parse(text: &str) -> Document {
        let mut p = Parser { src: text, i: 0, errors: Vec::new(), comments: Vec::new() };
        let mut root = None;
        loop {
            p.misc();
            if p.at_end() {
                break;
            }
            let start = p.i;
            if p.starts("</") || !p.starts("<") {
                p.i += 1;
                while !p.at_end() && p.peek() != Some(b'<') {
                    p.i += 1;
                }
                p.error(start..p.i, "élément attendu");
                continue;
            }
            let el = p.element(0);
            if root.is_none() {
                root = Some(el);
            } else {
                p.error(el.open, "une vue n'a qu'un élément racine");
            }
        }
        if root.is_none() && p.errors.is_empty() {
            p.error(text.len()..text.len(), "vue vide : un élément est attendu");
        }
        p.errors.sort_by_key(|e| e.span.start);
        Document { text: text.into(), root, errors: p.errors, comments: p.comments }
    }

    /// Élément désigné par son chemin : `[]` la racine, `[0, 2]` le troisième
    /// enfant de son premier enfant.
    pub fn node(&self, path: &[usize]) -> Option<&Node> {
        path.iter().try_fold(self.root.as_ref()?, |n, i| n.children.get(*i))
    }

    /// Chemin de l'élément le plus profond à cette place du texte.
    pub fn path_at(&self, offset: usize) -> Option<Vec<usize>> {
        let mut n = self.root.as_ref().filter(|n| n.span().contains(&offset))?;
        let mut path = Vec::new();
        while let Some(i) = n.children.iter().position(|c| c.span().contains(&offset)) {
            path.push(i);
            n = &n.children[i];
        }
        Some(path)
    }

    /// Chemin de l'élément qui porte cet `id`.
    pub fn path_of_id(&self, id: &str) -> Option<Vec<usize>> {
        let mut found = None;
        self.root.as_ref()?.walk(&mut |path, n, _| {
            if found.is_none() && n.attr("id") == Some(id) {
                found = Some(path.to_vec());
            }
        });
        found
    }
}

struct Parser<'a> {
    src: &'a str,
    i: usize,
    errors: Vec<SyntaxError>,
    comments: Vec<Range<usize>>,
}

fn is_name(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b':')
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.i).copied()
    }
    fn at_end(&self) -> bool {
        self.i >= self.src.len()
    }
    fn starts(&self, p: &str) -> bool {
        self.src.as_bytes()[self.i.min(self.src.len())..].starts_with(p.as_bytes())
    }
    fn error(&mut self, span: Range<usize>, m: impl Into<String>) {
        // Au milieu d'un caractère, la place serait inutilisable.
        let mut end = span.end.min(self.src.len());
        while !self.src.is_char_boundary(end) {
            end += 1;
        }
        self.errors.push(SyntaxError { span: span.start..end, message: m.into() });
    }
    fn ws(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }
    fn until(&mut self, end: &str, what: &str) -> Range<usize> {
        let start = self.i;
        match self.src[self.i..].find(end) {
            Some(n) => self.i += n + end.len(),
            None => {
                self.i = self.src.len();
                self.error(start..start + 2, format!("{what} : « {end} » manque"));
            }
        }
        start..self.i
    }
    fn comment(&mut self) {
        let span = self.until("-->", "commentaire");
        self.comments.push(span);
    }
    fn misc(&mut self) {
        loop {
            self.ws();
            if self.starts("<!--") {
                self.comment();
            } else if self.starts("<?") {
                self.until("?>", "déclaration");
            } else {
                return;
            }
        }
    }
    fn name(&mut self) -> Range<usize> {
        let start = self.i;
        while self.peek().is_some_and(is_name) {
            self.i += 1;
        }
        start..self.i
    }

    /// Lit un élément ; `self.i` est sur `<`.
    fn element(&mut self, depth: usize) -> Node {
        let start = self.i;
        self.i += 1;
        let name_span = self.name();
        if name_span.is_empty() {
            self.error(start..start + 1, "nom d'élément attendu après « < »");
        }
        let mut el = Node {
            name: self.src[name_span.clone()].into(),
            open: start..self.i,
            name_span,
            close: None,
            attrs: Vec::new(),
            children: Vec::new(),
            text: String::new(),
            text_spans: Vec::new(),
        };
        let empty = self.attributes(&mut el);
        el.open.end = self.i;
        if empty {
            return el;
        }
        self.content(&mut el, depth);
        el
    }

    /// Lit la fin de la balise ouvrante ; vrai si l'élément s'arrête là.
    fn attributes(&mut self, el: &mut Node) -> bool {
        loop {
            self.ws();
            match self.peek() {
                Some(b'>') => {
                    self.i += 1;
                    return false;
                }
                Some(b'/') if self.starts("/>") => {
                    self.i += 2;
                    return true;
                }
                // Balise pas encore finie : la suite est un autre élément.
                None | Some(b'<') => {
                    self.error(el.open.start..self.i.min(el.name_span.end), format!("<{}> : « > » manque", el.name));
                    return true;
                }
                Some(c) if is_name(c) => self.attribute(el),
                Some(_) => {
                    let start = self.i;
                    while self.peek().is_some_and(|c| !c.is_ascii_whitespace() && !matches!(c, b'<' | b'>' | b'/') && !is_name(c)) {
                        self.i += 1;
                    }
                    self.i = self.i.max(start + 1);
                    self.error(start..self.i, "attribut attendu");
                }
            }
        }
    }

    fn attribute(&mut self, el: &mut Node) {
        let name = self.name();
        let text = self.src[name.clone()].to_string();
        let after = self.i;
        self.ws();
        if self.peek() != Some(b'=') {
            self.i = after;
            return self.error(name, format!("{text} : « = » et une valeur entre guillemets attendus"));
        }
        self.i += 1;
        self.ws();
        let quote = match self.peek() {
            Some(q @ (b'"' | b'\'')) => q,
            _ => return self.error(name, format!("{text} : valeur entre guillemets attendue")),
        };
        self.i += 1;
        let start = self.i;
        while self.peek().is_some_and(|c| c != quote) {
            self.i += 1;
        }
        let value_span = start..self.i;
        if self.at_end() {
            // Reprend à la ligne suivante : le reste de la vue reste lisible.
            self.i = start + self.src[start..].find('\n').unwrap_or(self.src.len() - start);
            return self.error(name, format!("{text} : guillemet non fermé"));
        }
        self.i += 1;
        if el.attribute(&text).is_some() {
            self.error(name.clone(), format!("attribut « {text} » en double"));
        }
        let value = match unescape(&self.src[value_span.clone()]) {
            Ok(v) => v,
            Err(m) => {
                self.error(value_span.clone(), m);
                self.src[value_span.clone()].into()
            }
        };
        el.attrs.push(Attribute { name: text, value, span: name.start..self.i, value_span });
    }

    fn content(&mut self, el: &mut Node, depth: usize) {
        let mut words: Vec<String> = Vec::new();
        loop {
            if self.at_end() {
                self.error(el.open.start..el.name_span.end, format!("<{}> n'est pas fermé", el.name));
                el.close = Some(self.i..self.i);
                break;
            }
            if self.starts("<!--") {
                self.comment();
            } else if self.starts("</") {
                let start = self.i;
                self.i += 2;
                let name = self.name();
                let name = self.src[name].to_string();
                if name != el.name {
                    // Sans doute la fin du parent : la balise lui est laissée.
                    self.error(el.open.start..el.name_span.end, format!("<{}> fermé par </{name}>", el.name));
                    if depth > 0 {
                        self.i = start;
                        el.close = Some(start..start);
                        break;
                    }
                }
                self.ws();
                if self.peek() == Some(b'>') {
                    self.i += 1;
                } else {
                    self.error(start..self.i, "« > » attendu");
                }
                el.close = Some(start..self.i);
                break;
            } else if self.peek() == Some(b'<') {
                if depth >= MAX_DEPTH {
                    self.error(self.i..self.i + 1, "vue trop profonde");
                    self.i = self.src.len();
                    el.close = Some(self.i..self.i);
                    break;
                }
                el.children.push(self.element(depth + 1));
            } else {
                let start = self.i;
                while self.peek().is_some_and(|c| c != b'<') {
                    self.i += 1;
                }
                let raw = &self.src[start..self.i];
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let from = start + (raw.len() - raw.trim_start().len());
                let span = from..from + trimmed.len();
                match unescape(trimmed) {
                    Ok(t) => words.extend(t.split_whitespace().map(String::from)),
                    Err(m) => self.error(span.clone(), m),
                }
                el.text_spans.push(span);
            }
        }
        el.text = words.join(" ");
    }
}

fn unescape(s: &str) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        let after = &rest[p + 1..];
        let end = after.find(';').ok_or("« & » s'écrit « &amp; »")?;
        let e = &after[..end];
        out.push(match e {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = e.strip_prefix('#').and_then(|n| match n.strip_prefix('x') {
                    Some(h) => u32::from_str_radix(h, 16).ok(),
                    None => n.parse().ok(),
                });
                code.and_then(char::from_u32).ok_or_else(|| format!("entité « &{e}; » inconnue (« & » s'écrit « &amp; »)"))?
            }
        });
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Écrit une valeur d'attribut, entre guillemets doubles.
pub fn escape_attribute(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            c => out.push(c),
        }
    }
    out
}

/// Écrit un texte entre deux balises.
pub fn escape_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_keeps_its_place() {
        let src = "<!-- été -->\n<VBox id=\"a\">\n  <Label text='é &amp; è'/>\n  <Button>Aller <!-- x --> loin</Button>\n</VBox>\n";
        let d = Document::parse(src);
        assert_eq!(d.errors, []);
        let root = d.root.as_ref().unwrap();
        assert_eq!(&src[root.span()], src[src.find("<VBox").unwrap()..].trim_end());
        let label = d.node(&[0]).unwrap();
        assert_eq!((label.attr("text"), &src[label.attrs[0].span.clone()]), (Some("é & è"), "text='é &amp; è'"));
        let b = d.node(&[1]).unwrap();
        assert_eq!((b.text.as_str(), b.text_spans.len()), ("Aller loin", 2));
        assert_eq!(&src[d.comments[1].clone()], "<!-- x -->");
        assert_eq!(d.path_at(src.find("Aller").unwrap()), Some(vec![1]));
        assert_eq!(d.path_of_id("a"), Some(vec![]));
    }

    #[test]
    fn a_view_being_typed_stays_readable() {
        let names = |src: &str| {
            let d = Document::parse(src);
            let mut v = Vec::new();
            d.root.unwrap().walk(&mut |_, n, _| v.push(n.name.clone()));
            (v.join(" "), d.errors.len())
        };
        assert_eq!(names("<VBox>\n  <Lab\n  <Button/>\n</VBox>"), ("VBox Lab Button".into(), 1));
        assert_eq!(names("<VBox>\n  <Label te\n  <Button/>\n</VBox>"), ("VBox Label Button".into(), 2));
        assert_eq!(names("<VBox><HBox><Label/></VBox>"), ("VBox HBox Label".into(), 1));
        assert_eq!(names("<VBox>\n<Label text=\"a\n<Button/>\n</VBox>"), ("VBox Label Button".into(), 2));
        assert_eq!(names("<VBox><"), ("VBox ".into(), 3));
    }

    #[test]
    fn no_text_makes_the_reader_fail() {
        let src = "<!-- é --><Wîndow a='&#233;' b=\"&é;\"><VBox>é<é/></VBox></Window><?x?>";
        let cuts: Vec<usize> = (0..=src.len()).filter(|i| src.is_char_boundary(*i)).collect();
        for &a in &cuts {
            for &b in cuts.iter().filter(|b| **b >= a) {
                let d = Document::parse(&src[a..b]);
                for e in &d.errors {
                    let _ = &d.text[e.span.clone()];
                }
            }
        }
        assert!(Document::parse(&"<VBox>".repeat(100_000)).errors.iter().any(|e| e.message.contains("profonde")));
    }

    #[test]
    fn written_values_are_read_back() {
        for v in ["a \"b\" <c> & d", "l'été\nfini", "&amp;"] {
            let d = Document::parse(&format!("<Label text=\"{}\"/>", escape_attribute(v)));
            assert_eq!(d.node(&[]).unwrap().attr("text"), Some(v));
        }
    }
}
