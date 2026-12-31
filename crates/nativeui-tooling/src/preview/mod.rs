//! Moteur d'aperçu : une vue `.nuiv` dessinée comme sur un système et un
//! appareil donnés, sans fenêtre, sans toolkit et sans lancer l'application.
//!
//! Le style (`.nuis`, `@platform`, `@scheme`…) est calculé par
//! `nativeui-core`, le même code que dans l'application ; les widgets, eux,
//! sont **simulés** : leurs mesures et leurs couleurs viennent des profils de
//! [`profile`], leur texte est mesuré dans une police unique. Ce que l'aperçu
//! ne peut pas montrer est dit par [`Frame::notes`].
//!
//! ```
//! use nativeui_tooling::{preview::{Options, Profile, Session}, registry::Registry};
//!
//! let options = Options::new(Profile::find("iphone").unwrap());
//! let frame = Session::default().render("<Button text=\"Envoyer\"/>", &[], &Registry::builtin(), &options).unwrap();
//! assert!(frame.scene.to_svg().contains("Envoyer"));
//! ```

pub(crate) mod build;
mod inter;
pub mod profile;
mod render;
pub mod scene;
mod text;
mod tree;

use std::collections::HashMap;
use std::rc::Rc;

use nativeui_core::{Context, StyleSheet};
use nativeui_platform::{Appearance, Capabilities, Prop, WidgetId};
use serde_json::{json, Value};

pub use self::profile::{Form, Profile};
pub use self::scene::{Op, Rect, Scene};
pub use self::text::Font;

use self::build::Built;
use self::profile::Look;
use self::render::{Hit, Part};
use self::tree::SimBackend;
use crate::document::{Attribute, Document, Node};
use crate::registry::Registry;

/// Chemin d'un élément dans la vue, comme dans [`Document::node`].
pub type Path = Vec<usize>;

/// Ce que l'on veut voir.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Système et appareil.
    pub profile: &'static Profile,
    /// Thème sombre.
    pub dark: bool,
    /// Appareil couché ; sans effet sur un ordinateur.
    pub landscape: bool,
    /// Taille de la fenêtre d'un ordinateur ; sinon celle de `<Window>`.
    pub size: Option<(f64, f64)>,
}

impl Options {
    /// Thème clair, appareil debout.
    pub fn new(profile: &'static Profile) -> Self {
        Self { profile, dark: false, landscape: false, size: None }
    }
}

/// Geste ou frappe dans l'image.
#[derive(Clone, PartialEq, Debug)]
pub enum Input {
    /// Bouton de la souris enfoncé, ou doigt posé.
    Down(f64, f64),
    /// Déplacement, bouton enfoncé.
    Move(f64, f64),
    /// Bouton relâché.
    Up(f64, f64),
    /// Défilement de `dy` pixels au-dessus de ce point.
    Scroll(f64, f64, f64),
    /// Texte tapé.
    Text(String),
    /// Touche : `Backspace`, `Enter`, `Tab`, `Escape`, `Space`.
    Key(String),
}

impl Fired {
    /// L'évènement, en JSON.
    pub fn to_json(&self) -> Value {
        json!({"path": self.path, "element": self.element, "event": self.event, "handler": self.handler, "value": self.value})
    }
}

impl Input {
    /// Lit un geste. Format : `docs/architecture/outils.md`.
    pub fn from_json(v: &Value) -> Result<Input, String> {
        let n = |k: &str| v[k].as_f64().filter(|n| n.is_finite()).ok_or(format!("{k} : nombre attendu"));
        let s = |k: &str| v[k].as_str().map(String::from).ok_or(format!("{k} : texte attendu"));
        Ok(match v["type"].as_str().unwrap_or_default() {
            "down" => Input::Down(n("x")?, n("y")?),
            "move" => Input::Move(n("x")?, n("y")?),
            "up" => Input::Up(n("x")?, n("y")?),
            "scroll" => Input::Scroll(n("x")?, n("y")?, n("dy")?),
            "text" => Input::Text(s("text")?),
            "key" => Input::Key(s("key")?),
            t => return Err(format!("geste « {t} » inconnu")),
        })
    }
}

