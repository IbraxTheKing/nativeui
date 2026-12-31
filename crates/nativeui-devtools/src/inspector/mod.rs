//! Inspecteur d'une application en marche : son arbre de widgets, leurs
//! propriétés, leur place, ses événements et ce que le système n'a pas pu
//! faire, donnés à un outil du poste de développement (Europa nUI).
//!
//! [`Inspector`] enveloppe n'importe quel backend : il retient les mutations
//! et les événements au passage, sans rien demander à l'application. L'outil
//! se connecte à un port local et parle JSON-RPC (en-têtes `Content-Length`,
//! comme LSP), une fois présenté le jeton écrit au démarrage. Le protocole est
//! décrit dans `docs/architecture/outils.md`.
//!
//! Une valeur changée par l'outil va droit au système : l'application n'en
//! sait rien, et la sienne revient dès qu'elle la redonne.

mod edit;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nativeui_backend_android::protocol;
use nativeui_platform::*;
use serde_json::{json, Value};

use crate::model::{self, Widget};

/// Taille maximale d'un message reçu.
const MAX_MESSAGE: usize = 1 << 20;
/// Événements gardés pour un outil qui arrive après.
const KEPT_EVENTS: usize = 300;
/// Longueur montrée d'un événement ou d'une étiquette.
const SHOWN: usize = 300;
/// Entre deux annonces de changement.
const PACE: u64 = 150;

/// Outil connecté.
type Client = Arc<Mutex<TcpStream>>;

pub struct Inspector {
    backend: Rc<dyn Backend>,
    address: String,
    widgets: RefCell<HashMap<WidgetId, Widget>>,
    /// Fenêtres, dialogues et bulles à l'écran.
    shown: RefCell<Vec<WidgetId>>,
    /// Propriétés que l'outil a changées.
    forced: RefCell<HashMap<(WidgetId, String), Prop>>,
    events: RefCell<VecDeque<Value>>,
    count: Cell<u64>,
    clients: RefCell<Vec<Client>>,
    start: Instant,
    /// Annonce de changement déjà prévue.
    pending: Cell<bool>,
}

thread_local! {
    static CURRENT: RefCell<std::rc::Weak<Inspector>> = const { RefCell::new(std::rc::Weak::new()) };
}

