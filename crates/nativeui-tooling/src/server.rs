//! Serveur de langage des vues `.nuiv` et des styles `.nuis`, sur l'entrée
//! et la sortie standard (`nativeui-tools lsp`).
//!
//! En plus de LSP (diagnostics, complétion, survol, plan du document), des
//! requêtes `nativeui/…` donnent à un concepteur graphique la vue lue, ses
//! modifications, le registre et le projet. Voir `docs/architecture/outils.md`.

use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};

use serde_json::{json, Value};

use crate::check::{check_style, check_view, Severity};
use crate::document::{Document, Node};
use crate::edit::{plan, Edit};
use crate::preview::profile::profiles;
use crate::preview::{Input as Gesture, Options, Profile, Session};
use crate::project::Project;
use crate::registry::{component_json, property_json, Children, Property, Registry, ValueType};

/// Taille maximale d'un message reçu.
const MAX_MESSAGE: usize = 64 << 20;

// Codes de JSON-RPC et de LSP.
const INVALID_REQUEST: i64 = -32600;
const UNKNOWN_METHOD: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
/// Le document a changé depuis la version donnée par l'outil.
const CONTENT_MODIFIED: i64 = -32801;
const REQUEST_FAILED: i64 = -32803;

type Reply = Result<Value, (i64, String)>;

struct OpenDocument {
    text: String,
    version: i64,
}

enum Input {
    Message(Value),
    Loaded(PathBuf, Box<Result<Option<Project>, String>>),
    End,
}

/// Projet d'un dossier qui a un `Cargo.toml`.
#[derive(Default)]
struct Entry {
    project: Option<Project>,
    error: Option<String>,
    loading: bool,
    /// Demandé pendant une lecture : à refaire.
    again: bool,
    /// Requêtes `nativeui/project` qui attendent.
    waiting: Vec<Value>,
}

struct Server<W: Write> {
    out: W,
    input: Sender<Input>,
    documents: HashMap<String, OpenDocument>,
    projects: HashMap<PathBuf, Entry>,
    /// Aperçus des vues ouvertes, avec ce que les gestes y ont changé.
    previews: HashMap<String, Session>,
    builtin: Registry,
    shutdown: bool,
}

/// Sert jusqu'à `exit` ou la fin de l'entrée. Rend le code de sortie.
pub fn run(input: impl Read + Send + 'static, output: impl Write) -> i32 {
    let (tx, rx) = channel();
    let reader = tx.clone();
    std::thread::spawn(move || {
        let mut input = io::BufReader::new(input);
        while let Ok(Some(m)) = read_message(&mut input) {
            if reader.send(Input::Message(m)).is_err() {
                return;
            }
        }
        let _ = reader.send(Input::End);
    });
    let mut s = Server { out: output, input: tx, documents: HashMap::new(), projects: HashMap::new(), previews: HashMap::new(), builtin: Registry::builtin(), shutdown: false };
    for i in rx {
        let sent = match i {
            Input::End => break,
            Input::Loaded(root, result) => s.loaded(root, *result),
            Input::Message(m) if m["method"] == "exit" => break,
            Input::Message(m) => s.message(&m),
        };
        if sent.is_err() {
            break;
        }
    }
    i32::from(!s.shutdown)
}

/// Lit un message ; `None` à la fin de l'entrée. Un contenu qui n'est pas du
/// JSON devient `Null`, et reçoit une erreur.
fn read_message(input: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.take(8192).read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let n = length.filter(|n| *n <= MAX_MESSAGE).ok_or(io::Error::new(io::ErrorKind::InvalidData, "Content-Length"))?;
    let mut body = vec![0; n];
    input.read_exact(&mut body)?;
    Ok(Some(serde_json::from_slice(&body).unwrap_or(Value::Null)))
}

impl<W: Write> Server<W> {
    fn send(&mut self, v: Value) -> io::Result<()> {
        let body = v.to_string();
        write!(self.out, "Content-Length: {}\r\n\r\n{body}", body.len())?;
        self.out.flush()
    }