/// Évènement que l'application aurait reçu.
#[derive(Clone, PartialEq, Debug)]
pub struct Fired {
    /// Élément.
    pub path: Path,
    /// Son nom.
    pub element: String,
    /// Évènement (`click`).
    pub event: String,
    /// Gestionnaire écrit dans la vue (`on:click="save"`).
    pub handler: Option<String>,
    /// Nouvelle valeur.
    pub value: Option<String>,
}

/// Nature d'une remarque.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoteKind {
    /// L'aperçu ne peut pas le montrer ; l'application le fera.
    Preview,
    /// Ce système ne le fait pas, ou autrement.
    Platform,
    /// Un défaut probable de la vue sur cet appareil.
    Layout,
}

/// Remarque sur ce qui est montré.
#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    /// Élément ; vide pour toute la vue.
    pub path: Path,
    /// Nature.
    pub kind: NoteKind,
    /// Explication.
    pub message: String,
}

/// Résultat d'un rendu.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Frame {
    /// Image.
    pub scene: Scene,
    /// Remarques.
    pub notes: Vec<Note>,
}

impl Frame {
    /// L'image et ses remarques, en JSON.
    pub fn to_json(&self) -> Value {
        let notes: Vec<Value> = self
            .notes
            .iter()
            .map(|n| {
                let kind = match n.kind {
                    NoteKind::Preview => "preview",
                    NoteKind::Platform => "platform",
                    NoteKind::Layout => "layout",
                };
                json!({"path": n.path, "kind": kind, "message": n.message})
            })
            .collect();
        // Toujours « simulé » : aucun widget du système n'est créé ici.
        json!({"fidelity": "simulated", "scene": self.scene.to_json(), "notes": notes})
    }
}

/// Valeur changée par un geste.
#[derive(Debug)]
struct Changed {
    /// Nom de l'élément et valeur écrite dans la vue à ce moment : si l'un des
    /// deux change, la vue l'emporte.
    element: String,
    declared: Option<String>,
    value: String,
}

/// Aperçu d'une vue : garde d'un rendu à l'autre ce que les gestes ont changé
/// (case cochée, onglet choisi, texte tapé, défilement).
#[derive(Default, Debug)]
pub struct Session {
    changed: HashMap<(Path, String), Changed>,
    scroll: HashMap<Path, f64>,
    focus: Option<Path>,
    /// Liste déroulante ouverte.
    popup: Option<Path>,
    /// Élément tenu depuis `Down`.
    grab: Option<Hit>,
    /// Zones sensibles du dernier rendu, du fond vers l'avant.
    hits: Vec<Hit>,
    /// Vue du dernier rendu : c'est elle que l'utilisateur touche.
    seen: Option<Rc<Document>>,
    /// Zones qui défilent : place, élément, défilement maximal.
    scrolls: Vec<(Rect, Path, f64)>,
}

/// Ce que le dessin doit savoir de la vue.
struct View<'a> {
    root: &'a Node,
    built: Option<Built>,
    backend: &'a SimBackend,
    caps: &'a Capabilities,
    look: Look,
    options: &'a Options,
    session: &'a Session,
}

/// Valeur écrite dans la vue.
fn declared(n: &Node, name: &str) -> Option<String> {
    n.attr(name).map(String::from).or_else(|| (name == "text" && !n.text.is_empty()).then(|| n.text.clone()))
}

/// Retire le contexte même si le rendu panique : le serveur continue.
struct Installed;

impl Drop for Installed {
    fn drop(&mut self) {
        Context::uninstall();
    }
}

