//! Lecture des feuilles de style `.nuis` : analyse lexicale puis syntaxique.
//!
//! ```text
//! $panneau: #f7f8fa;                    // variable
//! @scheme dark { $panneau: #2b2d30; }   // variable conditionnelle
//!
//! HBox.status-bar > Label {             // sélecteurs : type, #nom, .classe, *, espace, >
//!     text-style: caption;
//!     margin: 0 8;
//! }
//! @platform windows, linux { #explorer { min-width: 220; } }
//! ```

use std::rc::Rc;

use nativeui_platform::{ColorScheme, Platform};

use super::props::hex;
use super::{Combinator, Compound, Condition, Decl, Rule, Selector, StyleError, StyleSheet, ThemeInfo, Token, VarDecl};

// ── Analyse lexicale ─────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tok {
    Ident(String),
    /// `#abc` : nom (sélecteur) ou couleur (valeur).
    Hash(String),
    /// `$nom`.
    Var(String),
    /// `@nom`.
    At(String),
    Number(f64, String),
    Str(String),
    Dot,
    Colon,
    Semi,
    Comma,
    Gt,
    Star,
    LBrace,
    RBrace,
    LParen,
    RParen,
}

#[derive(Clone, Debug)]
pub(crate) struct Lexeme {
    pub tok: Tok,
    pub line: u32,
    pub col: u32,
    /// Un blanc précède le lexème (combinateur descendant des sélecteurs).
    pub space_before: bool,
}

fn err(line: u32, col: u32, message: impl Into<String>) -> StyleError {
    StyleError { file: None, line, col, message: message.into() }
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_'
}

pub(crate) fn lex(src: &str) -> Result<Vec<Lexeme>, StyleError> {
    let chars: Vec<char> = src.chars().collect();
    let (mut i, mut line, mut col) = (0usize, 1u32, 1u32);
    let mut out = Vec::new();
    let mut space = true;
    macro_rules! bump {
        () => {{
            if chars[i] == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
            i += 1;
        }};
    }
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            space = true;
            bump!();
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                bump!();
            }
            space = true;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            let (l0, c0) = (line, col);
            bump!();
            bump!();
            loop {
                if i >= chars.len() {
                    return Err(err(l0, c0, "commentaire /* non fermé"));
                }
                if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    bump!();
                    bump!();
                    break;
                }
                bump!();
            }
            space = true;
            continue;
        }
        let (l0, c0) = (line, col);
        let simple = match c {
            '.' if !chars.get(i + 1).is_some_and(|d| d.is_ascii_digit()) => Some(Tok::Dot),
            ':' => Some(Tok::Colon),
            ';' => Some(Tok::Semi),
            ',' => Some(Tok::Comma),
            '>' => Some(Tok::Gt),
            '*' => Some(Tok::Star),
            '{' => Some(Tok::LBrace),
            '}' => Some(Tok::RBrace),
            '(' => Some(Tok::LParen),
            ')' => Some(Tok::RParen),
            _ => None,
        };
        let tok = if let Some(t) = simple {
            bump!();
            t
        } else if c == '"' || c == '\'' {
            bump!();
            let mut s = String::new();
            loop {
                match chars.get(i) {
                    None | Some('\n') => return Err(err(l0, c0, "chaîne non fermée")),
                    Some(&q) if q == c => {
                        bump!();
                        break;
                    }
                    Some('\\') if i + 1 < chars.len() => {
                        bump!();
                        s.push(chars[i]);
                        bump!();
                    }
                    Some(&d) => {
                        s.push(d);
                        bump!();
                    }
                }
            }
            Tok::Str(s)
        } else if c == '#' || c == '$' || c == '@' {
            bump!();
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                bump!();
            }
            let name: String = chars[start..i].iter().collect();
            if name.is_empty() {
                return Err(err(l0, c0, format!("nom attendu après « {c} »")));
            }
            match c {
                '#' => Tok::Hash(name),
                '$' => Tok::Var(name),
                _ => Tok::At(name),
            }
        } else if c.is_ascii_digit() || (c == '.' || c == '-' || c == '+') && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit() || *d == '.') {
            let start = i;
            bump!();
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                bump!();
            }
            let num: String = chars[start..i].iter().collect();
            let v: f64 = num.parse().map_err(|_| err(l0, c0, format!("nombre invalide « {num} »")))?;
            let ustart = i;
            while i < chars.len() && (chars[i].is_alphabetic() || chars[i] == '%') {
                bump!();
            }
            Tok::Number(v, chars[ustart..i].iter().collect())
        } else if is_ident_char(c) {
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                bump!();
            }
            Tok::Ident(chars[start..i].iter().collect())
        } else {
            return Err(err(l0, c0, format!("caractère inattendu « {c} »")));
        };
        out.push(Lexeme { tok, line: l0, col: c0, space_before: space });
        space = false;
    }
    Ok(out)
}