    fn answer(&mut self, id: &Value, r: Reply) -> io::Result<()> {
        self.send(match r {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err((code, message)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}),
        })
    }

    fn message(&mut self, m: &Value) -> io::Result<()> {
        let (method, params) = (m["method"].as_str().unwrap_or_default(), &m["params"]);
        let Some(id) = m.get("id") else {
            return if m.is_object() { self.notification(method, params) } else { self.answer(&Value::Null, Err((INVALID_REQUEST, "message illisible".into()))) };
        };
        if method.is_empty() {
            // Réponse à une requête : ce serveur n'en envoie pas.
            return Ok(());
        }
        if self.shutdown {
            return self.answer(id, Err((INVALID_REQUEST, "arrêt en cours".into())));
        }
        if method == "nativeui/project" {
            return self.project_request(id, params);
        }
        let r = self.request(method, params);
        self.answer(id, r)
    }

    fn notification(&mut self, method: &str, p: &Value) -> io::Result<()> {
        let uri = p["textDocument"]["uri"].as_str().unwrap_or_default().to_string();
        match method {
            "textDocument/didOpen" => {
                let d = &p["textDocument"];
                let doc = OpenDocument { text: d["text"].as_str().unwrap_or_default().into(), version: d["version"].as_i64().unwrap_or(0) };
                self.documents.insert(uri.clone(), doc);
                if let Some(root) = cargo_root(&uri) {
                    if !self.projects.contains_key(&root) {
                        self.load(root);
                    }
                }
                self.diagnose(&uri)
            }
            "textDocument/didChange" => {
                let Some(d) = self.documents.get_mut(&uri) else { return Ok(()) };
                if let Some(text) = p["contentChanges"].as_array().and_then(|c| c.last()).and_then(|c| c["text"].as_str()) {
                    d.text = text.into();
                }
                d.version = p["textDocument"]["version"].as_i64().unwrap_or(d.version + 1);
                self.diagnose(&uri)
            }
            "textDocument/didClose" => {
                self.documents.remove(&uri);
                self.previews.remove(&uri);
                self.publish(&uri, None, Vec::new())
            }
            "textDocument/didSave" => {
                self.changed_on_disk(&uri);
                Ok(())
            }
            "workspace/didChangeWatchedFiles" => {
                for c in p["changes"].as_array().into_iter().flatten() {
                    self.changed_on_disk(c["uri"].as_str().unwrap_or_default());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    // ── Projets ──

    fn load(&mut self, root: PathBuf) {
        let e = self.projects.entry(root.clone()).or_default();
        if e.loading {
            e.again = true;
            return;
        }
        e.loading = true;
        let tx = self.input.clone();
        std::thread::spawn(move || {
            let r = Project::open(&root);
            let _ = tx.send(Input::Loaded(root, Box::new(r)));
        });
    }

    fn loaded(&mut self, root: PathBuf, result: Result<Option<Project>, String>) -> io::Result<()> {
        let e = self.projects.entry(root.clone()).or_default();
        e.loading = false;
        (e.project, e.error) = match result {
            Ok(p) => (p, None),
            // Un Cargo.toml en cours d'écriture ne fait pas oublier les modules.
            Err(m) => (e.project.take(), Some(m)),
        };
        if std::mem::take(&mut e.again) {
            self.load(root);
            return Ok(());
        }
        let answer = project_answer(e);
        for id in std::mem::take(&mut e.waiting) {
            self.answer(&id, Ok(answer.clone()))?;
        }
        let open: Vec<String> = self.documents.keys().filter(|u| cargo_root(u).as_ref() == Some(&root)).cloned().collect();
        open.iter().try_for_each(|u| self.diagnose(u))
    }

    /// Cargo.toml, Cargo.lock ou un fichier de composants a changé.
    fn changed_on_disk(&mut self, uri: &str) {
        let Some(path) = uri_to_path(uri) else { return };
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if name == "Cargo.toml" || name == "Cargo.lock" || name.ends_with(".json") {
            let roots: Vec<_> = self.projects.keys().filter(|r| path.starts_with(r) || name.starts_with("Cargo.")).cloned().collect();
            for r in roots {
                self.load(r);
            }
        }
    }

    fn project_request(&mut self, id: &Value, p: &Value) -> io::Result<()> {
        let root = p["uri"].as_str().and_then(cargo_root);
        let Some(root) = root else { return self.answer(id, Ok(json!({"project": null, "error": null}))) };
        let known = self.projects.get(&root).is_some_and(|e| !e.loading);
        if known && p["reload"] != json!(true) {
            let r = project_answer(&self.projects[&root]);
            return self.answer(id, Ok(r));
        }
        self.projects.entry(root.clone()).or_default().waiting.push(id.clone());
        if !self.projects[&root].loading || p["reload"] == json!(true) {
            self.load(root);
        }
        Ok(())
    }

    fn registry(&self, uri: &str) -> &Registry {
        let root = cargo_root(uri);
        root.and_then(|r| self.projects.get(&r)).and_then(|e| e.project.as_ref()).map_or(&self.builtin, |p| &p.registry)
    }

    // ── Diagnostics ──

    fn diagnose(&mut self, uri: &str) -> io::Result<()> {
        let Some(d) = self.documents.get(uri) else { return Ok(()) };
        let lines = Lines::new(&d.text);
        let found = if is_style(uri) { check_style(&d.text) } else { check_view(&Document::parse(&d.text), self.registry(uri)) };
        let list = found
            .iter()
            .map(|x| {
                let severity = if x.severity == Severity::Error { 1 } else { 2 };
                json!({"range": lines.range(&x.span), "severity": severity, "code": x.code, "source": "nativeui", "message": x.message})
            })
            .collect();
        let version = d.version;
        self.publish(uri, Some(version), list)
    }

    fn publish(&mut self, uri: &str, version: Option<i64>, list: Vec<Value>) -> io::Result<()> {
        let mut params = json!({"uri": uri, "diagnostics": list});
        if let Some(v) = version {
            params["version"] = json!(v);
        }
        self.send(json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": params}))
    }

    // ── Requêtes ──

    fn request(&mut self, method: &str, p: &Value) -> Reply {
        match method {
            "initialize" => Ok(json!({
                "capabilities": {
                    "positionEncoding": "utf-16",
                    "textDocumentSync": {"openClose": true, "change": 1, "save": true},
                    "completionProvider": {"triggerCharacters": ["<", " ", "\"", "/", ":"]},
                    "hoverProvider": true,
                    "documentSymbolProvider": true,
                },
                "serverInfo": {"name": "nativeui-tools", "version": env!("CARGO_PKG_VERSION")},
            })),
            "shutdown" => {
                self.shutdown = true;
                Ok(Value::Null)
            }
            "textDocument/completion" => self.with_position(p, |s, uri, text, at| {
                let lines = Lines::new(text);
                let items = if is_style(uri) { complete_style(text, at, &lines) } else { complete_view(text, at, &lines, s.registry(uri)) };
                json!({"isIncomplete": false, "items": items})
            }),
            "textDocument/hover" => self.with_position(p, |s, uri, text, at| if is_style(uri) { hover_style(text, at) } else { hover_view(text, at, s.registry(uri)) }),
            "textDocument/documentSymbol" => {
                let (uri, d) = self.document(p)?;
                let doc = Document::parse(&d.text);
                Ok(match &doc.root {
                    Some(r) if !is_style(uri) => json!([symbol(r, &Lines::new(&d.text))]),
                    _ => json!([]),
                })
            }
            "nativeui/components" => Ok(self.registry(p["uri"].as_str().unwrap_or_default()).to_json()),
            "nativeui/view" => {
                let (uri, d) = self.document(p)?;
                let doc = Document::parse(&d.text);
                let lines = Lines::new(&d.text);
                let tree = doc.root.as_ref().map(|r| node_json(r, None, &[], &lines, self.registry(uri)));
                Ok(json!({"version": d.version, "root": tree, "valid": doc.errors.is_empty()}))
            }
            "nativeui/properties" => {
                let (uri, d) = self.document(p)?;
                let doc = Document::parse(&d.text);
                let path = path_param(p)?;
                let n = doc.node(&path).ok_or((INVALID_PARAMS, "aucun élément à cette place".to_string()))?;
                let parent = path.split_last().and_then(|(_, up)| doc.node(up)).map(|p| p.name.as_str());
                let r = self.registry(uri);
                Ok(json!({
                    "version": d.version,
                    "component": r.get(&n.name).map(component_json),
                    "properties": r.properties_of(&n.name, parent).into_iter().map(property_json).collect::<Vec<_>>(),
                }))
            }
            "nativeui/edit" => {
                let (_, d) = self.document(p)?;
                if p["version"].as_i64() != Some(d.version) {
                    return Err((CONTENT_MODIFIED, format!("la vue a changé : version {} attendue", d.version)));
                }
                let edit = Edit::from_json(&p["edit"]).map_err(|e| (INVALID_PARAMS, e))?;
                let lines = Lines::new(&d.text);
                let edits = plan(&Document::parse(&d.text), &edit).map_err(|e| (REQUEST_FAILED, e))?;
                let list: Vec<_> = edits.iter().map(|e| json!({"range": lines.range(&e.span), "newText": e.text})).collect();
                Ok(json!({"version": d.version, "edits": list}))
            }
            "nativeui/profiles" => Ok(json!({"profiles": profiles().iter().map(Profile::to_json).collect::<Vec<_>>(), "host": Profile::host().id})),
            "nativeui/preview" => self.preview(p),
            _ => Err((UNKNOWN_METHOD, format!("requête « {method} » inconnue"))),
        }
    }

    fn preview(&mut self, p: &Value) -> Reply {
        let uri = self.document(p)?.0.to_string();
        let mut options = Options::new(match p["profile"].as_str() {
            Some(id) => Profile::find(id).ok_or_else(|| (INVALID_PARAMS, format!("profil « {id} » inconnu")))?,
            None => Profile::host(),
        });
        options.dark = p["dark"] == json!(true);
        options.landscape = p["landscape"] == json!(true);
        options.size = p["width"].as_f64().zip(p["height"].as_f64());
        let gesture = match &p["input"] {
            Value::Null => None,
            v => Some(Gesture::from_json(v).map_err(|e| (INVALID_PARAMS, e))?),
        };
        let styles: Vec<String> = p["styles"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect();

        let mut session = self.previews.remove(&uri).unwrap_or_default();
        if p["reset"] == json!(true) {
            session.reset();
        }
        let fired = gesture.map(|g| session.input(&g)).unwrap_or_default();
        let d = &self.documents[&uri];
        let frame = session.render(&d.text, &styles, self.registry(&uri), &options);
        let version = d.version;
        // Une faute de frappe n'efface pas ce que les gestes ont changé.
        self.previews.insert(uri, session);
        let mut answer = frame.map_err(|e| (REQUEST_FAILED, e))?.to_json();
        answer["version"] = json!(version);
        answer["events"] = fired.iter().map(crate::preview::Fired::to_json).collect();
        Ok(answer)
    }

    fn document<'a>(&'a self, p: &'a Value) -> Result<(&'a str, &'a OpenDocument), (i64, String)> {
        let uri = p["textDocument"]["uri"].as_str().unwrap_or_default();
        self.documents.get(uri).map(|d| (uri, d)).ok_or_else(|| (INVALID_PARAMS, format!("« {uri} » n'est pas ouvert")))
    }

    fn with_position(&self, p: &Value, f: impl Fn(&Self, &str, &str, usize) -> Value) -> Reply {
        let (uri, d) = self.document(p)?;
        let n = |k: &str| p["position"][k].as_u64().map(|n| n as usize).ok_or((INVALID_PARAMS, "position attendue".to_string()));
        Ok(f(self, uri, &d.text, Lines::new(&d.text).offset(n("line")?, n("character")?)))
    }
}

fn path_param(p: &Value) -> Result<Vec<usize>, (i64, String)> {
    let list = p["path"].as_array().and_then(|a| a.iter().map(|i| i.as_u64().map(|i| i as usize)).collect::<Option<Vec<_>>>());
    list.ok_or((INVALID_PARAMS, "path : chemin attendu ([0, 2])".into()))
}

fn project_answer(e: &Entry) -> Value {
    json!({"project": e.project.as_ref().map(Project::to_json), "error": e.error})
}

fn is_style(uri: &str) -> bool {
    uri.ends_with(".nuis")
}

// ── Adresses et positions ───────────────────────────────────────────────

/// Chemin d'une adresse `file:`.
fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let (mut bytes, mut out) = (rest.bytes(), Vec::new());
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    let path = String::from_utf8(out).ok()?;
    // file:///C:/dossier : la première barre ne fait pas partie du chemin.
    let drive = path.as_bytes().get(2) == Some(&b':') && path.starts_with('/');
    Some(PathBuf::from(if drive { &path[1..] } else { &path }))
}

/// Dossier du `Cargo.toml` le plus proche.
fn cargo_root(uri: &str) -> Option<PathBuf> {
    let path = uri_to_path(uri)?;
    path.ancestors().find(|d| d.join("Cargo.toml").is_file()).map(Path::to_path_buf)
}

/// Passage entre octets et positions LSP (lignes, unités UTF-16).
struct Lines<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Self {
        let starts = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
        Self { text, starts }
    }
    fn position(&self, at: usize) -> Value {
        let line = self.starts.partition_point(|s| *s <= at) - 1;
        json!({"line": line, "character": self.text[self.starts[line]..at].encode_utf16().count()})
    }
    fn range(&self, r: &std::ops::Range<usize>) -> Value {
        json!({"start": self.position(r.start), "end": self.position(r.end)})
    }
    fn offset(&self, line: usize, character: usize) -> usize {
        let Some(start) = self.starts.get(line) else { return self.text.len() };
        let mut units = 0;
        for (i, c) in self.text[*start..].char_indices() {
            if units >= character || c == '\n' {
                return start + i;
            }
            units += c.len_utf16();
        }
        self.text.len()
    }
}

// ── Vue en JSON ─────────────────────────────────────────────────────────

fn symbol(n: &Node, lines: &Lines) -> Value {
    let label = n.attr("id").or(n.attr("title")).or(n.attr("text")).unwrap_or(&n.text);
    json!({
        "name": if n.name.is_empty() { "?" } else { n.name.as_str() },
        "detail": label.chars().take(40).collect::<String>(),
        "kind": if n.children.is_empty() { 8 } else { 19 },
        "range": lines.range(&n.span()),
        "selectionRange": lines.range(&n.name_span),
        "children": n.children.iter().map(|c| symbol(c, lines)).collect::<Vec<_>>(),
    })
}

fn node_json(n: &Node, parent: Option<&str>, path: &[usize], lines: &Lines, r: &Registry) -> Value {
    let children: Vec<_> = n
        .children
        .iter()
        .enumerate()
        .map(|(i, c)| node_json(c, Some(&n.name), &[path, &[i]].concat(), lines, r))
        .collect();
    json!({
        "path": path,
        "type": n.name,
        "id": n.attr("id"),
        "text": n.text,
        // Inconnu du registre : montré, mais sans inspecteur.
        "known": r.get(&n.name).is_some(),
        "range": lines.range(&n.span()),
        "attributes": n.attrs.iter().map(|a| json!({
            "name": a.name,
            "value": a.value,
            "known": a.name.contains(':') || r.property(&n.name, parent, &a.name).is_some(),
        })).collect::<Vec<_>>(),
        "children": children,
    })
}

// ── Complétion ──────────────────────────────────────────────────────────

/// Où se trouve le curseur dans une vue.
#[derive(Debug, PartialEq)]
enum Place {
    /// Entre deux balises ; début du mot en cours.
    Content(usize),
    /// Nom d'élément ; place du `<`.
    Element(usize),
    /// `</…` ; place du `<`.
    Closing(usize),
    /// Nom d'attribut de cet élément ; début du nom, attributs déjà écrits.
    Attribute(String, usize, Vec<String>),
    /// Valeur de cet attribut ; début de la valeur.
    Value(String, String, usize),
    /// Commentaire.
    Nowhere,
}

/// Place du curseur, et éléments ouverts autour de lui.
fn place(text: &str, at: usize) -> (Place, Vec<String>) {
    let s = &text.as_bytes()[..at];
    let name_end = |mut i: usize| {
        while i < at && (s[i].is_ascii_alphanumeric() || matches!(s[i], b'-' | b'_' | b'.' | b':')) {
            i += 1;
        }
        i
    };
    let mut open: Vec<String> = Vec::new();
    let mut i = 0;
    let mut word = 0;
    while i < at {
        if s[i] != b'<' {
            i += 1;
            if s[i - 1].is_ascii_whitespace() || s[i - 1] == b'>' {
                word = i;
            }
            continue;
        }
        let skip = [("<!--", "-->"), ("<?", "?>")].iter().find(|(a, _)| s[i..].starts_with(a.as_bytes()));
        if let Some((_, end)) = skip {
            match text[i..at].find(end) {
                Some(n) => i += n + end.len(),
                None => return (Place::Nowhere, open),
            }
            word = i;
            continue;
        }
        let tag = i;
        if s[i..].starts_with(b"</") {
            let end = name_end(i + 2);
            if end == at {
                return (Place::Closing(tag), open);
            }
            if let Some(n) = open.iter().rposition(|o| *o == text[i + 2..end]) {
                open.truncate(n);
            }
            i = end;
            continue;
        }
        let end = name_end(i + 1);
        let name = text[i + 1..end].to_string();
        if end == at {
            return (Place::Element(tag), open);
        }
        i = end;
        let mut seen = Vec::new();
        loop {
            if i >= at {
                return (Place::Attribute(name, at, seen), open);
            }
            match s[i] {
                b'>' => {
                    open.push(name);
                    i += 1;
                    break;
                }
                b'/' if s.get(i + 1) == Some(&b'>') => {
                    i += 2;
                    break;
                }
                b'<' => break,
                c if c.is_ascii_alphabetic() => {
                    let start = i;
                    i = name_end(i);
                    if i == at {
                        return (Place::Attribute(name, start, seen), open);
                    }
                    let attribute = &text[start..i];
                    seen.push(attribute.to_string());
                    while i < at && (s[i].is_ascii_whitespace() || s[i] == b'=') {
                        i += 1;
                    }
                    if i < at && matches!(s[i], b'"' | b'\'') {
                        let value = i + 1;
                        match text[value..at].find(s[i] as char) {
                            Some(n) => i = value + n + 1,
                            None => return (Place::Value(name, attribute.into(), value), open),
                        }
                    }
                }
                _ => i += 1,
            }
        }
        word = i;
    }
    (Place::Content(word), open)
}

fn complete_view(text: &str, at: usize, lines: &Lines, r: &Registry) -> Vec<Value> {
    let (place, open) = place(text, at);
    let parent = open.last().map(String::as_str);
    let item = |label: &str, kind: u32, detail: &str, doc: &str, from: usize, to: usize, new: String, snippet: bool| {
        json!({
            "label": label, "kind": kind, "detail": detail, "documentation": doc, "filterText": label,
            "insertTextFormat": if snippet { 2 } else { 1 },
            "textEdit": {"range": lines.range(&(from..to)), "newText": new},
        })
    };
    match place {
        Place::Nowhere => Vec::new(),
        Place::Closing(from) => parent.map(|p| item(p, 7, "", "", from + 2, at, format!("{p}>"), false)).into_iter().collect(),
        Place::Content(from) | Place::Element(from) => {
            let children = parent.and_then(|p| r.get(p)).map(|c| c.children);
            let allowed = |c: &crate::registry::Component| match (parent, children) {
                (None, _) => c.parents.is_empty(),
                (_, Some(Children::None)) => false,
                (_, Some(Children::Tabs)) => c.name == "Tab",
                (_, Some(Children::Items)) => c.name == "Item",
                _ => !c.root_only && c.parents.is_empty(),
            };
            // Le modèle s'écrit au même décalage que la ligne en cours.
            let line = &text[text[..from].rfind('\n').map_or(0, |i| i + 1)..from];
            let indent = &line[..line.len() - line.trim_start().len()];
            r.components
                .iter()
                .filter(|c| allowed(c))
                .map(|c| {
                    let mut v = item(&c.name, 7, &c.module, &c.description, from, at, c.template.replace('\n', &format!("\n{indent}")), false);
                    // Le texte remplacé commence par « < » : le filtre aussi.
                    if text[from..].starts_with('<') {
                        v["filterText"] = json!(format!("<{}", c.name));
                    }
                    v
                })
                .collect()
        }
        Place::Attribute(element, from, seen) => {
            // La valeur est déjà là quand on renomme un attribut.
            let has_value = text[at..].trim_start_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | ':')).trim_start().starts_with('=');
            let insert = |name: &str| if has_value { name.to_string() } else { format!("{name}=\"$1\"") };
            let mut v = Vec::new();
            let mut add = |name: String, detail: &str, doc: &str| {
                if !seen.contains(&name) {
                    v.push(item(&name, 10, detail, doc, from, at, insert(&name), !has_value));
                }
            };
            for p in r.properties_of(&element, parent) {
                add(p.name.clone(), &describe_type(p), &p.description);
            }
            if let Some(c) = r.get(&element) {
                for e in &c.events {
                    add(format!("on:{}", e.name), "évènement", &e.description);
                }
            }
            for p in r.properties_of(&element, parent).iter().filter(|p| p.bindable) {
                add(format!("bind:{}", p.name), "liaison", &p.description);
            }
            v
        }
        Place::Value(element, attribute, from) => {
            let Some(p) = r.property(&element, parent, &attribute) else { return Vec::new() };
            values(p).iter().map(|x| item(x, 12, "", "", from, at, x.clone(), false)).collect()
        }
    }
}