impl Session {
    /// Oublie les gestes.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Dessine la vue `source` avec les styles `styles`, du plus
    /// faible au plus fort. Refuse une vue dont la
    /// syntaxe est fausse, comme l'application.
    pub fn render(&mut self, source: &str, styles: &[String], registry: &Registry, options: &Options) -> Result<Frame, String> {
        let doc = parse(source)?;
        let mut root = doc.root.clone().ok_or("vue vide")?;
        self.apply(&mut root);

        let look = Look::new(options.profile.platform, options.dark);
        let caps = options.profile.capabilities();
        let appearance = Appearance { dark: options.dark, accent: Some(look.accent), ..Default::default() };
        let backend = SimBackend::new(caps.clone(), appearance);
        let context = Context::install(backend.clone());
        let installed = Installed;
        let mut notes = Vec::new();
        for (i, s) in styles.iter().enumerate() {
            match StyleSheet::parse(s) {
                Ok(sheet) => context.set_style_sheet(&format!("app {i}"), sheet),
                Err(e) => notes.push(Note { path: Vec::new(), kind: NoteKind::Preview, message: format!("un style n'est pas appliqué : {e}") }),
            }
        }
        let built = build::build(&root, registry, &context);
        if let Some(b) = &built {
            for (id, o) in &b.origins {
                // L'onglet choisi n'a pas d'attribut dans la vue.
                if let Some(i) = self.changed.get(&(o.path.clone(), "#tab".into())).and_then(|c| c.value.parse().ok()) {
                    let last = context.children(*id).len().saturating_sub(1);
                    context.set(*id, Prop::CurrentPage(last.min(i)));
                }
            }
        }
        let view = View { root: &root, built, backend: &backend, caps: &caps, look, options, session: self };
        let drawn = render::draw(&view);
        drop(installed);
        notes.extend(drawn.notes);
        self.seen = Some(Rc::new(doc));
        self.hits = drawn.hits;
        self.scrolls = drawn.scrolls;
        // Une zone raccourcie ne reste pas défilée dans le vide.
        for (_, path, max) in &self.scrolls {
            if let Some(y) = self.scroll.get_mut(path) {
                *y = y.min(*max);
            }
        }
        Ok(Frame { scene: drawn.scene, notes })
    }

    /// Reporte dans la vue ce que les gestes ont changé.
    fn apply(&mut self, root: &mut Node) {
        self.changed.retain(|(path, name), c| {
            let mut n = &mut *root;
            for i in path {
                match n.children.get_mut(*i) {
                    Some(x) => n = x,
                    None => return false,
                }
            }
            if n.name != c.element || declared(n, name) != c.declared {
                return false;
            }
            match n.attrs.iter_mut().find(|a| a.name == *name) {
                Some(a) => a.value.clone_from(&c.value),
                None => n.attrs.push(Attribute { name: name.clone(), value: c.value.clone(), span: 0..0, value_span: 0..0 }),
            }
            true
        });
        let node = |path: &Path| path.iter().try_fold(&*root, |n, i| n.children.get(*i));
        self.focus.take_if(|p| node(p).is_none_or(|n| !render::is_field(&n.name)));
        self.popup.take_if(|p| node(p).is_none_or(|n| n.name != "ComboBox"));
    }