// ── Analyse syntaxique ───────────────────────────────────────────────────

struct Parser {
    toks: Vec<Lexeme>,
    pos: usize,
    order: usize,
    sheet: StyleSheet,
}

pub(crate) fn parse(src: &str) -> Result<StyleSheet, StyleError> {
    let toks = lex(src)?;
    let mut p = Parser { toks, pos: 0, order: 0, sheet: StyleSheet::default() };
    p.items(Rc::new(Vec::new()), false)?;
    Ok(p.sheet)
}

/// Déclarations seules (attribut `style` d'une vue : `margin: 4; tone: dim`).
pub(crate) fn parse_inline(src: &str) -> Result<Vec<Decl>, StyleError> {
    let toks = lex(src)?;
    let mut p = Parser { toks, pos: 0, order: 0, sheet: StyleSheet::default() };
    let mut decls = Vec::new();
    while p.peek().is_some() {
        if p.eat(&Tok::Semi) {
            continue;
        }
        decls.push(p.decl()?);
    }
    Ok(decls)
}

impl Parser {
    fn peek(&self) -> Option<&Lexeme> {
        self.toks.get(self.pos)
    }

    fn peek_tok(&self) -> Option<&Tok> {
        self.peek().map(|l| &l.tok)
    }

    fn here(&self) -> (u32, u32) {
        self.peek().or(self.toks.last()).map(|l| (l.line, l.col)).unwrap_or((1, 1))
    }

    fn error(&self, message: impl Into<String>) -> StyleError {
        let (l, c) = self.here();
        err(l, c, message)
    }

    fn eat(&mut self, t: &Tok) -> bool {
        if self.peek_tok() == Some(t) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, t: &Tok, what: &str) -> Result<(), StyleError> {
        if self.eat(t) {
            Ok(())
        } else {
            Err(self.error(format!("« {what} » attendu")))
        }
    }

    /// Suite de règles, de variables et de blocs conditionnels.
    fn items(&mut self, conds: Rc<Vec<Condition>>, nested: bool) -> Result<(), StyleError> {
        loop {
            match self.peek_tok() {
                None if nested => return Err(self.error("« } » manquant")),
                None => return Ok(()),
                Some(Tok::RBrace) if nested => {
                    self.pos += 1;
                    return Ok(());
                }
                Some(Tok::RBrace) => return Err(self.error("« } » en trop")),
                Some(Tok::Semi) => self.pos += 1,
                Some(Tok::Var(_)) => {
                    let line = self.peek().unwrap().line;
                    let Some(Tok::Var(name)) = self.peek_tok().cloned() else { unreachable!() };
                    self.pos += 1;
                    self.expect(&Tok::Colon, ":")?;
                    let value = self.value()?;
                    self.end_decl()?;
                    self.sheet.vars.push(VarDecl { name, value, conds: conds.clone(), line });
                }
                Some(Tok::At(_)) => {
                    let Some(Tok::At(name)) = self.peek_tok().cloned() else { unreachable!() };
                    self.pos += 1;
                    if name == "theme" {
                        if nested || self.sheet.theme.is_some() {
                            return Err(self.error("un seul bloc @theme, hors de tout autre bloc"));
                        }
                        self.sheet.theme = Some(self.theme()?);
                        continue;
                    }
                    let cond = self.condition(&name)?;
                    self.expect(&Tok::LBrace, "{")?;
                    let mut inner = (*conds).clone();
                    inner.push(cond);
                    self.items(Rc::new(inner), true)?;
                }
                Some(_) => self.rule(conds.clone())?,
            }
        }
    }

