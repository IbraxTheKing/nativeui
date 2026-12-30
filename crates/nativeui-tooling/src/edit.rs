//! Modifications d'une vue, comme un concepteur graphique les demande.
//!
//! Une modification est rendue en retouches de texte limitées à ce qui
//! change : la mise en forme, les commentaires et le travail fait à la main
//! dans le reste du fichier ne bougent pas. L'éditeur les applique, et
//! « Annuler » les défait comme une frappe.
//!
//! ```
//! use nativeui_tooling::{document::Document, edit::{apply, plan, Edit}};
//!
//! let doc = Document::parse("<VBox>\n  <!-- accueil -->\n  <Label>Bonjour</Label>\n</VBox>");
//! let edits = plan(&doc, &Edit::Insert { parent: vec![], index: 1, markup: "<Button>Aller</Button>".into() }).unwrap();
//! assert_eq!(apply(&doc.text, &edits), "<VBox>\n  <!-- accueil -->\n  <Label>Bonjour</Label>\n  <Button>Aller</Button>\n</VBox>");
//! ```

use std::collections::HashSet;
use std::ops::Range;

use serde_json::Value;

use crate::document::{escape_attribute, escape_text, Document, Node};

/// Place d'un élément : `[]` la racine, `[0, 2]` le troisième enfant de son
/// premier enfant.
pub type NodePath = Vec<usize>;

/// Modification d'une vue. Les chemins et les places sont ceux de la vue
/// avant la modification.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// Règle un attribut ; `None` : le retire.
    SetAttribute {
        /// Élément.
        path: NodePath,
        /// Nom, préfixe compris.
        name: String,
        /// Valeur, sans entités.
        value: Option<String>,
    },
    /// Change le texte écrit entre les balises.
    SetText {
        /// Élément sans enfant.
        path: NodePath,
        /// Texte, sans entités.
        text: String,
    },
    /// Ajoute des éléments, écrits en balisage. Un `id` déjà pris est changé.
    Insert {
        /// Conteneur.
        parent: NodePath,
        /// Place parmi ses enfants.
        index: usize,
        /// Un ou plusieurs éléments.
        markup: String,
    },
    /// Supprime des éléments.
    Remove {
        /// Éléments.
        paths: Vec<NodePath>,
    },
    /// Déplace des éléments, dans leur ordre.
    Move {
        /// Éléments.
        paths: Vec<NodePath>,
        /// Nouveau conteneur.
        parent: NodePath,
        /// Place parmi ses enfants actuels.
        index: usize,
    },
    /// Copie des éléments, chacun juste après l'original.
    Duplicate {
        /// Éléments.
        paths: Vec<NodePath>,
    },
    /// Met des éléments voisins dans un nouveau conteneur.
    Wrap {
        /// Éléments, du même parent.
        paths: Vec<NodePath>,
        /// Balise du conteneur (`HBox`).
        element: String,
    },
}

/// Retouche : le texte de `span` devient `text`.
#[derive(Clone, Debug, PartialEq)]
pub struct TextEdit {
    /// Place dans le texte d'origine.
    pub span: Range<usize>,
    /// Nouveau texte.
    pub text: String,
}

/// Applique des retouches rendues par [`plan`].
pub fn apply(text: &str, edits: &[TextEdit]) -> String {
    let mut out = text.to_string();
    for e in edits.iter().rev() {
        out.replace_range(e.span.clone(), &e.text);
    }
    out
}