fn values(p: &Property) -> Vec<String> {
    let v: Vec<&str> = match &p.value {
        ValueType::Bool => vec!["true", "false"],
        ValueType::Enum(all) => return all.clone(),
        ValueType::Icon => nativeui_platform::StandardIcon::ALL.iter().map(|i| i.name()).collect(),
        ValueType::Color => vec!["accent", "none", "transparent", "white", "black"],
        ValueType::Other(t) if t == "align" => vec!["fill", "start", "center", "end"],
        ValueType::Other(t) if t == "font" => vec!["monospace", "ui"],
        ValueType::Other(t) if t == "length" || t == "border" => vec!["none"],
        _ => Vec::new(),
    };
    v.into_iter().map(String::from).collect()
}

/// Style : noms de propriétés, ou valeurs après « : ».
fn complete_style(text: &str, at: usize, lines: &Lines) -> Vec<Value> {
    let head = &text[..at];
    let start = head.rfind(['{', ';', '}']).map_or(0, |i| i + 1);
    let inside = head.matches('{').count() > head.matches('}').count();
    if !inside {
        return Vec::new();
    }
    let word = head.rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).map_or(0, |i| i + 1);
    let item = |label: &str, kind: u32, doc: &str, new: String| {
        json!({"label": label, "kind": kind, "documentation": doc, "filterText": label, "insertTextFormat": 1,
            "textEdit": {"range": lines.range(&(word..at)), "newText": new}})
    };
    let r = Registry::builtin();
    match text[start..at].split_once(':') {
        Some((name, _)) => r.style_property(name.trim()).map(values).unwrap_or_default().iter().map(|v| item(v, 12, "", v.clone())).collect(),
        None => r.style.iter().map(|p| item(&p.name, 10, &p.description, format!("{}: ", p.name))).collect(),
    }
}