impl Inspector {
    /// Observe `backend`. `setting` : le port, 0 pour un port libre, suivi si
    /// besoin de `/jeton` ; l'adresse complète est écrite sur la sortie
    /// standard.
    pub fn start(backend: Rc<dyn Backend>, setting: &str) -> PlatformResult<Rc<Self>> {
        let (port, token) = setting.split_once('/').map_or((setting, None), |(p, t)| (p, Some(t.to_string())));
        let port: u16 = port.parse().map_err(|_| format!("NATIVEUI_INSPECT={setting} : port attendu, 0 pour un port libre"))?;
        let token = token.filter(|t| !t.is_empty()).unwrap_or_else(crate::token);
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("inspecteur : port {port} : {e}"))?;
        let address = format!("127.0.0.1:{}/{token}", listener.local_addr().map_err(|e| e.to_string())?.port());
        println!("NATIVEUI_INSPECT_ADDRESS={address}");
        let _ = io::stdout().flush();
        let ui = backend.dispatcher();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (ui, token) = (ui.clone(), token.clone());
                std::thread::spawn(move || {
                    let _ = serve(stream, &token, &*ui);
                });
            }
        });
        let s = Rc::new(Self {
            backend,
            address,
            widgets: RefCell::default(),
            shown: RefCell::default(),
            forced: RefCell::default(),
            events: RefCell::default(),
            count: Cell::new(0),
            clients: RefCell::default(),
            start: Instant::now(),
            pending: Cell::new(false),
        });
        CURRENT.with(|c| *c.borrow_mut() = Rc::downgrade(&s));
        Ok(s)
    }

    /// `hôte:port/jeton`.
    pub fn address(&self) -> &str {
        &self.address
    }

    fn say(&self, method: &str, params: Value) {
        if !self.clients.borrow().is_empty() {
            let m = json!({"jsonrpc": "2.0", "method": method, "params": params});
            self.clients.borrow_mut().retain(|c| write(c, &m).is_ok());
        }
    }

    /// L'arbre a changé : l'outil relira ce qu'il montre, au plus une fois
    /// toutes les [`PACE`] millisecondes.
    fn touched(&self) {
        if self.clients.borrow().is_empty() || self.pending.replace(true) {
            return;
        }
        let once = || {
            CURRENT.with(|c| c.borrow().upgrade()).into_iter().for_each(|s| {
                s.pending.set(false);
                s.say("changed", json!({}));
            });
            false
        };
        self.backend.start_timer(PACE, Box::new(once));
    }

    /// L'application décrit son interface.
    fn follow(&self, m: &Mutation) {
        let mut widgets = self.widgets.borrow_mut();
        match m {
            Mutation::Create { id, kind } => {
                widgets.insert(*id, Widget::new(*kind));
            }
            Mutation::Set { id, prop } => {
                if let Some(w) = widgets.get_mut(id) {
                    self.forced.borrow_mut().remove(&(*id, model::name(prop)));
                    w.set(prop.clone());
                }
            }
            Mutation::Insert { parent, child, index } => {
                if let Some(p) = widgets.get_mut(parent) {
                    let at = (*index).min(p.children.len());
                    p.children.insert(at, *child);
                }
                if let Some(c) = widgets.get_mut(child) {
                    c.parent = Some(*parent);
                }
            }
            Mutation::Remove { parent, child } => detach(&mut widgets, *parent, *child),
            Mutation::Destroy { id } => {
                if let Some(parent) = widgets.get(id).and_then(|w| w.parent) {
                    detach(&mut widgets, parent, *id);
                }
                widgets.remove(id);
                self.forced.borrow_mut().retain(|(w, _), _| w != id);
                self.shown.borrow_mut().retain(|w| w != id);
            }
            Mutation::Present { window } => {
                let mut shown = self.shown.borrow_mut();
                if !shown.contains(window) {
                    shown.push(*window);
                }
            }
            Mutation::Close { window } => self.shown.borrow_mut().retain(|w| w != window),
        }
    }

    /// Un événement part vers l'application.
    fn witness(&self, e: &UiEvent) {
        let kept = model::kept(e, &self.widgets.borrow());
        if let Some((id, p)) = kept {
            self.forced.borrow_mut().remove(&(id, model::name(&p)));
            if let Some(w) = self.widgets.borrow_mut().get_mut(&id) {
                w.set(p);
            }
            self.touched();
        }
        let secret = matches!(e, UiEvent::TextChanged(id, _) if self.is_secret(*id));
        let detail = if secret { "TextChanged(…)".into() } else { short(&format!("{e:?}")) };
        let name = detail.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_string();
        let target = e.target();
        self.count.set(self.count.get() + 1);
        let event = json!({
            "number": self.count.get(), "time": self.start.elapsed().as_millis() as u64, "name": name, "detail": detail,
            "widget": if target == APP { Value::Null } else { json!(target.0) },
        });
        self.say("event", event.clone());
        let mut events = self.events.borrow_mut();
        events.push_back(event);
        if events.len() > KEPT_EVENTS {
            events.pop_front();
        }
    }

    /// Un mot de passe ne sort pas de l'application.
    fn is_secret(&self, id: WidgetId) -> bool {
        self.widgets.borrow().get(&id).is_some_and(|w| w.kind == WidgetKind::PasswordField)
    }

    fn answer(&self, method: &str, p: &Value) -> Result<Value, String> {
        let id = WidgetId(p["id"].as_u64().unwrap_or(0));
        match method {
            "app" => Ok(self.app()),
            "tree" => Ok(self.tree()),
            "widget" => self.widget(id),
            "set" => {
                let name = p["name"].as_str().unwrap_or_default();
                let prop = edit::parse(name, &p["value"])?;
                if !self.widgets.borrow().contains_key(&id) {
                    return Err("ce widget n'existe plus".into());
                }
                self.forced.borrow_mut().insert((id, name.into()), prop.clone());
                self.backend.apply(Mutation::Set { id, prop });
                self.touched();
                self.widget(id)
            }
            "restore" => {
                let name = p["name"].as_str().unwrap_or_default();
                let own = self.widgets.borrow().get(&id).and_then(|w| w.prop(name).cloned()).or_else(|| edit::default_of(name));
                let prop = own.ok_or_else(|| format!("{name} : l'application n'a jamais donné cette valeur ; relancez-la pour retrouver l'état de départ"))?;
                self.forced.borrow_mut().remove(&(id, name.into()));
                self.backend.apply(Mutation::Set { id, prop });
                self.touched();
                self.widget(id)
            }
            "events" => {
                let since = p["since"].as_u64().unwrap_or(0);
                Ok(self.events.borrow().iter().filter(|e| e["number"].as_u64() > Some(since)).cloned().collect())
            }
            "unsupported" => Ok(unsupported_reports()
                .iter()
                .map(|u| json!({"what": u.what, "platform": format!("{:?}", u.platform), "capability": u.capability.map(|c| format!("{c:?}")), "reason": u.reason}))
                .collect()),
            "photo" => self.photo(id),
            _ => Err(format!("demande « {method} » inconnue")),
        }
    }

    fn app(&self) -> Value {
        let caps = self.backend.capabilities();
        let info = self.backend.system_info();
        let look = self.backend.appearance();
        let list = Capability::ALL.iter().map(|c| {
            let (support, reason) = match caps.support(*c) {
                Support::Supported => ("supported", String::new()),
                Support::Partial { note } => ("partial", note.to_string()),
                Support::NativeOnly { note } => ("native", note.to_string()),
                Support::Unsupported { reason } => ("unsupported", reason.to_string()),
            };
            json!({"name": format!("{c:?}"), "support": support, "note": reason})
        });
        json!({
            "platform": format!("{:?}", caps.platform), "toolkit": caps.toolkit, "locale": self.backend.locale(), "process": std::process::id(),
            "name": std::env::current_exe().ok().and_then(|p| p.file_stem().map(|n| n.to_string_lossy().into_owned())),
            "system": info.os_name, "architecture": info.architecture, "device": info.device_model,
            "dark": look.dark, "highContrast": look.high_contrast, "reducedMotion": look.reduced_motion,
            "capabilities": list.collect::<Vec<_>>(),
        })
    }

    fn tree(&self) -> Value {
        let widgets = self.widgets.borrow();
        let forced: HashSet<WidgetId> = self.forced.borrow().keys().map(|k| k.0).collect();
        // Les racines : fenêtres, dialogues et bulles, celles à l'écran d'abord.
        let shown = self.shown.borrow();
        let mut roots = shown.clone();
        let mut hidden: Vec<_> = widgets.iter().filter(|(id, w)| w.parent.is_none() && !shown.contains(id)).map(|(id, _)| *id).collect();
        hidden.sort_by_key(|w| w.0);
        roots.extend(hidden);
        let mut nodes = Vec::with_capacity(widgets.len());
        let mut left: Vec<WidgetId> = roots.iter().rev().copied().collect();
        while let Some(id) = left.pop() {
            let Some(w) = widgets.get(&id) else { continue };
            nodes.push(json!({
                "id": id.0, "kind": format!("{:?}", w.kind), "parent": w.parent.map(|p| p.0), "label": self.label(id, w),
                "visible": w.flag("Visible").unwrap_or(true) && (w.parent.is_some() || shown.contains(&id)),
                "changed": forced.contains(&id), "bounds": self.bounds_json(id),
            }));
            left.extend(w.children.iter().rev());
        }
        json!({"windows": roots.iter().map(|w| w.0).collect::<Vec<_>>(), "nodes": nodes})
    }

    fn label(&self, id: WidgetId, w: &Widget) -> String {
        if w.kind == WidgetKind::PasswordField {
            return String::new();
        }
        let text = |n: &str| match self.forced.borrow().get(&(id, n.into())).or(w.prop(n)) {
            Some(Prop::Text(s) | Prop::Title(s) | Prop::AccessibleName(s) | Prop::Placeholder(s)) if !s.is_empty() => Some(short(s)),
            _ => None,
        };
        text("Text")
            .or_else(|| text("Title"))
            .or_else(|| text("AccessibleName"))
            .or_else(|| text("Placeholder"))
            .or_else(|| Some(TextSpan::concat(w.spans())).filter(|s| !s.is_empty()).map(|s| short(&s)))
            .unwrap_or_default()
    }

    /// Place dans la fenêtre ; `null` si le système ne la donne pas.
    fn bounds_json(&self, id: WidgetId) -> Value {
        match self.backend.bounds(id) {
            Ok(Some(r)) => json!([r.x, r.y, r.width, r.height]),
            _ => Value::Null,
        }
    }

    fn widget(&self, id: WidgetId) -> Result<Value, String> {
        let widgets = self.widgets.borrow();
        let w = widgets.get(&id).ok_or("ce widget n'existe plus")?;
        let forced = self.forced.borrow();
        let mut names: Vec<&str> = w.props.keys().map(String::as_str).collect();
        names.extend(edit::COMMON.iter().filter(|n| !w.props.contains_key(**n)));
        names.extend(forced.keys().filter(|k| k.0 == id && !w.props.contains_key(&k.1) && !edit::COMMON.contains(&k.1.as_str())).map(|k| k.1.as_str()));
        let secret = w.kind == WidgetKind::PasswordField;
        let props = names.into_iter().map(|name| {
            let own = w.prop(name);
            let change = forced.get(&(id, name.to_string()));
            let hide = secret && name == "Text";
            let value = |p: Option<&Prop>| if hide { json!("…") } else { p.map_or(Value::Null, |p| value(id, p)) };
            json!({
                "name": name, "value": value(change.or(own)), "given": own.is_some(), "changed": change.is_some(),
                "original": if change.is_some() { value(own) } else { Value::Null },
                "editor": if hide { None } else { edit::editor(name) },
            })
        });
        let props: Vec<_> = props.collect();
        let access = match self.backend.accessible_info(id) {
            Ok(Some(_)) if secret => json!({"note": "champ secret"}),
            Ok(Some(a)) => json!({"role": a.role, "name": a.name, "description": a.description, "value": a.value, "hidden": a.hidden}),
            Ok(None) => Value::Null,
            Err(e) => json!({"note": e.to_string()}),
        };
        Ok(json!({
            "id": id.0, "kind": format!("{:?}", w.kind), "label": self.label(id, w), "parent": w.parent.map(|p| p.0),
            "children": w.children.iter().map(|c| c.0).collect::<Vec<_>>(), "classes": w.classes, "bounds": self.bounds_json(id),
            "properties": props, "accessible": access,
        }))
    }

    /// Photo d'une fenêtre, en PNG base64.
    fn photo(&self, window: WidgetId) -> Result<Value, String> {
        let path = std::env::temp_dir().join(format!("nativeui-{}.png", crate::token()));
        let taken = self.backend.grab_to_png(window, &path).map_err(|e| e.to_string());
        let bytes = taken.and_then(|()| std::fs::read(&path).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&path);
        Ok(json!({"png": base64(&bytes?)}))
    }
}