    fn theme(&mut self) -> Result<ThemeInfo, StyleError> {
        self.expect(&Tok::LBrace, "{")?;
        let mut info = ThemeInfo::default();
        while !self.eat(&Tok::RBrace) {
            if self.eat(&Tok::Semi) {
                continue;
            }
            let d = self.decl()?;
            let bad = |what: &str| err(d.line, d.col, format!("@theme : {} attend {what}", d.name));
            match (d.name.as_str(), d.value.as_slice()) {
                ("name", [Token::Str(s)]) if !s.trim().is_empty() => info.name = s.clone(),
                ("author", [Token::Str(s)]) => info.author = Some(s.clone()),
                ("version", [Token::Str(s)]) => info.version = Some(s.clone()),
                ("scheme", [Token::Ident(s)]) if s == "dark" => info.scheme = Some(ColorScheme::Dark),
                ("scheme", [Token::Ident(s)]) if s == "light" => info.scheme = Some(ColorScheme::Light),
                ("accent", [Token::Hash(h)]) => info.accent = Some(hex(h).map_err(|m| err(d.line, d.col, m))?),
                ("name" | "author" | "version", _) => return Err(bad("un texte entre guillemets")),
                ("scheme", _) => return Err(bad("dark ou light")),
                ("accent", _) => return Err(bad("une couleur #rrggbb")),
                // Un thème écrit pour une version plus récente se lit encore.
                _ => {}
            }
        }
        if info.name.is_empty() {
            return Err(self.error("@theme : name: \"…\" manquant"));
        }
        Ok(info)
    }