// ── Survol ──────────────────────────────────────────────────────────────

fn describe_type(p: &Property) -> String {
    match &p.value {
        ValueType::Text => "texte".into(),
        ValueType::Bool => "true ou false".into(),
        ValueType::Integer => "nombre entier".into(),
        ValueType::Number => "nombre".into(),
        ValueType::Enum(v) => v.join(", "),
        ValueType::Icon => "icône".into(),
        ValueType::Color => "couleur".into(),
        ValueType::Other(o) => match o.as_str() {
            "sides" => "1 à 4 nombres",
            "pair" => "deux nombres",
            "length" => "nombre ou none",
            "align" => "une ou deux places",
            "name" => "nom",
            "names" => "noms",
            "list" => "liste",
            "font" => "police",
            "border" => "épaisseur et couleur",
            "style" => "déclarations de style",
            o => o,
        }
        .into(),
    }
}

fn describe(p: &Property) -> String {
    let default = p.default.as_ref().map(|d| format!("  \nPar défaut : `{d}`")).unwrap_or_default();
    let only = if p.platforms.is_empty() { String::new() } else { format!("  \nSeulement : {}", p.platforms.join(", ")) };
    format!("**{}** — {}\n\n{}{default}{only}", p.name, describe_type(p), p.description)
}

fn markdown(text: String) -> Value {
    json!({"contents": {"kind": "markdown", "value": text}})
}