fn detach(widgets: &mut HashMap<WidgetId, Widget>, parent: WidgetId, child: WidgetId) {
    if let Some(p) = widgets.get_mut(&parent) {
        p.children.retain(|c| *c != child);
    }
    if let Some(c) = widgets.get_mut(&child) {
        c.parent = None;
    }
}

/// Valeur montrée par l'outil, dans la forme que `set` accepte.
fn value(id: WidgetId, p: &Prop) -> Value {
    match p {
        Prop::Foreground(c) | Prop::Background(c) | Prop::Tint(c) => c.map_or(Value::Null, |c| json!(edit::color_text(c))),
        Prop::DrawOps(ops) => json!(format!("{} opérations de dessin", ops.len())),
        Prop::ImageData(i) => i.as_ref().map_or(Value::Null, |i| json!(format!("image {} × {}", i.width, i.height))),
        Prop::ListItems(l) => json!(format!("{} lignes", l.len())),
        Prop::TreeItems(l) => json!(format!("{} éléments", l.len())),
        p => {
            let v: Value = serde_json::from_str(&protocol::encode(&Mutation::Set { id, prop: p.clone() }).json).unwrap_or_default();
            v[3].clone()
        }
    }
}

fn short(s: &str) -> String {
    match s.char_indices().nth(SHOWN) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.into(),
    }
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() { LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

// ── Connexion ───────────────────────────────────────────────────────────

fn write(c: &Client, m: &Value) -> io::Result<()> {
    let text = m.to_string();
    let mut s = c.lock().unwrap_or_else(|e| e.into_inner());
    s.write_all(format!("Content-Length: {}\r\n\r\n{text}", text.len()).as_bytes())
}

/// Un message, ou `None` à la fin.
fn read(r: &mut impl BufRead) -> io::Result<Option<Value>> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
    let mut length = None;
    loop {
        let mut line = String::new();
        if r.by_ref().take(1024).read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, v)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().ok();
            }
        }
    }
    let length: usize = length.filter(|n| *n <= MAX_MESSAGE).ok_or_else(|| bad("longueur absente ou trop grande"))?;
    let mut body = vec![0; length];
    r.read_exact(&mut body)?;
    serde_json::from_slice(&body).map(Some).map_err(|e| bad(&e.to_string()))
}

