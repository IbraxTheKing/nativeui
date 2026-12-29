//! Lecture des vues `.nuiv` : un balisage à éléments et attributs (dans
//! l'esprit de XAML), réduit à ce dont une vue a besoin : éléments,
//! attributs entre guillemets, texte, commentaires `<!-- -->` et entités
//! `&lt; &gt; &amp; &quot; &apos; &#nn;`.

use nativeui_core::StyleError;

/// Élément d'une vue.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// Nom de la balise.
    pub name: String,
    /// Attributs.
    pub attrs: Vec<Attr>,
    /// Éléments contenus.
    pub children: Vec<Element>,
    /// Texte contenu (blancs regroupés), vide s'il n'y en a pas.
    pub text: String,
    /// Ligne, à partir de 1.
    pub line: u32,
    /// Colonne, à partir de 1.
    pub col: u32,
}

/// Attribut d'un élément.
#[derive(Clone, Debug, PartialEq)]
pub struct Attr {
    /// Nom.
    pub name: String,
    /// Valeur.
    pub value: String,
    /// Ligne, à partir de 1.
    pub line: u32,
    /// Colonne, à partir de 1.
    pub col: u32,
}

impl Element {
    /// Valeur d'un attribut.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.value.as_str())
    }

    pub(crate) fn attr_full(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.name == name)
    }

    /// Forme de l'arbre (types et noms), pour savoir si une vue rechargée
    /// peut être mise à jour sur place.
    pub fn shape(&self) -> String {
        let mut s = format!("{}#{}(", self.name, self.attr("id").unwrap_or(""));
        for c in &self.children {
            s.push_str(&c.shape());
        }
        s.push(')');
        s
    }
}

pub(crate) fn error(line: u32, col: u32, message: impl Into<String>) -> StyleError {
    StyleError {
        file: None,
        line,
        col,
        message: message.into(),
    }
}

struct Reader<'a> {
    s: &'a [u8],
    src: &'a str,
    i: usize,
    line: u32,
    col: u32,
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn starts(&self, p: &str) -> bool {
        self.s[self.i..].starts_with(p.as_bytes())
    }

    fn bump(&mut self) {
        if let Some(c) = self.peek() {
            if c == b'\n' {
                self.line += 1;
                self.col = 1;
            } else if c & 0xC0 != 0x80 {
                self.col += 1;
            }
            self.i += 1;
        }
    }

    fn skip(&mut self, n: usize) {
        for _ in 0..n {
            self.bump();
        }
    }

    fn err(&self, m: impl Into<String>) -> StyleError {
        error(self.line, self.col, m)
    }

    fn ws(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            self.bump();
        }
    }

    /// Blancs, commentaires et déclaration `<?xml … ?>`.
    fn misc(&mut self) -> Result<(), StyleError> {
        loop {
            self.ws();
            if self.starts("<!--") {
                let (l, c) = (self.line, self.col);
                self.skip(4);
                while !self.starts("-->") {
                    if self.peek().is_none() {
                        return Err(error(l, c, "commentaire <!-- non fermé"));
                    }
                    self.bump();
                }
                self.skip(3);
            } else if self.starts("<?") {
                while !self.starts("?>") {
                    if self.peek().is_none() {
                        return Err(self.err("« ?> » manquant"));
                    }
                    self.bump();
                }
                self.skip(2);
            } else {
                return Ok(());
            }
        }
    }

    fn name(&mut self) -> Result<String, StyleError> {
        let start = self.i;
        while self.peek().is_some_and(|c| {
            c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c == b'.' || c == b':'
        }) {
            self.bump();
        }
        if start == self.i {
            return Err(self.err("nom attendu"));
        }
        Ok(self.src[start..self.i].to_string())
    }

    fn element(&mut self) -> Result<Element, StyleError> {
        let (line, col) = (self.line, self.col);
        if self.peek() != Some(b'<') {
            return Err(self.err("« < » attendu"));
        }
        self.bump();
        let name = self.name()?;
        let mut el = Element {
            name,
            attrs: Vec::new(),
            children: Vec::new(),
            text: String::new(),
            line,
            col,
        };
        loop {
            self.ws();
            match self.peek() {
                Some(b'/') => {
                    self.bump();
                    if self.peek() != Some(b'>') {
                        return Err(self.err("« > » attendu après « / »"));
                    }
                    self.bump();
                    return Ok(el);
                }
                Some(b'>') => {
                    self.bump();
                    break;
                }
                Some(_) => {
                    let (al, ac) = (self.line, self.col);
                    let an = self.name()?;
                    self.ws();
                    if self.peek() != Some(b'=') {
                        return Err(self.err(format!("« = » attendu après l'attribut « {an} »")));
                    }
                    self.bump();
                    self.ws();
                    let q = match self.peek() {
                        Some(q @ (b'"' | b'\'')) => q,
                        _ => return Err(self.err("valeur d'attribut entre guillemets attendue")),
                    };
                    self.bump();
                    let start = self.i;
                    while self.peek() != Some(q) {
                        if self.peek().is_none() {
                            return Err(error(al, ac, "guillemet non fermé"));
                        }
                        self.bump();
                    }
                    let raw = &self.src[start..self.i];
                    self.bump();
                    if el.attrs.iter().any(|a| a.name == an) {
                        return Err(error(al, ac, format!("attribut « {an} » en double")));
                    }
                    el.attrs.push(Attr {
                        name: an,
                        value: unescape(raw).map_err(|m| error(al, ac, m))?,
                        line: al,
                        col: ac,
                    });
                }
                None => return Err(self.err(format!("élément <{}> non fermé", el.name))),
            }
        }
        // Contenu.
        let mut text = String::new();
        loop {
            if self.starts("<!--") {
                self.misc()?;
                continue;
            }
            if self.starts("</") {
                self.skip(2);
                let close = self.name()?;
                self.ws();
                if self.peek() != Some(b'>') {
                    return Err(self.err("« > » attendu"));
                }
                self.bump();
                if close != el.name {
                    return Err(error(
                        line,
                        col,
                        format!("<{}> fermé par </{close}>", el.name),
                    ));
                }
                break;
            }
            match self.peek() {
                None => return Err(error(line, col, format!("élément <{}> non fermé", el.name))),
                Some(b'<') => el.children.push(self.element()?),
                Some(_) => {
                    let start = self.i;
                    while self.peek().is_some_and(|c| c != b'<') {
                        self.bump();
                    }
                    let (l, c) = (self.line, self.col);
                    text.push_str(&unescape(&self.src[start..self.i]).map_err(|m| error(l, c, m))?);
                    text.push(' ');
                }
            }
        }
        el.text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        Ok(el)
    }
}

fn unescape(s: &str) -> Result<String, String> {
    if !s.contains('&') {
        return Ok(s.to_string());
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        let after = &rest[p + 1..];
        let end = after.find(';').ok_or("entité sans « ; »")?;
        let ent = &after[..end];
        out.push(match ent {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .ok_or("entité invalide")?,
            e if e.starts_with('#') => e[1..]
                .parse()
                .ok()
                .and_then(char::from_u32)
                .ok_or("entité invalide")?,
            e => return Err(format!("entité « &{e}; » inconnue")),
        });
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Analyse une vue : un seul élément racine.
pub fn parse(src: &str) -> Result<Element, StyleError> {
    let mut r = Reader {
        s: src.as_bytes(),
        src,
        i: 0,
        line: 1,
        col: 1,
    };
    r.misc()?;
    let root = r.element()?;
    r.misc()?;
    if r.peek().is_some() {
        return Err(r.err("une vue n'a qu'un élément racine"));
    }
    Ok(root)
}