fn hover_view(text: &str, at: usize, r: &Registry) -> Value {
    let doc = Document::parse(text);
    let Some(path) = doc.path_at(at) else { return Value::Null };
    let n = doc.node(&path).expect("chemin lu dans la vue");
    let parent = path.split_last().and_then(|(_, up)| doc.node(up)).map(|p| p.name.as_str());
    let component = r.get(&n.name);
    if n.name_span.contains(&at) {
        let Some(c) = component else { return Value::Null };
        let events = c.events.iter().map(|e| format!("`on:{}`", e.name)).collect::<Vec<_>>().join(", ");
        let events = if events.is_empty() { events } else { format!("\n\nÉvènements : {events}") };
        return markdown(format!("**<{}>** — {}\n\n{}{events}", c.name, c.module, c.description));
    }
    let Some(a) = n.attrs.iter().find(|a| a.span.contains(&at)) else { return Value::Null };
    match a.name.split_once(':') {
        Some(("on", e)) => match component.and_then(|c| c.events.iter().find(|x| x.name == e)) {
            Some(e) => markdown(format!("**on:{}** — évènement\n\n{}\n\nAppelle « {} » dans l'application.", e.name, e.description, a.value)),
            None => Value::Null,
        },
        Some(("bind", b)) => match r.property(&n.name, parent, b) {
            Some(p) => markdown(format!("**bind:{b}** — liaison\n\nSuit la donnée « {} » de l'application.\n\n{}", a.value, p.description)),
            None => Value::Null,
        },
        Some(("design", _)) => markdown("Note pour les outils de conception, sans effet dans l'application.".into()),
        _ => r.property(&n.name, parent, &a.name).map_or(Value::Null, |p| markdown(describe(p))),
    }
}