/// Prépare une modification : retouches triées, qui ne se chevauchent pas.
/// Une vue qui a des fautes de syntaxe est refusée, et le résultat est relu
/// avant d'être rendu.
pub fn plan(doc: &Document, edit: &Edit) -> Result<Vec<TextEdit>, String> {
    if let Some(e) = doc.errors.first() {
        return Err(format!("corrigez d'abord la vue : {}", e.message));
    }
    let p = Planner { doc, newline: if doc.text.contains("\r\n") { "\r\n" } else { "\n" } };
    let mut edits = match edit {
        Edit::SetAttribute { path, name, value } => p.set_attribute(path, name, value.as_deref())?,
        Edit::SetText { path, text } => p.set_text(path, text)?,
        Edit::Insert { parent, index, markup } => {
            let parts = p.fragments(markup, &mut p.ids())?;
            p.insert(parent, *index, &parts, &[])?
        }
        Edit::Remove { paths } => {
            let mut v = Vec::new();
            for path in p.sorted(paths)? {
                v.push(p.removal(&path, false)?);
            }
            v
        }
        Edit::Move { paths, parent, index } => p.moves(paths, parent, *index)?,
        Edit::Duplicate { paths } => {
            let (mut ids, mut v) = (p.ids(), Vec::new());
            for path in p.sorted(paths)? {
                let node = p.node(&path)?;
                if path.is_empty() {
                    return Err("la racine ne peut pas être copiée dans la vue".into());
                }
                let copy = p.fragments(&doc.text[node.span()], &mut ids)?.remove(0);
                let copy = p.indented(&copy, &p.indent_at(node.open.start));
                v.push(TextEdit { span: node.span().end..node.span().end, text: format!("{}{copy}", p.separator(node)) });
            }
            v
        }
        Edit::Wrap { paths, element } => p.wrap(paths, element)?,
    };
    edits.retain(|e| doc.text[e.span.clone()] != e.text);
    edits.sort_by_key(|e| (e.span.start, e.span.end));
    let result = apply(&doc.text, &edits);
    if let Some(e) = Document::parse(&result).errors.first() {
        return Err(format!("modification impossible : {}", e.message));
    }
    Ok(edits)
}

struct Planner<'a> {
    doc: &'a Document,
    newline: &'static str,
}