    /// Applique un geste fait sur la dernière image rendue, et rend les
    /// évènements que l'application aurait reçus. Rendre ensuite la vue montre
    /// l'effet.
    pub fn input(&mut self, input: &Input) -> Vec<Fired> {
        let mut fired = Vec::new();
        let Some(doc) = self.seen.clone() else { return fired };
        match input {
            Input::Down(x, y) => {
                let hit = self.hits.iter().rev().find(|h| h.rect.contains(*x, *y)).cloned();
                if !hit.as_ref().is_some_and(|h| matches!(h.part, Part::Focus | Part::Keyboard)) {
                    self.focus = None;
                }
                if let Some(h) = &hit {
                    if h.part == Part::Focus {
                        self.focus = Some(h.path.clone());
                    }
                }
                self.grab = hit;
                self.drag(&doc, *x, *y, &mut fired);
            }
            Input::Move(x, y) => self.drag(&doc, *x, *y, &mut fired),
            Input::Up(x, y) => {
                if let Some(h) = self.grab.take() {
                    if h.rect.contains(*x, *y) {
                        self.activate(&doc, &h, &mut fired);
                    }
                }
            }
            Input::Scroll(x, y, dy) => {
                let over = self.scrolls.iter().rev().find(|(r, _, max)| *max > 0.0 && r.contains(*x, *y));
                if let Some((_, path, max)) = over {
                    let at = self.scroll.entry(path.clone()).or_default();
                    *at = (*at + dy).clamp(0.0, *max);
                }
            }
            Input::Text(t) => self.edit(&doc, &mut fired, |s| s.push_str(t)),
            Input::Key(k) => match k.as_str() {
                "Space" => self.edit(&doc, &mut fired, |s| s.push(' ')),
                "Backspace" => self.edit(&doc, &mut fired, |s| {
                    s.pop();
                }),
                "Enter" => match self.focus.clone().and_then(|p| Some((doc.node(&p)?, p))) {
                    Some((n, _)) if n.name == "TextEdit" => self.edit(&doc, &mut fired, |s| s.push('\n')),
                    Some((n, p)) => fired.push(fire(n, &p, "submit", self.value(n, &p, "text"))),
                    None => {}
                },
                "Tab" => {
                    let fields: Vec<&Path> = self.hits.iter().filter(|h| h.part == Part::Focus).map(|h| &h.path).collect();
                    let next = self.focus.as_ref().and_then(|f| fields.iter().position(|p| *p == f)).map_or(0, |i| i + 1);
                    self.focus = fields.get(next).or(fields.first()).map(|p| (*p).clone());
                }
                "Escape" if self.popup.is_some() => self.popup = None,
                "Escape" => self.focus = None,
                _ => {}
            },
        }
        fired
    }

    /// Valeur montrée : celle des gestes, sinon celle de la vue.
    fn value(&self, n: &Node, path: &Path, name: &str) -> Option<String> {
        self.changed.get(&(path.clone(), name.into())).map(|c| c.value.clone()).or_else(|| declared(n, name))
    }

    /// Change une valeur, et celle de tout ce qui est lié à la même donnée.
    fn set(&mut self, doc: &Document, path: &Path, name: &str, value: String) {
        let (Some(root), Some(n)) = (&doc.root, doc.node(path)) else { return };
        let mut put = |path: Path, n: &Node, name: &str| {
            self.changed.insert((path, name.into()), Changed { element: n.name.clone(), declared: declared(n, name), value: value.clone() });
        };
        put(path.clone(), n, name);
        if let Some(key) = n.attr(&format!("bind:{name}")) {
            root.walk(&mut |p, n, _| {
                for a in n.attrs.iter().filter(|a| a.value == key) {
                    if let Some(name) = a.name.strip_prefix("bind:") {
                        put(p.to_vec(), n, name);
                    }
                }
            });
        }
    }

    fn edit(&mut self, doc: &Document, fired: &mut Vec<Fired>, f: impl Fn(&mut String)) {
        let Some(path) = self.focus.clone() else { return };
        let Some(n) = doc.node(&path) else { return };
        let mut text = self.value(n, &path, "text").unwrap_or_default();
        let before = text.clone();
        f(&mut text);
        if text != before {
            self.set(doc, &path, "text", text.clone());
            fired.push(fire(n, &path, "change", Some(text)));
        }
    }