fn hover_style(text: &str, at: usize) -> Value {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let start = text[..at].rfind(|c| !part(c)).map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8));
    let end = at + text[at..].find(|c| !part(c)).unwrap_or(text.len() - at);
    match Registry::builtin().style_property(&text[start..end]) {
        Some(p) if text[end..].trim_start().starts_with(':') => markdown(describe(p)),
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(src: &str) -> Vec<String> {
        let at = src.find('|').unwrap();
        let text = src.replace('|', "");
        let v = complete_view(&text, at, &Lines::new(&text), &Registry::builtin());
        v.iter().map(|i| i["label"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn completion_follows_the_place() {
        assert!(labels("|").contains(&"Window".into()));
        let inside = labels("<VBox>\n  <La|\n</VBox>");
        assert!(inside.contains(&"Label".into()) && !inside.contains(&"Window".into()) && !inside.contains(&"Tab".into()));
        assert_eq!(labels("<Tabs><|</Tabs>"), ["Tab"]);
        assert_eq!(labels("<ComboBox>|</ComboBox>"), ["Item"]);
        assert_eq!(labels("<Label>|</Label>"), Vec::<String>::new());
        assert_eq!(labels("<VBox><HBox></HBox></|"), ["VBox"]);
        let button = labels("<Button id=\"a\" |/>");
        for (name, there) in [("on:click", true), ("bind:text", true), ("icon", true), ("tooltip", true), ("id", false), ("row", false), ("wrap", false)] {
            assert_eq!(button.contains(&name.into()), there, "{name}");
        }
        assert!(labels("<Grid><Label r|/></Grid>").contains(&"row".into()));
        assert_eq!(labels("<Label tone=\"|\"/>").len(), 6);
        assert_eq!(labels("<Switch checked=\"|"), ["true", "false"]);
        assert_eq!(labels("<!-- <| -->"), Vec::<String>::new());
    }

    #[test]
    fn an_accepted_completion_gives_a_correct_view() {
        let r = Registry::builtin();
        let text = "<VBox>\n  <\n</VBox>";
        let at = text.find("<\n").unwrap() + 1;
        for i in complete_view(text, at, &Lines::new(text), &r) {
            let e = &i["textEdit"];
            let lines = Lines::new(text);
            let o = |k: &str| lines.offset(e["range"][k]["line"].as_u64().unwrap() as usize, e["range"][k]["character"].as_u64().unwrap() as usize);
            let mut out = text.to_string();
            out.replace_range(o("start")..o("end"), e["newText"].as_str().unwrap());
            assert_eq!(check_view(&Document::parse(&out), &r), [], "{out}");
        }
    }

    #[test]
    fn style_completion_and_hover() {
        let text = ".a { margin: 4; tone: d }";
        let items = |at: usize| complete_style(text, at, &Lines::new(text)).len();
        assert_eq!(items(1), 0);
        assert!(items(text.find("margin").unwrap()) > 40);
        assert_eq!(items(text.find("d }").unwrap() + 1), 6);
        assert!(hover_style(text, text.find("argin").unwrap())["contents"]["value"].as_str().unwrap().contains("Marge"));
        assert_eq!(hover_style("é", 0), Value::Null);
        assert_eq!(hover_style("é", 2), Value::Null);
    }

    #[test]
    fn positions_count_utf16_units() {
        let l = Lines::new("a\n😀é<x>\n");
        assert_eq!(l.offset(1, 3), 2 + 4 + 2);
        assert_eq!(l.position(8), json!({"line": 1, "character": 3}));
        assert_eq!((l.offset(1, 99), l.offset(9, 0)), (11, 12));
    }

    #[test]
    fn uris_become_paths() {
        assert_eq!(uri_to_path("file:///a/b%20c%C3%A9.nuiv"), Some(PathBuf::from("/a/b cé.nuiv")));
        assert_eq!(uri_to_path("file:///C%3A/x"), Some(PathBuf::from("C:/x")));
        assert_eq!(uri_to_path("untitled:a"), None);
        assert_eq!(uri_to_path("file:///a%"), None);
    }
}