impl Planner<'_> {
    fn node(&self, path: &[usize]) -> Result<&Node, String> {
        self.doc.node(path).ok_or_else(|| format!("aucun élément à la place {path:?}"))
    }

    fn ids(&self) -> HashSet<String> {
        let mut ids = HashSet::new();
        if let Some(r) = &self.doc.root {
            r.walk(&mut |_, n, _| ids.extend(n.attr("id").map(String::from)));
        }
        ids
    }

    /// Éléments dans l'ordre du texte, sans ceux que contient un autre.
    fn sorted(&self, paths: &[NodePath]) -> Result<Vec<NodePath>, String> {
        if paths.is_empty() {
            return Err("aucun élément choisi".into());
        }
        let mut v = paths.to_vec();
        v.sort();
        let mut out: Vec<NodePath> = Vec::new();
        for p in v {
            self.node(&p)?;
            if !out.last().is_some_and(|l| p.starts_with(l)) {
                out.push(p);
            }
        }
        Ok(out)
    }

    // ── Mise en forme ──

    fn line_start(&self, at: usize) -> usize {
        self.doc.text[..at].rfind('\n').map_or(0, |i| i + 1)
    }

    /// Blancs au début de la ligne qui contient `at`.
    fn indent_at(&self, at: usize) -> String {
        let line = &self.doc.text[self.line_start(at)..at];
        line[..line.len() - line.trim_start().len()].into()
    }

    /// Rien d'autre que des blancs avant l'élément sur sa ligne.
    fn starts_line(&self, at: usize) -> bool {
        self.doc.text[self.line_start(at)..at].trim().is_empty()
    }

    /// Pas d'indentation du fichier.
    fn unit(&self) -> String {
        let mut unit = None;
        if let Some(r) = &self.doc.root {
            r.walk(&mut |_, n, parent| {
                let Some(p) = parent.filter(|_| unit.is_none() && self.starts_line(n.open.start)) else { return };
                let (a, b) = (self.indent_at(p.open.start), self.indent_at(n.open.start));
                unit = b.strip_prefix(&a).filter(|u| !u.is_empty()).map(String::from);
            });
        }
        unit.unwrap_or_else(|| "  ".into())
    }

    /// Ce qui sépare un élément de son voisin : une ligne, ou rien.
    fn separator(&self, sibling: &Node) -> String {
        if self.starts_line(sibling.open.start) {
            format!("{}{}", self.newline, self.indent_at(sibling.open.start))
        } else {
            String::new()
        }
    }

    /// Début de l'élément, commentaires écrits juste au-dessus compris.
    fn lead(&self, n: &Node) -> usize {
        let mut at = n.open.start;
        if !self.starts_line(at) {
            return at;
        }
        while let Some(c) = self.doc.comments.iter().rfind(|c| c.end <= at) {
            let gap = &self.doc.text[c.end..at];
            if !gap.trim().is_empty() || gap.matches('\n').count() != 1 || !self.starts_line(c.start) {
                break;
            }
            at = c.start;
        }
        at
    }

    /// Décale un balisage sans indentation, sauf dans les valeurs
    /// d'attributs : un retour à la ligne y fait partie du texte.
    fn indented(&self, markup: &str, indent: &str) -> String {
        let doc = Document::parse(markup);
        let mut kept: Vec<Range<usize>> = Vec::new();
        if let Some(r) = &doc.root {
            r.walk(&mut |_, n, _| kept.extend(n.attrs.iter().map(|a| a.value_span.clone())));
        }
        let mut out = String::with_capacity(markup.len());
        let mut at = 0;
        for line in markup.split_inclusive('\n') {
            if at > 0 && !line.trim().is_empty() && !kept.iter().any(|k| k.contains(&at) || k.end == at) {
                out.push_str(indent);
            }
            out.push_str(line);
            at += line.len();
        }
        out
    }

    /// Éléments d'un balisage, chacun ramené à la colonne 0, `id` uniques.
    fn fragments(&self, markup: &str, ids: &mut HashSet<String>) -> Result<Vec<String>, String> {
        const OPEN: &str = "<VBox>";
        let wrapped = format!("{OPEN}{}</VBox>", markup.trim());
        let d = Document::parse(&wrapped);
        if let Some(e) = d.errors.first() {
            return Err(format!("balisage invalide : {}", e.message));
        }
        let root = d.root.as_ref().ok_or("balisage vide")?;
        if root.children.is_empty() || !root.text.is_empty() {
            return Err("balisage invalide : un élément est attendu".into());
        }
        let mut out = Vec::new();
        for n in &root.children {
            let span = n.span();
            // `id` déjà pris : le même nom, suivi d'un numéro.
            let mut renames: Vec<TextEdit> = Vec::new();
            n.walk(&mut |_, n, _| {
                let Some(a) = n.attribute("id") else { return };
                if ids.insert(a.value.clone()) {
                    return;
                }
                let base = a.value.trim_end_matches(|c: char| c.is_ascii_digit());
                let free = (2..).map(|i| format!("{base}{i}")).find(|c| !ids.contains(c)).unwrap();
                ids.insert(free.clone());
                renames.push(TextEdit { span: a.value_span.start - span.start..a.value_span.end - span.start, text: escape_attribute(&free) });
            });
            let text = &wrapped[span.clone()];
            // L'indentation de la dernière ligne, celle de la balise fermante.
            let extra = match (&n.close, text.rfind('\n')) {
                (Some(c), Some(nl)) => {
                    let last = &wrapped[span.start + nl + 1..c.start];
                    if last.trim().is_empty() { last.len() } else { 0 }
                }
                _ => 0,
            };
            let mut kept: Vec<Range<usize>> = Vec::new();
            n.walk(&mut |_, n, _| kept.extend(n.attrs.iter().map(|a| a.value_span.start - span.start..a.value_span.end - span.start)));
            let mut at = 0;
            for line in text.split_inclusive('\n') {
                if at > 0 && !kept.iter().any(|k| k.contains(&at) || k.end == at) {
                    let blank = line.len() - line.trim_start_matches([' ', '\t']).len();
                    renames.push(TextEdit { span: at..at + blank.min(extra), text: String::new() });
                }
                at += line.len();
            }
            renames.sort_by_key(|e| e.span.start);
            let text = apply(text, &renames).replace("\r\n", "\n");
            out.push(if self.newline == "\n" { text } else { text.replace('\n', self.newline) });
        }
        Ok(out)
    }

    // ── Modifications ──

    fn set_attribute(&self, path: &[usize], name: &str, value: Option<&str>) -> Result<Vec<TextEdit>, String> {
        let n = self.node(path)?;
        if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c)) {
            return Err(format!("« {name} » n'est pas un nom d'attribut"));
        }
        if let (Some("id"), Some(v)) = (Some(name), value) {
            if n.attr("id") != Some(v) && self.ids().contains(v) {
                return Err(format!("l'id « {v} » est déjà pris"));
            }
        }
        let text = &self.doc.text;
        Ok(match (n.attribute(name), value) {
            (Some(a), Some(v)) if a.value == v => Vec::new(),
            (Some(a), Some(v)) => {
                // Garde les guillemets choisis.
                let single = text[..a.value_span.start].ends_with('\'');
                let v = escape_attribute(v);
                vec![TextEdit { span: a.value_span.clone(), text: if single { v.replace('\'', "&apos;") } else { v } }]
            }
            (Some(a), None) => {
                let blank = text[..a.span.start].len() - text[..a.span.start].trim_end().len();
                vec![TextEdit { span: a.span.start - blank..a.span.end, text: String::new() }]
            }
            (None, None) => Vec::new(),
            (None, Some(v)) => {
                // L'id en tête, le reste à la suite ; sur sa ligne si les
                // attributs sont écrits l'un sous l'autre.
                let last = n.attrs.last().filter(|_| name != "id");
                let at = last.map_or(n.name_span.end, |a| a.span.end);
                let gap = match last {
                    Some(a) if n.attrs.len() > 1 && self.starts_line(a.span.start) => format!("{}{}", self.newline, self.indent_at(a.span.start)),
                    _ => " ".into(),
                };
                vec![TextEdit { span: at..at, text: format!("{gap}{name}=\"{}\"", escape_attribute(v)) }]
            }
        })
    }

    fn set_text(&self, path: &[usize], text: &str) -> Result<Vec<TextEdit>, String> {
        let n = self.node(path)?;
        if !n.children.is_empty() {
            return Err(format!("<{}> contient des éléments", n.name));
        }
        // Le texte entre balises perd ses blancs répétés : ceux-ci passent en attribut.
        let plain = text.split_whitespace().collect::<Vec<_>>().join(" ") == text;
        if n.attribute("text").is_some() || !plain {
            let mut v = self.set_attribute(path, "text", Some(text))?;
            v.extend(n.text_spans.iter().map(|s| TextEdit { span: s.clone(), text: String::new() }));
            return Ok(v);
        }
        let new = escape_text(text);
        Ok(match (&n.close, n.text_spans.split_first()) {
            (Some(_), Some((first, rest))) => {
                let mut v = vec![TextEdit { span: first.clone(), text: new }];
                v.extend(rest.iter().map(|s| TextEdit { span: s.clone(), text: String::new() }));
                v
            }
            (Some(c), None) => vec![TextEdit { span: c.start..c.start, text: new }],
            (None, _) if new.is_empty() => Vec::new(),
            (None, _) => {
                let head = self.doc.text[..n.open.end - 2].trim_end().len();
                vec![TextEdit { span: head..n.open.end, text: format!(">{new}</{}>", n.name) }]
            }
        })
    }

    /// Retire un élément, avec sa ligne s'il y est seul.
    fn removal(&self, path: &[usize], with_comments: bool) -> Result<TextEdit, String> {
        if path.is_empty() {
            return Err("la racine d'une vue ne peut pas être retirée".into());
        }
        let n = self.node(path)?;
        let mut span = if with_comments { self.lead(n)..n.span().end } else { n.span() };
        let rest = &self.doc.text[span.end..];
        let alone = rest.trim_start_matches([' ', '\t', '\r']);
        if self.starts_line(span.start) && (alone.is_empty() || alone.starts_with('\n')) {
            span.start = self.line_start(span.start).saturating_sub(1);
            if self.doc.text[..span.start].ends_with('\r') {
                span.start -= 1;
            }
        }
        Ok(TextEdit { span, text: String::new() })
    }

    /// Ajoute `parts` à la place `index` de `parent`. `leaving` : enfants
    /// retirés par la même modification, qui ne servent pas de repère.
    fn insert(&self, parent: &[usize], index: usize, parts: &[String], leaving: &[usize]) -> Result<Vec<TextEdit>, String> {
        let p = self.node(parent)?;
        if index > p.children.len() {
            return Err(format!("<{}> n'a que {} élément(s)", p.name, p.children.len()));
        }
        if !p.text.is_empty() {
            return Err(format!("<{}> contient du texte", p.name));
        }
        let stays = |i: &usize| !leaving.contains(i);
        let join = |indent: &str, sep: &str| parts.iter().map(|m| self.indented(m, indent)).collect::<Vec<_>>().join(sep);
        if let Some(next) = (index..p.children.len()).find(stays) {
            let n = &p.children[next];
            let (sep, at) = (self.separator(n), self.lead(n));
            let text = format!("{}{sep}", join(&self.indent_at(n.open.start), &sep));
            return Ok(vec![TextEdit { span: at..at, text }]);
        }
        if let Some(before) = (0..index).rfind(stays) {
            let n = &p.children[before];
            let (sep, at) = (self.separator(n), n.span().end);
            return Ok(vec![TextEdit { span: at..at, text: format!("{sep}{}", join(&self.indent_at(n.open.start), &sep)) }]);
        }
        // Conteneur vide, ou qui le devient.
        let base = self.indent_at(p.open.start);
        let inner = format!("{base}{}", self.unit());
        let sep = format!("{}{inner}", self.newline);
        let body = format!("{sep}{}", join(&inner, &sep));
        Ok(match &p.close {
            None => {
                let head = self.doc.text[..p.open.end - 2].trim_end().len();
                vec![TextEdit { span: head..p.open.end, text: format!(">{body}{}{base}</{}>", self.newline, p.name) }]
            }
            Some(c) => {
                // La balise fermante a déjà sa ligne, ou la reçoit.
                let tail = if self.starts_line(c.start) && c.start > p.open.end { String::new() } else { format!("{}{base}", self.newline) };
                vec![TextEdit { span: p.open.end..p.open.end, text: format!("{body}{tail}") }]
            }
        })
    }

    fn moves(&self, paths: &[NodePath], parent: &[usize], index: usize) -> Result<Vec<TextEdit>, String> {
        let paths = self.sorted(paths)?;
        if paths.iter().any(|p| parent.starts_with(p)) {
            return Err("un élément ne peut pas aller dans lui-même".into());
        }
        let leaving: Vec<usize> = paths.iter().filter(|p| p[..p.len() - 1] == *parent).map(|p| p[p.len() - 1]).collect();
        // Déjà là : les éléments se suivent et la place est contre eux.
        let together = leaving.windows(2).all(|w| w[1] == w[0] + 1);
        if leaving.len() == paths.len() && together && (leaving[0]..=leaving[leaving.len() - 1] + 1).contains(&index) {
            return Ok(Vec::new());
        }
        let (mut edits, mut parts) = (Vec::new(), Vec::new());
        for path in &paths {
            let n = self.node(path)?;
            let indent = self.indent_at(n.open.start);
            let text = &self.doc.text[self.lead(n)..n.span().end];
            // Le commentaire du dessus suit son élément, au même décalage.
            let (comment, element) = text.split_at(text.len() - (n.span().end - n.open.start));
            let comment: String = comment.lines().map(|l| l.strip_prefix(indent.as_str()).unwrap_or(l)).filter(|l| !l.trim().is_empty()).map(|l| format!("{l}{}", self.newline)).collect();
            let element = self.fragments(element, &mut HashSet::new())?.remove(0);
            parts.push((comment, element));
            edits.push(self.removal(path, true)?);
        }
        let plain: Vec<String> = parts.iter().map(|(_, e)| e.clone()).collect();
        let mut ins = self.insert(parent, index, &plain, &leaving)?;
        if parts.iter().any(|(c, _)| !c.is_empty()) {
            // Avec des commentaires, chaque élément est sur sa ligne.
            let all: Vec<String> = parts.iter().map(|(c, e)| format!("{c}{e}")).collect();
            ins = self.insert(parent, index, &all, &leaving)?;
        }
        edits.extend(ins);
        Ok(edits)
    }

    fn wrap(&self, paths: &[NodePath], element: &str) -> Result<Vec<TextEdit>, String> {
        let paths = self.sorted(paths)?;
        if !element.starts_with(|c: char| c.is_ascii_uppercase()) || !element.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Err(format!("« {element} » n'est pas un nom d'élément"));
        }
        if paths.windows(2).any(|w| w[0].len() != w[1].len() || w[0][..w[0].len() - 1] != w[1][..w[1].len() - 1]) {
            return Err("les éléments à grouper doivent avoir le même parent".into());
        }
        let first = self.node(&paths[0])?;
        let base = self.indent_at(first.open.start);
        let inner = format!("{}{base}{}", self.newline, self.unit());
        let mut body = String::new();
        for p in &paths {
            let part = self.fragments(&self.doc.text[self.node(p)?.span()], &mut HashSet::new())?.remove(0);
            body.push_str(&inner);
            body.push_str(&self.indented(&part, &inner[self.newline.len()..]));
        }
        let mut edits = vec![TextEdit { span: first.span(), text: format!("<{element}>{body}{}{base}</{element}>", self.newline) }];
        for p in &paths[1..] {
            edits.push(self.removal(p, false)?);
        }
        Ok(edits)
    }
}