    /// Suit un curseur ou une poignée tenue.
    fn drag(&mut self, doc: &Document, x: f64, y: f64, fired: &mut Vec<Fired>) {
        let Some(h) = self.grab.clone() else { return };
        let Some(n) = doc.node(&h.path) else { return };
        match h.part {
            Part::Slide(track) => {
                let (min, max, step) = build::range(n);
                let v = min + ((x - track.x) / track.w.max(1.0)).clamp(0.0, 1.0) * (max - min);
                self.set_number(doc, &h.path, n, snap(v, min, max, step), fired);
            }
            Part::Split { area, horizontal, keep_end } => {
                let (at, room) = if horizontal { (x - area.x, area.w) } else { (y - area.y, area.h) };
                let first = at - nativeui_backend_uikit::layout::HANDLE / 2.0;
                let kept = if keep_end { room - at - nativeui_backend_uikit::layout::HANDLE / 2.0 } else { first };
                self.set(doc, &h.path, "position", format!("{}", kept.clamp(0.0, room.max(0.0)).round()));
            }
            _ => {}
        }
    }

    fn set_number(&mut self, doc: &Document, path: &Path, n: &Node, v: f64, fired: &mut Vec<Fired>) {
        let text = format!("{v}");
        if self.value(n, path, "value").as_ref() != Some(&text) {
            self.set(doc, path, "value", text.clone());
            fired.push(fire(n, path, "change", Some(text)));
        }
    }

    /// Clic complet sur une zone.
    fn activate(&mut self, doc: &Document, h: &Hit, fired: &mut Vec<Fired>) {
        let Some(n) = doc.node(&h.path) else { return };
        let mut change = |s: &mut Self, name: &str, value: String| {
            s.set(doc, &h.path, name, value.clone());
            fired.push(fire(n, &h.path, "change", Some(value)));
        };
        match h.part {
            Part::Press => fired.push(fire(n, &h.path, "click", None)),
            Part::Toggle(name, on) => change(self, name, (!on).to_string()),
            Part::Choose(i) => {
                self.popup = None;
                change(self, "selected", i.to_string());
            }
            Part::Tab(i) => change(self, "#tab", i.to_string()),
            Part::Open => self.popup = Some(h.path.clone()).filter(|p| self.popup.as_ref() != Some(p)),
            Part::Dismiss => self.popup = None,
            Part::Close => {
                self.set(doc, &h.path, "visible", "false".into());
                fired.push(fire(n, &h.path, "close", None));
            }
            Part::Step(by) => {
                let (min, max, step) = build::range(n);
                let now = self.value(n, &h.path, "value").and_then(|v| v.parse().ok()).unwrap_or(min);
                self.set_number(doc, &h.path, n, snap(now + by * step, min, max, step), fired);
            }
            Part::Focus | Part::Keyboard | Part::Slide(_) | Part::Split { .. } => {}
        }
    }
}

/// Valeur sur le pas le plus proche, sans les décimales parasites du calcul.
fn snap(v: f64, min: f64, max: f64, step: f64) -> f64 {
    let v = if step > 0.0 { min + ((v - min) / step).round() * step } else { v };
    let v = (v * 1e6).round() / 1e6;
    if max >= min { v.clamp(min, max) } else { min }
}

fn fire(n: &Node, path: &Path, event: &str, value: Option<String>) -> Fired {
    let handler = n.attr(&format!("on:{event}")).or(n.attr("action").filter(|_| event == "click"));
    Fired { path: path.clone(), element: n.name.clone(), event: event.into(), handler: handler.map(String::from), value }
}

pub(crate) fn parse(source: &str) -> Result<Document, String> {
    let doc = Document::parse(source);
    match doc.errors.first() {
        Some(e) => {
            let line = source[..e.span.start].matches('\n').count() + 1;
            Err(format!("ligne {line} : {}", e.message))
        }
        None => Ok(doc),
    }
}

/// Construit la vue sur ce backend et rend son contenu : sert à comparer
/// l'aperçu à `nativeui`.
#[doc(hidden)]
pub fn build_on(source: &str, registry: &Registry, backend: Rc<dyn nativeui_platform::Backend>) -> Option<WidgetId> {
    let doc = Document::parse(source);
    let context = Context::install(backend);
    let _installed = Installed;
    build::build(doc.root.as_ref()?, registry, &context).map(|b| b.root)
}