    fn condition(&mut self, at: &str) -> Result<Condition, StyleError> {
        let mut words = Vec::new();
        while let Some(Tok::Ident(w)) = self.peek_tok().cloned() {
            self.pos += 1;
            words.push(w);
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        match at {
            "platform" => {
                let mut list = Vec::new();
                for w in &words {
                    list.push(match w.as_str() {
                        "windows" => Platform::Windows,
                        "macos" => Platform::MacOS,
                        "linux" | "gnome" => Platform::Linux,
                        "android" => Platform::Android,
                        "ios" => Platform::IOS,
                        "headless" => Platform::Headless,
                        o => return Err(self.error(format!("plateforme inconnue « {o} » (windows, macos, linux, android, ios)"))),
                    });
                }
                if list.is_empty() {
                    return Err(self.error("@platform attend windows, macos, linux, android ou ios"));
                }
                Ok(Condition::Platform(list))
            }
            "scheme" => match words.as_slice() {
                [w] if w == "dark" => Ok(Condition::Dark(true)),
                [w] if w == "light" => Ok(Condition::Dark(false)),
                _ => Err(self.error("@scheme attend dark ou light")),
            },
            "high-contrast" => Ok(Condition::HighContrast(words.first().map(|w| w != "off").unwrap_or(true))),
            "reduced-motion" => Ok(Condition::ReducedMotion(words.first().map(|w| w != "off").unwrap_or(true))),
            o => Err(self.error(format!("bloc @{o} inconnu (@theme, @platform, @scheme, @high-contrast, @reduced-motion)"))),
        }
    }

    fn rule(&mut self, conds: Rc<Vec<Condition>>) -> Result<(), StyleError> {
        let line = self.peek().map(|l| l.line).unwrap_or(1);
        let mut selectors = vec![self.selector()?];
        while self.eat(&Tok::Comma) {
            selectors.push(self.selector()?);
        }
        self.expect(&Tok::LBrace, "{")?;
        let mut decls = Vec::new();
        loop {
            match self.peek_tok() {
                None => return Err(self.error("« } » manquant")),
                Some(Tok::RBrace) => {
                    self.pos += 1;
                    break;
                }
                Some(Tok::Semi) => self.pos += 1,
                _ => decls.push(self.decl()?),
            }
        }
        self.order += 1;
        self.sheet.rules.push(Rule { selectors, decls, conds, order: self.order, line });
        Ok(())
    }

    fn selector(&mut self) -> Result<Selector, StyleError> {
        let mut parts: Vec<(Combinator, Compound)> = Vec::new();
        let mut comb = Combinator::Descendant;
        loop {
            let compound = self.compound()?;
            parts.push((comb, compound));
            match self.peek() {
                Some(l) if l.tok == Tok::Gt => {
                    self.pos += 1;
                    comb = Combinator::Child;
                }
                Some(l) if l.tok == Tok::LBrace || l.tok == Tok::Comma => break,
                Some(l) if l.space_before => comb = Combinator::Descendant,
                Some(_) => return Err(self.error("sélecteur invalide")),
                None => return Err(self.error("« { » attendu après le sélecteur")),
            }
        }
        Ok(Selector { parts })
    }

    fn compound(&mut self) -> Result<Compound, StyleError> {
        let mut c = Compound::default();
        let mut first = true;
        while let Some(l) = self.peek().cloned() {
            if !first && l.space_before {
                break;
            }
            match l.tok {
                Tok::Ident(t) if first => c.kind = Some(t),
                Tok::Star if first => {}
                Tok::Hash(n) => c.name = Some(n),
                Tok::Dot => {
                    self.pos += 1;
                    match self.peek_tok().cloned() {
                        Some(Tok::Ident(n)) if !self.peek().unwrap().space_before => c.classes.push(n),
                        _ => return Err(self.error("nom de classe attendu après « . »")),
                    }
                }
                _ if first => return Err(self.error("sélecteur attendu (Type, #nom, .classe ou *)")),
                _ => break,
            }
            self.pos += 1;
            first = false;
        }
        Ok(c)
    }

    fn decl(&mut self) -> Result<Decl, StyleError> {
        let (line, col) = self.here();
        let name = match self.peek_tok().cloned() {
            Some(Tok::Ident(n)) => n,
            _ => return Err(self.error("nom de propriété attendu")),
        };
        self.pos += 1;
        self.expect(&Tok::Colon, ":")?;
        let value = self.value()?;
        if value.is_empty() {
            return Err(err(line, col, format!("valeur manquante pour « {name} »")));
        }
        self.end_decl()?;
        Ok(Decl { name, value, line, col })
    }

    fn end_decl(&mut self) -> Result<(), StyleError> {
        if self.eat(&Tok::Semi) || matches!(self.peek_tok(), Some(Tok::RBrace) | None) {
            Ok(())
        } else {
            Err(self.error("« ; » attendu"))
        }
    }

    /// Valeur jusqu'à `;` ou `}`.
    fn value(&mut self) -> Result<Vec<Token>, StyleError> {
        let mut out = Vec::new();
        loop {
            match self.peek_tok().cloned() {
                None | Some(Tok::Semi) | Some(Tok::RBrace) => return Ok(out),
                Some(Tok::Comma) => {
                    self.pos += 1;
                    out.push(Token::Comma);
                }
                Some(_) => out.push(self.term()?),
            }
        }
    }

    fn term(&mut self) -> Result<Token, StyleError> {
        let l = self.peek().cloned().ok_or_else(|| self.error("valeur attendue"))?;
        self.pos += 1;
        Ok(match l.tok {
            Tok::Ident(n) if self.peek_tok() == Some(&Tok::LParen) && !self.peek().unwrap().space_before => {
                self.pos += 1;
                let mut args = vec![Vec::new()];
                loop {
                    match self.peek_tok() {
                        None => return Err(self.error("« ) » manquant")),
                        Some(Tok::RParen) => {
                            self.pos += 1;
                            break;
                        }
                        Some(Tok::Comma) => {
                            self.pos += 1;
                            args.push(Vec::new());
                        }
                        _ => {
                            let t = self.term()?;
                            args.last_mut().unwrap().push(t);
                        }
                    }
                }
                Token::Func(n, args)
            }
            Tok::Ident(n) => Token::Ident(n),
            Tok::Hash(h) => Token::Hash(h),
            Tok::Var(v) => Token::Var(v),
            Tok::Number(v, u) => Token::Number(v, u),
            Tok::Str(s) => Token::Str(s),
            _ => return Err(err(l.line, l.col, "valeur inattendue")),
        })
    }
}