/// Le premier message présente le jeton ; tout autre ferme la connexion : une
/// page web ou un autre compte de la machine n'apprend rien.
fn serve(stream: TcpStream, token: &str, ui: &dyn Dispatcher) -> io::Result<()> {
    // Un outil qui ne lit plus ne bloque pas l'application.
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.set_nodelay(true)?;
    let client: Client = Arc::new(Mutex::new(stream.try_clone()?));
    let mut input = BufReader::new(stream.try_clone()?);
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let first = read(&mut input)?.unwrap_or_default();
    if first["method"] != "hello" || first["params"]["token"] != token {
        return stream.shutdown(Shutdown::Both);
    }
    stream.set_read_timeout(None)?;
    let (c, id) = (client.clone(), first["id"].clone());
    on_ui(ui, move |s| {
        let _ = write(&c, &json!({"jsonrpc": "2.0", "id": id, "result": s.app()}));
        s.clients.borrow_mut().push(c);
    });
    while let Some(m) = read(&mut input)? {
        let Some(id) = m.get("id").cloned() else { continue };
        let c = client.clone();
        on_ui(ui, move |s| {
            let reply = match s.answer(m["method"].as_str().unwrap_or_default(), &m["params"]) {
                Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
                Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": e}}),
            };
            let _ = write(&c, &reply);
        });
    }
    Ok(())
}