// ── Lecture d'une demande ───────────────────────────────────────────────

impl Edit {
    /// Lit une modification envoyée par un outil : `{"op": "insert",
    /// "parent": [0], "index": 1, "markup": "<Button/>"}`.
    pub fn from_json(v: &Value) -> Result<Edit, String> {
        let text = |k: &str| v.get(k).and_then(Value::as_str).map(String::from).ok_or_else(|| format!("{k} : texte attendu"));
        let path = |x: &Value, k: &str| -> Result<NodePath, String> {
            let list = x.as_array().ok_or_else(|| format!("{k} : chemin attendu ([0, 2])"))?;
            list.iter().map(|i| i.as_u64().map(|i| i as usize).ok_or_else(|| format!("{k} : nombres attendus"))).collect()
        };
        let one = |k: &str| path(v.get(k).unwrap_or(&Value::Null), k);
        let paths = || -> Result<Vec<NodePath>, String> {
            v.get("paths").and_then(Value::as_array).ok_or("paths : liste de chemins attendue")?.iter().map(|p| path(p, "paths")).collect()
        };
        let index = || v.get("index").and_then(Value::as_u64).map(|i| i as usize).ok_or("index : nombre attendu");
        Ok(match v.get("op").and_then(Value::as_str) {
            Some("setAttribute") => {
                let value = match v.get("value") {
                    None => return Err("value : texte ou null attendu".into()),
                    Some(Value::Null) => None,
                    Some(_) => Some(text("value")?),
                };
                Edit::SetAttribute { path: one("path")?, name: text("name")?, value }
            }
            Some("setText") => Edit::SetText { path: one("path")?, text: text("text")? },
            Some("insert") => Edit::Insert { parent: one("parent")?, index: index()?, markup: text("markup")? },
            Some("remove") => Edit::Remove { paths: paths()? },
            Some("move") => Edit::Move { paths: paths()?, parent: one("parent")?, index: index()? },
            Some("duplicate") => Edit::Duplicate { paths: paths()? },
            Some("wrap") => Edit::Wrap { paths: paths()?, element: text("element")? },
            o => return Err(format!("op « {} » inconnue", o.unwrap_or(""))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SRC: &str = "\
<VBox id=\"root\">
  <!-- Titre -->
  <Label id=\"title\">Bonjour</Label>
  <HBox>
    <Button id=\"ok\">OK</Button>
    <Button id=\"no\"
            class=\"flat\"
            tooltip=\"Non\">Non</Button>
  </HBox>
  <Spacer/>
</VBox>
";

    fn run(src: &str, op: Value) -> Result<String, String> {
        let d = Document::parse(src);
        plan(&d, &Edit::from_json(&op)?).map(|e| {
            assert!(e.windows(2).all(|w| w[0].span.end <= w[1].span.start), "{e:?}");
            apply(src, &e)
        })
    }

    /// Lignes retirées puis ajoutées.
    fn diff(op: Value) -> (String, String) {
        let out = run(SRC, op).unwrap();
        let only = |a: &str, b: &str| {
            let mut rest: Vec<&str> = b.lines().collect();
            let gone = a.lines().filter(|l| match rest.iter().position(|r| r == l) {
                Some(i) => {
                    rest.remove(i);
                    false
                }
                None => true,
            });
            gone.collect::<Vec<_>>().join("|")
        };
        (only(SRC, &out), only(&out, SRC))
    }

    #[test]
    fn attributes_change_in_place() {
        let set = |path: Value, name: &str, value: Value| diff(json!({"op": "setAttribute", "path": path, "name": name, "value": value}));
        assert_eq!(set(json!([1, 0]), "id", json!("yes")), ("    <Button id=\"ok\">OK</Button>".into(), "    <Button id=\"yes\">OK</Button>".into()));
        assert_eq!(set(json!([2]), "size", json!("8")).1, "  <Spacer size=\"8\"/>");
        assert_eq!(set(json!([1]), "id", json!("bar")).1, "  <HBox id=\"bar\">");
        // Attributs écrits l'un sous l'autre : le nouveau aussi.
        assert_eq!(set(json!([1, 1]), "enabled", json!("false")).1, "            tooltip=\"Non\"|            enabled=\"false\">Non</Button>");
        assert_eq!(set(json!([1, 1]), "class", Value::Null), ("            class=\"flat\"".into(), "".into()));
        assert_eq!(set(json!([0]), "tooltip", json!("a \"b\" <c>")).1, "  <Label id=\"title\" tooltip=\"a &quot;b&quot; &lt;c>\">Bonjour</Label>");
        assert!(run(SRC, json!({"op": "setAttribute", "path": [0], "name": "id", "value": "ok"})).unwrap_err().contains("déjà pris"));
        assert!(run(SRC, json!({"op": "setAttribute", "path": [0], "name": "a b", "value": "x"})).is_err());
    }

    #[test]
    fn text_stays_where_it_was_written() {
        let set = |src: &str, text: &str| run(src, json!({"op": "setText", "path": [], "text": text})).unwrap();
        assert_eq!(set("<Label>Bonjour</Label>", "A & B"), "<Label>A &amp; B</Label>");
        assert_eq!(set("<Label tone=\"dim\" />", "A"), "<Label tone=\"dim\">A</Label>");
        assert_eq!(set("<Label></Label>", "A"), "<Label>A</Label>");
        assert_eq!(set("<Label text='A'/>", "l'eau"), "<Label text='l&apos;eau'/>");
        assert_eq!(set("<Label>A</Label>", "A\nB"), "<Label text=\"A&#10;B\"></Label>");
        assert!(run(SRC, json!({"op": "setText", "path": [], "text": "x"})).is_err());
    }

    #[test]
    fn elements_are_inserted_with_the_indentation_around_them() {
        let ins = |parent: Value, index: u32, m: &str| diff(json!({"op": "insert", "parent": parent, "index": index, "markup": m}));
        assert_eq!(ins(json!([]), 3, "<Card>\n  <VBox/>\n</Card>").1, "  <Card>|    <VBox/>|  </Card>");
        assert_eq!(ins(json!([1]), 0, "<Label id=\"ok\"/><Icon/>").1, "    <Label id=\"ok2\"/>|    <Icon/>");
        // Le commentaire reste au-dessus de son élément.
        let out = run(SRC, json!({"op": "insert", "parent": [], "index": 0, "markup": "<Icon/>"})).unwrap();
        assert!(out.starts_with("<VBox id=\"root\">\n  <Icon/>\n  <!-- Titre -->\n  <Label"), "{out}");
        let one = |src: &str| run(src, json!({"op": "insert", "parent": [], "index": 0, "markup": "<Icon/>"})).unwrap();
        assert_eq!(one("<VBox />"), "<VBox>\n  <Icon/>\n</VBox>");
        assert_eq!(one("<VBox></VBox>"), "<VBox>\n  <Icon/>\n</VBox>");
        assert_eq!(one("<VBox>\r\n</VBox>\r\n"), "<VBox>\r\n  <Icon/>\r\n</VBox>\r\n");
        assert_eq!(one("<HBox><Label/></HBox>"), "<HBox><Icon/><Label/></HBox>");
        for bad in ["", "texte", "<Icon>", "<Icon/></VBox><VBox>"] {
            assert!(run("<VBox/>", json!({"op": "insert", "parent": [], "index": 0, "markup": bad})).is_err(), "{bad}");
        }
    }

    #[test]
    fn removing_leaves_the_rest_untouched() {
        assert_eq!(diff(json!({"op": "remove", "paths": [[2]]})), ("  <Spacer/>".into(), "".into()));
        let out = run(SRC, json!({"op": "remove", "paths": [[1, 0], [1], [0]]})).unwrap();
        assert_eq!(out, "<VBox id=\"root\">\n  <!-- Titre -->\n  <Spacer/>\n</VBox>\n");
        assert!(run(SRC, json!({"op": "remove", "paths": [[]]})).is_err());
        assert!(run(SRC, json!({"op": "remove", "paths": []})).is_err());
    }

    #[test]
    fn moving_takes_the_comment_and_changes_the_indentation() {
        let mv = |paths: Value, parent: Value, index: u32| run(SRC, json!({"op": "move", "paths": paths, "parent": parent, "index": index}));
        let out = mv(json!([[0]]), json!([1]), 2).unwrap();
        assert!(out.starts_with("<VBox id=\"root\">\n  <HBox>\n"), "{out}");
        assert!(out.contains(">Non</Button>\n    <!-- Titre -->\n    <Label id=\"title\">Bonjour</Label>\n  </HBox>\n"), "{out}");
        // Dans le même parent, dans les deux sens, et tous les enfants.
        assert!(mv(json!([[2]]), json!([]), 0).unwrap().starts_with("<VBox id=\"root\">\n  <Spacer/>\n  <!-- Titre -->\n  <Label"));
        assert!(mv(json!([[0]]), json!([]), 3).unwrap().ends_with("  <Spacer/>\n  <!-- Titre -->\n  <Label id=\"title\">Bonjour</Label>\n</VBox>\n"));
        assert_eq!(mv(json!([[1]]), json!([]), 1).unwrap(), SRC);
        assert_eq!(mv(json!([[1]]), json!([]), 2).unwrap(), SRC);
        assert!(mv(json!([[1]]), json!([1, 0]), 0).unwrap_err().contains("lui-même"));
        let out = run("<VBox>\n  <A/>\n  <B/>\n  <C/>\n</VBox>", json!({"op": "move", "paths": [[0], [2]], "parent": [], "index": 1})).unwrap();
        assert_eq!(out, "<VBox>\n  <A/>\n  <C/>\n  <B/>\n</VBox>");
    }

    #[test]
    fn copies_and_groups() {
        let out = run(SRC, json!({"op": "duplicate", "paths": [[1]]})).unwrap();
        assert!(out.contains("<Button id=\"ok2\">OK</Button>\n    <Button id=\"no2\"\n"), "{out}");
        assert_eq!(Document::parse(&out).root.unwrap().children.len(), 4);
        let out = run(SRC, json!({"op": "wrap", "paths": [[2], [0]], "element": "Card"})).unwrap();
        assert!(out.starts_with("<VBox id=\"root\">\n  <!-- Titre -->\n  <Card>\n    <Label id=\"title\">Bonjour</Label>\n    <Spacer/>\n  </Card>\n  <HBox>"), "{out}");
        assert_eq!(run("<Label/>", json!({"op": "wrap", "paths": [[]], "element": "VBox"})).unwrap(), "<VBox>\n  <Label/>\n</VBox>");
        assert!(run(SRC, json!({"op": "wrap", "paths": [[0], [1, 0]], "element": "Card"})).is_err());
    }

    #[test]
    fn line_breaks_inside_a_value_are_kept() {
        let src = "<VBox>\n  <HBox>\n    <Label text=\"a\n  b\"/>\n  </HBox>\n</VBox>";
        let out = run(src, json!({"op": "move", "paths": [[0, 0]], "parent": [], "index": 1})).unwrap();
        assert_eq!(Document::parse(&out).node(&[1]).unwrap().attr("text"), Some("a\n  b"));
    }

    #[test]
    fn a_broken_view_is_not_modified() {
        assert!(run("<VBox><Label></VBox>", json!({"op": "remove", "paths": [[0]]})).unwrap_err().contains("corrigez"));
    }

    /// Toutes les modifications possibles d'une vue donnent une vue lisible,
    /// et le bon nombre d'éléments.
    #[test]
    fn every_move_keeps_every_element() {
        let d = Document::parse(SRC);
        let mut all = Vec::new();
        d.root.as_ref().unwrap().walk(&mut |p, n, _| all.push((p.to_vec(), n.children.len(), n.text.is_empty())));
        let count = |s: &str| {
            let mut names = Vec::new();
            Document::parse(s).root.unwrap().walk(&mut |_, n, _| names.push((n.name.clone(), n.text.clone(), n.attr("id").map(String::from))));
            names.sort();
            names
        };
        let mut done = 0;
        for (a, ..) in &all {
            for (b, ..) in &all {
                for (parent, len, _) in all.iter().filter(|x| x.2) {
                    for index in 0..=*len {
                        let e = Edit::Move { paths: vec![a.clone(), b.clone()], parent: parent.clone(), index };
                        if let Ok(edits) = plan(&d, &e) {
                            let out = apply(SRC, &edits);
                            assert_eq!(count(&out), count(SRC), "{e:?}\n{out}");
                            assert_eq!(out.matches("<!-- Titre -->").count(), 1);
                            done += 1;
                        }
                    }
                }
            }
        }
        assert!(done > 50, "{done}");
    }
}