fn on_ui(ui: &dyn Dispatcher, f: impl FnOnce(&Inspector) + Send + 'static) {
    ui.invoke(Box::new(move || {
        if let Some(s) = CURRENT.with(|c| c.borrow().upgrade()) {
            f(&s);
        }
    }));
}

// ── Le backend observé ──────────────────────────────────────────────────

impl Backend for Inspector {
    fn apply(&self, m: Mutation) {
        self.follow(&m);
        self.backend.apply(m);
        self.touched();
    }
    fn set_event_sink(&self, sink: EventSink) {
        let me = CURRENT.with(|c| c.borrow().clone());
        self.backend.set_event_sink(Rc::new(move |e| {
            if let Some(s) = me.upgrade() {
                s.witness(&e);
            }
            sink(e);
        }));
    }

    fn capabilities(&self) -> Capabilities {
        self.backend.capabilities()
    }
    fn set_color_scheme(&self, scheme: ColorScheme) {
        self.backend.set_color_scheme(scheme);
    }
    fn set_accent_color(&self, color: Option<Color>) {
        self.backend.set_accent_color(color);
    }
    fn run(&self) {
        self.backend.run();
    }
    fn has_external_loop(&self) -> bool {
        self.backend.has_external_loop()
    }
    fn quit(&self) {
        self.backend.quit();
    }
    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        self.backend.start_timer(interval_ms, callback)
    }
    fn stop_timer(&self, token: TimerToken) {
        self.backend.stop_timer(token);
    }
    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        self.backend.dispatcher()
    }
    fn appearance(&self) -> Appearance {
        self.backend.appearance()
    }
    fn grab_to_png(&self, window: WidgetId, path: &Path) -> PlatformResult<()> {
        self.backend.grab_to_png(window, path)
    }
    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        self.backend.set_clipboard_text(text)
    }
    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        self.backend.request_clipboard_text(callback)
    }
    fn show_dialog(&self, parent: Option<WidgetId>, dialog: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        self.backend.show_dialog(parent, dialog, done)
    }
    fn show_file_dialog(&self, parent: Option<WidgetId>, dialog: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        self.backend.show_file_dialog(parent, dialog, done)
    }
    fn move_to_trash(&self, path: &Path) -> PlatformResult<()> {
        self.backend.move_to_trash(path)
    }
    fn reveal_in_file_manager(&self, path: &Path) -> PlatformResult<()> {
        self.backend.reveal_in_file_manager(path)
    }
    fn bounds(&self, id: WidgetId) -> PlatformResult<Option<Rect>> {
        self.backend.bounds(id)
    }
    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        self.backend.open_uri(uri)
    }
    fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        self.backend.notify(title, body)
    }
    fn announce(&self, source: Option<WidgetId>, text: &str, politeness: Politeness) -> PlatformResult<()> {
        self.backend.announce(source, text, politeness)
    }
    fn accessible_info(&self, id: WidgetId) -> PlatformResult<Option<AccessibleInfo>> {
        self.backend.accessible_info(id)
    }
    fn set_soft_keyboard(&self, window: WidgetId, visible: bool) -> PlatformResult<()> {
        self.backend.set_soft_keyboard(window, visible)
    }
    fn set_orientation_lock(&self, window: WidgetId, lock: OrientationLock) -> PlatformResult<()> {
        self.backend.set_orientation_lock(window, lock)
    }
    fn request_permission(&self, permission: Permission, done: Box<dyn FnOnce(PermissionStatus)>) -> PlatformResult<()> {
        self.backend.request_permission(permission, done)
    }
    fn print_pdf(&self, parent: Option<WidgetId>, title: &str, pdf: &Path, done: Box<dyn FnOnce(PlatformResult<bool>)>) -> PlatformResult<()> {
        self.backend.print_pdf(parent, title, pdf, done)
    }
    fn share(&self, parent: Option<WidgetId>, content: &ShareContent) -> PlatformResult<()> {
        self.backend.share(parent, content)
    }
    fn register_global_shortcut(
        &self,
        shortcut: &Shortcut,
        description: &str,
        pressed: Rc<dyn Fn()>,
        ready: Box<dyn FnOnce(PlatformResult<()>)>,
    ) -> PlatformResult<GlobalShortcutToken> {
        self.backend.register_global_shortcut(shortcut, description, pressed, ready)
    }
    fn unregister_global_shortcut(&self, token: GlobalShortcutToken) {
        self.backend.unregister_global_shortcut(token);
    }
    fn system_info(&self) -> SystemInfo {
        self.backend.system_info()
    }
    fn locale(&self) -> String {
        self.backend.locale()
    }
    fn native(&self) -> Option<&dyn std::any::Any> {
        self.backend.native()
    }
    fn unsupported(&self, capability: Capability, what: &'static str) -> PlatformError {
        self.backend.unsupported(capability, what)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulator::{Options, Simulator};

    struct Tool {
        out: Client,
        input: std::sync::mpsc::Receiver<Value>,
        sim: Rc<Simulator>,
        next: Cell<u64>,
    }

    impl Tool {
        fn connect(address: &str, sim: Rc<Simulator>) -> Self {
            let (host, token) = address.split_once('/').unwrap();
            let stream = TcpStream::connect(host).unwrap();
            let mut input = BufReader::new(stream.try_clone().unwrap());
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                while let Ok(Some(m)) = read(&mut input) {
                    if tx.send(m).is_err() {
                        break;
                    }
                }
            });
            let t = Self { out: Arc::new(Mutex::new(stream)), input: rx, sim, next: Cell::new(0) };
            t.send("hello", json!({"token": token}));
            t
        }

        fn send(&self, method: &str, params: Value) {
            self.next.set(self.next.get() + 1);
            write(&self.out, &json!({"jsonrpc": "2.0", "id": self.next.get(), "method": method, "params": params})).unwrap();
        }

        /// Fait tourner l'application jusqu'au message attendu.
        fn wait(&self, wanted: impl Fn(&Value) -> bool) -> Option<Value> {
            let end = Instant::now() + Duration::from_secs(5);
            while Instant::now() < end {
                self.sim.turn(Duration::from_millis(5));
                match self.input.try_recv() {
                    Ok(m) if wanted(&m) => return Some(m),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return None,
                    _ => {}
                }
            }
            None
        }

        fn ask(&self, method: &str, params: Value) -> Result<Value, String> {
            self.send(method, params);
            let m = self.wait(|m| m["id"] == self.next.get()).expect("réponse");
            if m["error"].is_null() { Ok(m["result"].clone()) } else { Err(m["error"]["message"].as_str().unwrap().into()) }
        }
    }

    const WINDOW: WidgetId = WidgetId(1);
    const COLUMN: WidgetId = WidgetId(2);
    const LABEL: WidgetId = WidgetId(3);
    const SECRET: WidgetId = WidgetId(4);

    fn app() -> (Rc<Inspector>, Rc<Simulator>) {
        let sim = Simulator::start(Options { open: false, ..Options::for_device("iphone").unwrap() }).unwrap();
        let i = Inspector::start(sim.clone(), "0").unwrap();
        i.set_event_sink(Rc::new(|_| {}));
        for (id, kind) in [(WINDOW, WidgetKind::Window), (COLUMN, WidgetKind::Box(Orientation::Vertical)), (LABEL, WidgetKind::Label), (SECRET, WidgetKind::PasswordField)] {
            i.apply(Mutation::Create { id, kind });
        }
        i.apply(Mutation::Insert { parent: WINDOW, child: COLUMN, index: 0 });
        i.apply(Mutation::Insert { parent: COLUMN, child: LABEL, index: 0 });
        i.apply(Mutation::Insert { parent: COLUMN, child: SECRET, index: 1 });
        i.apply(Mutation::Set { id: LABEL, prop: Prop::Text("Bonjour".into()) });
        i.apply(Mutation::Set { id: SECRET, prop: Prop::Text("sésame".into()) });
        i.apply(Mutation::Present { window: WINDOW });
        (i, sim)
    }

    fn property(w: &Value, name: &str) -> Value {
        w["properties"].as_array().unwrap().iter().find(|p| p["name"] == name).cloned().unwrap_or_default()
    }

    #[test]
    fn a_tool_reads_and_changes_the_application() {
        let (i, sim) = app();
        let t = Tool::connect(i.address(), sim);
        let hello = t.wait(|m| m["id"] == 1).unwrap();
        assert_eq!(hello["result"]["platform"], "IOS");

        let tree = t.ask("tree", json!({})).unwrap();
        let nodes = tree["nodes"].as_array().unwrap();
        assert_eq!(nodes.iter().map(|n| n["id"].as_u64().unwrap()).collect::<Vec<_>>(), [1, 2, 3, 4]);
        assert_eq!(nodes[2]["label"], "Bonjour");
        assert!(nodes[2]["bounds"][3].as_f64().unwrap() > 10.0);

        let w = t.ask("set", json!({"id": 3, "name": "Text", "value": "Salut"})).unwrap();
        let text = property(&w, "Text");
        assert_eq!((&text["value"], &text["original"], &text["changed"]), (&json!("Salut"), &json!("Bonjour"), &json!(true)));
        assert!(t.wait(|m| m["method"] == "changed").is_some());
        // L'application redonne sa valeur : elle l'emporte.
        i.apply(Mutation::Set { id: LABEL, prop: Prop::Text("Bonsoir".into()) });
        assert_eq!(property(&t.ask("widget", json!({"id": 3})).unwrap(), "Text")["value"], "Bonsoir");

        t.ask("set", json!({"id": 3, "name": "Margins", "value": [1, 2, 3, 4]})).unwrap();
        let w = t.ask("restore", json!({"id": 3, "name": "Margins"})).unwrap();
        assert_eq!(property(&w, "Margins")["changed"], false);

        assert!(t.ask("set", json!({"id": 3, "name": "Opacity", "value": 3})).is_err());
        assert!(t.ask("set", json!({"id": 3, "name": "DrawOps", "value": 3})).is_err());
        assert!(t.ask("set", json!({"id": 9, "name": "Text", "value": "x"})).is_err());
    }

    #[test]
    fn passwords_stay_in_the_application() {
        let (i, sim) = app();
        let t = Tool::connect(i.address(), sim);
        i.witness(&UiEvent::TextChanged(SECRET, "tulipe".into()));
        let all = [t.ask("tree", json!({})), t.ask("widget", json!({"id": 4})), t.ask("events", json!({}))].map(|r| r.unwrap().to_string()).join("");
        assert!(all.contains("TextChanged"));
        assert!(!all.contains("tulipe") && !all.contains("sésame"), "{all}");
    }

    #[test]
    fn a_wrong_token_closes_the_connection() {
        let (i, sim) = app();
        let t = Tool::connect(&format!("{}x", i.address()), sim);
        assert!(t.wait(|_| true).is_none());
        assert!(t.input.recv().is_err());
    }

    #[test]
    fn base64_pads() {
        assert_eq!([&b""[..], b"a", b"ab", b"abc"].map(base64), ["", "YQ==", "YWI=", "YWJj"]);
    }
}
