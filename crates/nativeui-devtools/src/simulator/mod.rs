//! Simulateur d'iPhone dans une page web.
//!
//! Ce n'est pas l'iPhone : c'est **l'application**, compilée pour le poste de
//! développement, à qui ce backend répond comme iOS. Il annonce les mêmes
//! capacités que le backend UIKit, refuse les mêmes propriétés, place les vues
//! avec la même mise en page (`nativeui-backend-uikit::layout`) et mesure les
//! textes avec les avances de la police d'iOS, relevées sur un vrai simulateur
//! d'Apple. La page ne fait que dessiner et renvoyer les gestes.
//!
//! Ce qu'il ne peut pas dire est dans `docs/architecture/simulateur.md`.

mod device;
mod font;
mod measure;
use crate::model;
mod server;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nativeui_backend_android::protocol;
use nativeui_backend_uikit::layout::{Edges, Size, Tree, FREE};
use nativeui_platform::{Capability as C, *};
use serde_json::{json, Value};

pub use device::{Device, Top, DEVICES};
use font::releve;
use measure::TABS;
use model::Widget;

/// Largeur à partir de laquelle la navigation reste affichée, et la sienne.
const WIDE: f64 = 840.0;
const SIDE: f64 = 280.0;

/// Réglages du simulateur.
#[derive(Clone, Debug)]
pub struct Options {
    /// Appareil imité au départ.
    pub device: Device,
    /// Port local ; 0 : un port libre.
    pub port: u16,
    /// Ouvrir la page dans le navigateur.
    pub open: bool,
}

impl Options {
    /// Réglages pour un appareil de [`DEVICES`] ; `iphone` et `1` donnent le
    /// premier.
    pub fn for_device(id: &str) -> Option<Self> {
        let device = if matches!(id, "iphone" | "1") { DEVICES.first() } else { DEVICES.iter().find(|d| d.id == id) }?;
        Some(Self { device: *device, port: 0, open: true })
    }
}

type Job = Box<dyn FnOnce() + Send>;

enum Message {
    Job(Job),
    Page(server::Request),
}

struct Queue(Mutex<Sender<Message>>);

impl Dispatcher for Queue {
    fn invoke(&self, f: Job) {
        let _ = self.0.lock().unwrap_or_else(|e| e.into_inner()).send(Message::Job(f));
    }
}

struct Timer {
    id: u64,
    due: Instant,
    every: Duration,
    call: Rc<RefCell<Box<dyn FnMut() -> bool>>>,
}

/// Feuille ouverte dans la page, qui attend sa réponse.
struct Question {
    message: Value,
    done: Box<dyn FnOnce(&Value)>,
}

/// Réglages de l'appareil, changés depuis la page.
struct Phone {
    device: Device,
    landscape: bool,
    dark: bool,
    keyboard: bool,
    /// Taille du texte (Dynamic Type) ; 1 : celle d'origine.
    text_scale: f64,
    lock: OrientationLock,
    reduced_motion: bool,
    high_contrast: bool,
}

#[derive(Default)]
struct State {
    widgets: HashMap<WidgetId, Widget>,
    tree: Tree,
    /// Fenêtres montrées, la plus récente à la fin ; dialogues et bulles.
    windows: Vec<WidgetId>,
    popups: Vec<WidgetId>,
    /// Dialogues étirés en grand.
    large: Vec<WidgetId>,
    drawer: bool,
    reported: HashMap<WidgetId, ScreenMetrics>,
    canvas: HashMap<WidgetId, (f64, f64)>,
    scroll: HashMap<WidgetId, f64>,
    viewports: HashMap<WidgetId, (f64, f64)>,
    /// Cadre absolu de chaque widget affiché, dans sa fenêtre.
    places: HashMap<WidgetId, Rect>,
    /// Marges sous les barres d'une zone `edge-to-edge`.
    insets: HashMap<WidgetId, (f64, f64)>,
}

/// Le backend. Voir l'en-tête du module.
pub struct Simulator {
    state: RefCell<State>,
    phone: RefCell<Phone>,
    accent: Cell<Option<Color>>,
    scheme: Cell<ColorScheme>,
    sink: RefCell<Option<EventSink>>,
    waiting: RefCell<VecDeque<UiEvent>>,
    inbox: Receiver<Message>,
    outbox: Sender<Message>,
    pages: RefCell<Vec<Sender<String>>>,
    /// Changements pas encore envoyés.
    changes: RefCell<Vec<Value>>,
    /// Derniers cadres envoyés.
    frames: RefCell<BTreeMap<u64, Value>>,
    chrome: RefCell<BTreeMap<u64, Value>>,
    screen: RefCell<Value>,
    dirty: Cell<bool>,
    timers: RefCell<Vec<Timer>>,
    questions: RefCell<BTreeMap<u64, Question>>,
    next: Cell<u64>,
    running: Cell<bool>,
    blobs: server::Blobs,
    clipboard: RefCell<String>,
    permissions: RefCell<HashMap<Permission, PermissionStatus>>,
    url: String,
    french: bool,
}

/// Capacités du backend UIKit d'iOS 26, moins celles qu'une page web n'a pas.
fn capabilities() -> Capabilities {
    use NativeMaterial as N;
    let ios = releve()["appareil"]["ios"].as_str().unwrap_or("26.0.0");
    let mut v = ios.split('.').filter_map(|n| n.parse().ok()).chain(std::iter::repeat(0));
    let os = OsVersion::new(v.next().unwrap_or(26), v.next().unwrap_or(0), v.next().unwrap_or(0));
    let mut caps = Capabilities::new(Platform::IOS, os, format!("Simulateur web (iOS {}.{})", os.major, os.minor))
        .with_supported(&[
            C::Widgets,
            C::Windows,
            C::MessageDialogs,
            C::ClipboardWrite,
            C::ClipboardRead,
            C::OpenUri,
            C::SystemAppearance,
            C::Timers,
            C::Canvas,
            C::NativeBlur,
            C::SystemNotifications,
            C::WidgetBounds,
            C::NativeAnimations,
            C::AdaptiveSidebar,
            C::ContextMenus,
            C::RichText,
            C::WindowFocusEvents,
            C::Share,
            C::ViewportEvents,
            C::IncrementalLists,
            C::AppSuspendResume,
            C::ScreenMetrics,
            C::Touch,
            C::SoftKeyboard,
            C::OrientationLock,
            C::Permissions,
        ])
        .with(C::Accessibility, Support::partial("rôles et noms donnés à la page ; VoiceOver s'essaie sur un appareil"))
        .with(C::AccessibilityAnnouncements, Support::partial("affichées en sous-titre, pas lues"))
        .with(C::CanvasIme, Support::partial("texte composé reçu une fois terminé"))
        .with(C::FocusEvents, Support::partial("champs et vues dessinées ; les autres contrôles n'ont pas de focus clavier que l'application puisse lire"))
        .with(C::FileDialogs, Support::partial("ouverture seulement : iOS donne une copie du fichier choisi ; ni dossier, ni enregistrement"))
        .with(C::Trash, Support::unsupported("iOS n'a pas de corbeille pour les chemins de fichiers"))
        .with(C::RevealInFileManager, Support::unsupported("iOS ne permet pas d'ouvrir Fichiers sur un chemin"))
        .with(C::GlobalShortcuts, Support::unsupported("iOS ne donne pas le clavier aux applications en arrière-plan"))
        .with(C::FileDrop, Support::partial("fichiers copiés dans un dossier temporaire ; les lignes d'une liste ne se glissent pas"));
    for c in [C::Printing, C::FileDrag, C::WindowCapture, C::NativeHandles, C::AccessibilityInspection] {
        caps = caps.with(c, Support::unsupported("présente sur iOS, absente du simulateur web"));
    }
    caps.surface_materials = vec![
        N::LiquidGlass(GlassStyle::Regular),
        N::LiquidGlass(GlassStyle::Clear),
        N::Vibrancy(VibrancyKind::Sidebar),
        N::Vibrancy(VibrancyKind::Popover),
        N::Vibrancy(VibrancyKind::Menu),
        N::Vibrancy(VibrancyKind::HudWindow),
    ];
    caps.validation = Validation::Starts;
    caps
}

/// Hauteur des barres, relevée : ce que la fenêtre perd entre deux états.
fn bar_heights() -> (f64, f64, f64) {
    let e = &releve()["ecran"];
    let n = |state: &str, i: usize| e[state][i].as_f64();
    let height = releve()["appareil"]["height"].as_f64().unwrap_or(874.0);
    let safe = n("nue", 2).unwrap_or(62.0);
    let bar = height - safe - n("titre", 1).unwrap_or(height - safe - 54.0);
    let search = n("titre", 1).zip(n("recherche", 1)).map_or(52.0, |(a, b)| a - b);
    let tabs = n("onglets", 4).unwrap_or(83.0) - n("nue", 4).unwrap_or(34.0);
    (bar, search, tabs)
}

fn keyboard_height(d: &Device, landscape: bool) -> f64 {
    let phone = releve()["ecran"]["clavier"][6].as_f64().filter(|h| *h > 100.0).unwrap_or(336.0);
    match (d.is_pad(), landscape) {
        (true, false) => 330.0,
        (true, true) => 420.0,
        (false, true) => 230.0,
        // Sans zone du bas, le clavier est plus bas d'autant.
        (false, false) => phone - 34.0 + d.safe_bottom,
    }
}

impl Simulator {
    /// Démarre le serveur local et, sauf avis contraire, ouvre la page.
    pub fn start(options: Options) -> PlatformResult<Rc<Self>> {
        let (outbox, inbox) = std::sync::mpsc::channel();
        let blobs: server::Blobs = Arc::default();
        let files = std::env::temp_dir().join(format!("nativeui-simulateur-{}", crate::token()));
        let send = Mutex::new(outbox.clone());
        let (_, url) = server::start(
            options.port,
            blobs.clone(),
            files,
            Box::new(move |r| {
                let _ = send.lock().unwrap_or_else(|e| e.into_inner()).send(Message::Page(r));
            }),
        )
        .map_err(|e| format!("simulateur : port {} indisponible ({e})", options.port))?;
        // Sur sa ligne et sans traduction : Europa nUI la lit.
        println!("NATIVEUI_SIMULATOR_URL={url}");
        eprintln!("Simulateur d'iPhone : ouvrez {url}");
        if options.open {
            open_browser(&url);
        }
        let lang = system_locale();
        let mut state = State::default();
        state.tree.rtl = ["ar", "he", "fa", "ur"].iter().any(|l| lang.starts_with(l));
        Ok(Rc::new(Self {
            state: RefCell::new(state),
            phone: RefCell::new(Phone {
                device: options.device,
                landscape: false,
                dark: false,
                keyboard: false,
                text_scale: 1.0,
                lock: OrientationLock::Free,
                reduced_motion: false,
                high_contrast: false,
            }),
            accent: Cell::new(None),
            scheme: Cell::new(ColorScheme::System),
            sink: RefCell::default(),
            waiting: RefCell::default(),
            inbox,
            outbox,
            pages: RefCell::default(),
            changes: RefCell::default(),
            frames: RefCell::default(),
            chrome: RefCell::default(),
            screen: RefCell::default(),
            dirty: Cell::new(true),
            timers: RefCell::default(),
            questions: RefCell::default(),
            next: Cell::new(1),
            running: Cell::new(false),
            blobs,
            clipboard: RefCell::default(),
            permissions: RefCell::default(),
            url,
            french: lang.starts_with("fr"),
        }))
    }

    /// Adresse de la page.
    pub fn url(&self) -> &str {
        &self.url
    }

    fn label(&self, french: &str, english: &str) -> String {
        if self.french { french.into() } else { english.into() }
    }

    fn id(&self) -> u64 {
        let n = self.next.get();
        self.next.set(n + 1);
        n
    }

    fn emit(&self, e: UiEvent) {
        self.waiting.borrow_mut().push_back(e);
    }

    fn change(&self, v: Value) {
        self.changes.borrow_mut().push(v);
    }

    /// Un tour de boucle : attend au plus `limit`, puis traite tout ce qui est
    /// arrivé et envoie les changements.
    #[doc(hidden)]
    pub fn turn(&self, limit: Duration) {
        let next = self.timers.borrow().iter().map(|t| t.due).min();
        let wait = next.map_or(limit, |d| d.saturating_duration_since(Instant::now()).min(limit));
        // Le premier tour affiche ce que l'application a construit.
        let wait = if self.dirty.get() || !self.waiting.borrow().is_empty() { Duration::ZERO } else { wait };
        match self.inbox.recv_timeout(wait) {
            Ok(m) => {
                self.receive(m);
                while let Ok(m) = self.inbox.try_recv() {
                    self.receive(m);
                }
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        }
        self.fire_timers();
        self.settle();
        self.send();
    }

    fn receive(&self, m: Message) {
        match m {
            Message::Job(f) => f(),
            Message::Page(server::Request::Opened(page)) => {
                self.settle();
                self.send();
                let _ = page.send(self.snapshot().to_string());
                self.pages.borrow_mut().push(page);
            }
            Message::Page(server::Request::Events(body)) => {
                for e in serde_json::from_str::<Value>(&body).ok().as_ref().and_then(Value::as_array).into_iter().flatten() {
                    self.page_event(e);
                    self.deliver();
                }
            }
        }
    }

    fn fire_timers(&self) {
        let now = Instant::now();
        let due: Vec<_> = self.timers.borrow().iter().filter(|t| t.due <= now).map(|t| (t.id, t.call.clone())).collect();
        for (id, call) in due {
            // Un minuteur précédent a pu arrêter celui-ci.
            if !self.timers.borrow().iter().any(|t| t.id == id) {
                continue;
            }
            let again = (call.borrow_mut())();
            let mut timers = self.timers.borrow_mut();
            if again {
                if let Some(t) = timers.iter_mut().find(|t| t.id == id) {
                    t.due = Instant::now().max(t.due + t.every);
                }
            } else {
                timers.retain(|t| t.id != id);
            }
        }
    }

    fn deliver(&self) {
        loop {
            // Séparé de la boucle : l'application peut émettre à son tour.
            let next = self.waiting.borrow_mut().pop_front();
            let Some(e) = next else { return };
            let sink = self.sink.borrow().clone();
            if let Some(s) = sink {
                s(e);
            }
        }
    }

    /// Met en page jusqu'à ce que l'application ne change plus rien. Borné :
    /// une application qui répond sans fin à sa taille ne bloque pas la page.
    fn settle(&self) {
        for _ in 0..8 {
            self.deliver();
            if !self.dirty.replace(false) {
                return;
            }
            self.layout();
        }
    }

    // ── Mise en page ────────────────────────────────────────────────────

    fn layout(&self) {
        let phone = self.phone.borrow();
        let (width, height) = phone.device.size(phone.landscape);
        let safe = phone.device.safe(phone.landscape);
        let scale = phone.text_scale;
        let keyboard = if phone.keyboard { keyboard_height(&phone.device, phone.landscape) } else { 0.0 };
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let (widgets, tree) = (&state.widgets, &state.tree);
        let measure = |id: u64, room: Size| widgets.get(&WidgetId(id)).map_or(Size::default(), |w| measure::measure(w, room, scale));
        let mut frames = BTreeMap::new();
        let mut chrome = BTreeMap::new();
        let mut events = Vec::new();
        let mut places = HashMap::new();
        let mut insets = HashMap::new();
        let (bar_h, search_h, tabs_h) = bar_heights();

        for id in state.windows.iter().chain(&state.popups) {
            let Some(w) = widgets.get(id) else { continue };
            let (origin, size, edges);
            if w.kind == WidgetKind::Window {
                let tabs = w.has_class("tabs");
                let (items, footer) = w.navigation();
                let shows = |n: &str| !w.string(n).is_empty();
                let over = state.windows.len() > 1 && state.windows.first() != Some(id);
                let buttons = matches!(w.prop("ToolbarActions"), Some(Prop::ToolbarActions(a)) if !a.is_empty()) || matches!(w.prop("MenuBar"), Some(Prop::MenuBar(m)) if !m.is_empty());
                let search = matches!(w.prop("Search"), Some(Prop::Search(Some(_))));
                let bar = shows("Title") || shows("PageTitle") || w.on("BackEnabled") || over || (!items.is_empty() && !tabs) || buttons || search;
                let bar_bottom = safe.top as f64 + if bar { bar_h + if search { search_h } else { 0.0 } } else { 0.0 };
                let wide = width >= WIDE;
                let permanent = !(items.is_empty() && footer.is_empty()) && !tabs && wide && w.flag("SidebarVisible").unwrap_or(true);
                let taken = if permanent { SIDE + safe.left as f64 } else { 0.0 };
                let has_tabs = tabs && !items.is_empty();
                let at_top = has_tabs && phone.device.is_pad();
                let top = if bar && !tabs { bar_bottom } else { 0.0 };
                let frame = Size::new(width - taken, (height - top).max(0.0));
                let area = Insets::new(
                    if bar && !tabs { 0.0 } else { (bar_bottom + if at_top && !bar { tabs_h } else { 0.0 }) as f32 },
                    safe.right,
                    safe.bottom + if has_tabs && !at_top { tabs_h as f32 } else { 0.0 },
                    if permanent { 0.0 } else { safe.left },
                );
                let metrics = ScreenMetrics {
                    width: frame.w as f32,
                    height: frame.h as f32,
                    orientation: if phone.landscape { ScreenOrientation::LandscapeLeft } else { ScreenOrientation::Portrait },
                    safe_area: area,
                    keyboard: keyboard as f32,
                };
                let old = state.reported.insert(*id, metrics);
                if old.is_none_or(|o| (o.width, o.height) != (metrics.width, metrics.height)) {
                    events.push(UiEvent::Resized { window: *id, width: metrics.width.round() as i32, height: metrics.height.round() as i32 });
                }
                if old != Some(metrics) {
                    events.push(UiEvent::ScreenChanged { window: *id, metrics });
                }
                origin = (if tree.rtl { 0.0 } else { taken }, top);
                size = frame;
                // Bords que le contenu d'une fenêtre à onglets longe.
                edges = Some((bar_bottom + if at_top && !bar { tabs_h } else { 0.0 }, height - area.bottom as f64));
                chrome.insert(
                    id.0,
                    json!({
                        "kind": "window", "bar": bar, "barHeight": bar_h, "searchHeight": search_h, "over": over, "tabs": has_tabs, "tabsTop": at_top,
                        "tabsHeight": tabs_h, "permanent": permanent, "drawer": state.drawer && !permanent && !wide, "side": SIDE,
                        "x": origin.0, "y": origin.1, "w": size.w, "h": size.h,
                    }),
                );
            } else if w.kind == WidgetKind::Dialog {
                // Feuille à mi-hauteur, étirable. Une demande de taille ne
                // compte que sur iPad, comme `preferredContentSize`.
                let large = state.large.contains(id) || phone.landscape || keyboard > 0.0;
                let full = height - safe.top as f64 - 10.0;
                let h = if phone.device.is_pad() { full.min(700.0) } else if large { full } else { (height * 0.5).round() };
                let sheet_w = if phone.device.is_pad() { width.min(580.0) } else { width };
                let bottom = (safe.bottom as f64).max(keyboard);
                size = Size::new(sheet_w - (safe.left + safe.right) as f64, (h - bar_h - bottom).max(0.0));
                origin = ((width - sheet_w) / 2.0 + safe.left as f64, height - h + bar_h);
                edges = None;
                chrome.insert(id.0, json!({ "kind": "sheet", "large": large, "sheetWidth": sheet_w, "sheetHeight": h, "barHeight": bar_h, "x": safe.left, "y": bar_h, "w": size.w, "h": size.h }));
            } else {
                let wanted = match w.prop("DefaultSize") {
                    Some(Prop::DefaultSize { width, height }) => (*width as f64, *height as f64),
                    _ => (320.0, 0.0),
                };
                let w = if wanted.0 > 0.0 { wanted.0 } else { 320.0 }.min(width - 20.0);
                let natural = tree.natural(id.0, Size::new(w, FREE), &measure);
                size = if wanted.1 > 0.0 { Size::new(w, wanted.1) } else { Size::new(natural.w, natural.h.min(height * 0.7)) };
                origin = (0.0, 0.0);
                edges = None;
                chrome.insert(id.0, json!({ "kind": "popover", "w": size.w, "h": size.h }));
            }

            let mut stack: HashMap<u64, (f64, f64)> = HashMap::from([(id.0, origin)]);
            places.insert(*id, Rect::new(origin.0, origin.1, size.w, size.h));
            for p in tree.layout(id.0, size, &measure).into_iter().skip(1) {
                let Some(w) = widgets.get(&WidgetId(p.id)) else { continue };
                let parent = w.parent.and_then(|p| stack.get(&p.0)).copied().unwrap_or(origin);
                let at = (parent.0 + p.x, parent.1 + p.y);
                places.insert(WidgetId(p.id), Rect::new(at.0, at.1, p.w, p.h));
                let mut f = json!([r2(p.x), r2(p.y), r2(p.w), r2(p.h)]);
                let list = f.as_array_mut().expect("tableau");
                let mut inside = at;
                if let Some(content) = p.content {
                    let (mut top, mut bottom) = (0.0, 0.0);
                    if let (Some((a, b)), true) = (edges, w.has_class("edge-to-edge")) {
                        top = if w.has_class("bleed-top") { 0.0 } else { (a - at.1).max(0.0) };
                        bottom = (at.1 + p.h - b).max(0.0);
                    }
                    insets.insert(WidgetId(p.id), (top, bottom));
                    inside.1 += top - state.scroll.get(&WidgetId(p.id)).copied().unwrap_or(0.0);
                    list.push(json!({ "content": r2(content), "top": r2(top), "bottom": r2(bottom) }));
                    if w.on("ReportViewport") {
                        let y = state.scroll.get(&WidgetId(p.id)).copied().unwrap_or(0.0) - top;
                        if state.viewports.insert(WidgetId(p.id), (y, p.h)) != Some((y, p.h)) {
                            events.push(UiEvent::ViewportChanged { id: WidgetId(p.id), offset: y, height: p.h });
                        }
                    }
                } else if let Some(lines) = measure::lines(w, p.w, scale) {
                    let heights = measure::line_heights(w, &lines, scale);
                    list.push(json!({ "lines": lines, "heights": heights }));
                } else if matches!(w.kind, WidgetKind::Splitter(_)) {
                    if let Some(m) = tree.handle_middle(p.id, Size::new(p.w, p.h), &measure) {
                        list.push(json!({ "handle": r2(if tree.rtl { p.w - m } else { m }) }));
                    }
                } else if matches!(w.kind, WidgetKind::ItemList | WidgetKind::Tree) {
                    list.push(json!({ "row": measure::row_height(w, scale) }));
                } else if w.kind == WidgetKind::Expander {
                    list.push(json!({ "header": measure::header_height(w, scale) }));
                } else if w.kind == WidgetKind::Canvas && state.canvas.insert(WidgetId(p.id), (p.w, p.h)) != Some((p.w, p.h)) {
                    events.push(UiEvent::CanvasResized(WidgetId(p.id), p.w as f32, p.h as f32));
                }
                stack.insert(p.id, inside);
                frames.insert(p.id, f);
            }
        }
        state.places = places;
        state.insets = insets;
        drop(phone);
        events.into_iter().for_each(|e| self.emit(e));

        // Seuls les cadres qui ont changé partent.
        let mut old = self.frames.borrow_mut();
        let mut moved: Vec<Value> = frames.iter().filter(|(id, f)| old.get(id) != Some(f)).map(|(id, f)| json!([id, f])).collect();
        moved.extend(old.keys().filter(|id| !frames.contains_key(id)).map(|id| json!([id, null])));
        if !moved.is_empty() {
            self.change(json!(["frames", moved]));
        }
        *old = frames;
        drop(old);
        let mut old = self.chrome.borrow_mut();
        for (id, c) in chrome.iter().filter(|(id, c)| old.get(id) != Some(c)) {
            self.change(json!(["chrome", id, c]));
        }
        *old = chrome;
    }

    // ── Envoi à la page ─────────────────────────────────────────────────

    fn screen_now(&self) -> Value {
        let p = self.phone.borrow();
        let (width, height) = p.device.size(p.landscape);
        let safe = p.device.safe(p.landscape);
        json!({
            "device": p.device.id, "name": p.device.name, "width": width, "height": height, "radius": p.device.radius,
            "top": format!("{:?}", p.device.top), "pad": p.device.is_pad(), "safe": [safe.top, safe.right, safe.bottom, safe.left],
            "landscape": p.landscape, "dark": self.is_dark(&p), "deviceDark": p.dark, "keyboard": keyboard_height(&p.device, p.landscape), "keyboardShown": p.keyboard,
            "textScale": p.text_scale, "accent": self.accent.get().map(protocol::color), "accentDark": self.accent.get().is_some_and(|c| c.luminance() > 0.45),
            "reducedMotion": p.reduced_motion, "highContrast": p.high_contrast, "rtl": self.state.borrow().tree.rtl, "french": self.french,
            "devices": DEVICES.iter().map(|d| json!([d.id, d.name])).collect::<Vec<_>>(),
        })
    }

    fn send(&self) {
        let screen = self.screen_now();
        if *self.screen.borrow() != screen {
            self.changes.borrow_mut().insert(0, json!(["screen", screen]));
            *self.screen.borrow_mut() = screen;
        }
        let changes = std::mem::take(&mut *self.changes.borrow_mut());
        if changes.is_empty() || self.pages.borrow().is_empty() {
            return;
        }
        let text = Value::Array(changes).to_string();
        self.pages.borrow_mut().retain(|p| p.send(text.clone()).is_ok());
    }

    /// Tout, pour une page qui s'ouvre.
    fn snapshot(&self) -> Value {
        let s = self.state.borrow();
        let mut out = vec![json!(["reset"]), json!(["screen", self.screen_now()])];
        let mut ids: Vec<_> = s.widgets.keys().copied().collect();
        ids.sort();
        for id in &ids {
            let w = &s.widgets[id];
            out.push(encode(&Mutation::Create { id: *id, kind: w.kind }));
            out.extend(w.props.values().map(|p| self.encode_prop(*id, p)));
            out.extend(w.classes.iter().map(|c| json!(["set", id.0, "StyleClass", c])));
        }
        for id in &ids {
            out.extend(s.widgets[id].children.iter().enumerate().map(|(index, child)| json!(["insert", id.0, child.0, index])));
        }
        out.extend(s.windows.iter().chain(&s.popups).map(|w| json!(["present", w.0])));
        out.push(json!(["frames", self.frames.borrow().iter().map(|(id, f)| json!([id, f])).collect::<Vec<_>>()]));
        out.extend(self.chrome.borrow().iter().map(|(id, c)| json!(["chrome", id, c])));
        out.extend(s.scroll.iter().map(|(id, y)| json!(["scrolled", id.0, y])));
        out.extend(self.questions.borrow().values().map(|q| q.message.clone()));
        Value::Array(out)
    }

    /// Propriété en JSON ; dessins et images sont lus à part par la page.
    fn encode_prop(&self, id: WidgetId, p: &Prop) -> Value {
        match p {
            Prop::DrawOps(_) => json!(["set", id.0, "DrawOps", self.id()]),
            Prop::ImageData(d) => json!(["set", id.0, "ImageData", d.as_ref().map(|d| json!([self.id(), d.width, d.height]))]),
            p => encode(&Mutation::Set { id, prop: p.clone() }),
        }
    }

    fn store_blob(&self, id: WidgetId, p: &Prop) {
        let mut blobs = self.blobs.lock().unwrap_or_else(|e| e.into_inner());
        match p {
            Prop::DrawOps(ops) => {
                blobs.insert(format!("d{}", id.0), Arc::new(server::drawing(ops)));
            }
            Prop::ImageData(Some(d)) => {
                blobs.insert(format!("i{}", id.0), d.rgba.clone());
            }
            Prop::ImageData(None) => {
                blobs.remove(&format!("i{}", id.0));
            }
            _ => {}
        }
    }

    // ── Événements de la page ───────────────────────────────────────────

    fn page_event(&self, v: &Value) {
        if v[0] == "sim" {
            self.device_event(v);
            self.dirty.set(true);
            return;
        }
        let Some(e) = protocol::decode_event(&v.to_string()) else { return };
        // Seul le dessin d'un widget absent est refusé : l'application a pu le
        // retirer pendant que l'événement voyageait.
        if e.target() != APP && !self.state.borrow().widgets.contains_key(&e.target()) {
            return;
        }
        let changed = model::kept(&e, &self.state.borrow().widgets);
        if let Some((id, p)) = changed {
            self.keep(id, p, !matches!(e, UiEvent::TextChanged(..)));
        }
        match &e {
            UiEvent::NavigationSelected(..) => self.state.borrow_mut().drawer = false,
            UiEvent::SidebarToggled(id, on) => {
                let wide = self.phone.borrow().device.size(self.phone.borrow().landscape).0 >= WIDE;
                if wide {
                    self.keep(*id, Prop::SidebarVisible(*on), true);
                } else {
                    self.state.borrow_mut().drawer = *on;
                }
            }
            _ => {}
        }
        self.dirty.set(true);
        self.emit(e);
    }

    /// Valeur changée par l'utilisateur. `echo` : les autres pages la reçoivent
    /// aussi ; pas un texte en cours de frappe, qui reviendrait en retard.
    fn keep(&self, id: WidgetId, p: Prop, echo: bool) {
        if echo {
            self.change(self.encode_prop(id, &p));
        }
        self.structure(id, &p);
        if let Some(w) = self.state.borrow_mut().widgets.get_mut(&id) {
            w.set(p);
        }
        self.after_set(id);
    }

    fn device_event(&self, v: &Value) {
        let id = WidgetId(v[2].as_u64().unwrap_or(0));
        match v[1].as_str().unwrap_or_default() {
            "keyboard" => self.phone.borrow_mut().keyboard = v[2] == true,
            "scroll" => {
                let y = v[3].as_f64().unwrap_or(0.0);
                self.state.borrow_mut().scroll.insert(id, y);
            }
            "sheet" => {
                let mut s = self.state.borrow_mut();
                s.large.retain(|x| *x != id);
                if v[3] == true {
                    s.large.push(id);
                }
            }
            "device" => {
                if let Some(d) = DEVICES.iter().find(|d| v[2] == d.id) {
                    self.phone.borrow_mut().device = *d;
                }
            }
            "rotate" => {
                let mut p = self.phone.borrow_mut();
                let wanted = !p.landscape;
                if p.lock == OrientationLock::Free {
                    p.landscape = wanted;
                }
            }
            "dark" => {
                self.phone.borrow_mut().dark = v[2] == true;
                self.appearance_changed();
            }
            "textScale" => {
                let k = v[2].as_f64().unwrap_or(1.0).clamp(0.5, 3.5);
                self.phone.borrow_mut().text_scale = k;
                let headers: Vec<_> = self.state.borrow().widgets.iter().filter(|(_, w)| w.kind == WidgetKind::Expander).map(|(id, _)| *id).collect();
                headers.into_iter().for_each(|id| self.after_set(id));
            }
            "reducedMotion" => {
                self.phone.borrow_mut().reduced_motion = v[2] == true;
                self.appearance_changed();
            }
            "highContrast" => {
                self.phone.borrow_mut().high_contrast = v[2] == true;
                self.appearance_changed();
            }
            "suspend" => {
                let on = v[2] == true;
                let window = self.state.borrow().windows.last().copied();
                if let Some(w) = window {
                    self.emit(UiEvent::Lifecycle(LifecycleEvent::WindowActivated(w, !on)));
                }
                self.emit(UiEvent::Lifecycle(if on { LifecycleEvent::ApplicationSuspended } else { LifecycleEvent::ApplicationResumed }));
            }
            "clipboard" => *self.clipboard.borrow_mut() = v[2].as_str().unwrap_or_default().into(),
            "reply" => {
                let q = self.questions.borrow_mut().remove(&id.0);
                if let Some(q) = q {
                    // Fermée aussi dans les autres pages.
                    self.change(json!(["answered", id.0]));
                    if let (Some(p), "permission") = (permission_named(&q.message[3]["name"]), q.message[2].as_str().unwrap_or_default()) {
                        self.permissions.borrow_mut().insert(p, protocol::permission_status(&v[3]));
                    }
                    (q.done)(&v[3]);
                }
            }
            "stop" => self.running.set(false),
            _ => {}
        }
    }

    fn ask(&self, message: impl FnOnce(u64) -> Value, done: Box<dyn FnOnce(&Value)>) {
        let id = self.id();
        let message = message(id);
        self.change(message.clone());
        self.questions.borrow_mut().insert(id, Question { message, done });
    }

    // ── Apparence ───────────────────────────────────────────────────────

    fn is_dark(&self, p: &Phone) -> bool {
        match self.scheme.get() {
            ColorScheme::Dark => true,
            ColorScheme::Light => false,
            ColorScheme::System => p.dark,
        }
    }

    fn accent_now(&self) -> Color {
        self.accent.get().unwrap_or_else(|| {
            let dark = self.is_dark(&self.phone.borrow());
            let hex = releve()["couleurs"]["systemBlueColor"][usize::from(dark)].as_str().unwrap_or("#007affff");
            let n = |i: usize| u8::from_str_radix(hex.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
            Color::rgb(n(1), n(3), n(5))
        })
    }

    fn appearance_changed(&self) {
        self.dirty.set(true);
        self.emit(UiEvent::Appearance(self.appearance()));
        let (dark, accent) = (self.appearance().dark, self.accent_now());
        let canvases: Vec<_> = self.state.borrow().widgets.iter().filter(|(_, w)| w.kind == WidgetKind::Canvas).map(|(id, _)| *id).collect();
        for id in canvases {
            self.emit(UiEvent::CanvasAppearance(id, CanvasAppearance { dark, accent }));
        }
    }

    // ── Arbre ───────────────────────────────────────────────────────────

    /// Effet d'une propriété sur la mise en page (`uikit/props.rs`,
    /// `set_layout`).
    fn structure(&self, id: WidgetId, p: &Prop) {
        let mut state = self.state.borrow_mut();
        let Some(kind) = state.widgets.get(&id).map(|w| w.kind) else { return };
        let Some(n) = state.tree.nodes.get_mut(&id.0) else { return };
        let edges = |m: &Margins| Edges { top: m.top as f64, right: m.right as f64, bottom: m.bottom as f64, left: m.left as f64 };
        match p {
            Prop::HExpand(v) => n.hexpand = Some(*v),
            Prop::VExpand(v) => n.vexpand = Some(*v),
            Prop::HAlign(a) => n.halign = *a,
            Prop::VAlign(a) => n.valign = *a,
            Prop::Margins(m) if kind == WidgetKind::Window => n.padding = edges(m),
            Prop::Margins(m) => n.margins = edges(m),
            Prop::Padding(m) if kind.is_container() && !matches!(kind, WidgetKind::Expander | WidgetKind::TabView) => n.padding = edges(m),
            Prop::MinSize { width, height } => n.min = Size::new((*width).max(0) as f64, (*height).max(0) as f64),
            Prop::MaxWidth(w) => n.max_width = (*w > 0).then_some(*w as f64),
            Prop::GridCell { row, column, row_span, column_span } => {
                let at = |v: i32| v.max(0) as usize;
                n.cell = (at(*row), at(*column), at(*row_span).max(1), at(*column_span).max(1));
            }
            Prop::Spacing(s) => (n.spacing, n.row_spacing, n.column_spacing) = (*s as f64, *s as f64, *s as f64),
            Prop::RowSpacing(s) => n.row_spacing = *s as f64,
            Prop::ColumnSpacing(s) => n.column_spacing = *s as f64,
            Prop::Homogeneous(h) => n.homogeneous = *h,
            Prop::SplitPosition(p) => n.split = (*p >= 0).then_some(*p as f64),
            Prop::SplitKeep(p) => n.keep_end = *p == SplitPane::End,
            Prop::Visible(on) => n.visible = *on,
            _ => {}
        }
    }

    /// Page affichée, en-tête et onglets : ce qui dépend de plusieurs
    /// propriétés ou des enfants.
    fn after_set(&self, id: WidgetId) {
        let scale = self.phone.borrow().text_scale;
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let Some(w) = state.widgets.get(&id) else { return };
        let shown = match w.kind {
            WidgetKind::Expander => {
                let (open, h) = (w.on("Expanded"), measure::header_height(w, scale));
                if let Some(n) = state.tree.nodes.get_mut(&id.0) {
                    n.padding = Edges { top: h, right: 16.0, bottom: if open { 16.0 } else { 0.0 }, left: 16.0 };
                    n.min = Size::new(200.0, h);
                }
                open.then_some(0)
            }
            WidgetKind::Stack | WidgetKind::TabView => {
                if let (WidgetKind::TabView, Some(n)) = (w.kind, state.tree.nodes.get_mut(&id.0)) {
                    n.padding.top = TABS;
                }
                Some(w.page().min(w.children.len().saturating_sub(1)))
            }
            _ => return,
        };
        for (i, c) in w.children.iter().enumerate() {
            if let Some(n) = state.tree.nodes.get_mut(&c.0) {
                n.off_page = shown != Some(i);
            }
        }
    }

    fn detach(&self, parent: WidgetId, child: WidgetId) {
        {
            let mut state = self.state.borrow_mut();
            let state = &mut *state;
            if let Some(p) = state.widgets.get_mut(&parent) {
                if let Some(i) = p.children.iter().position(|c| *c == child) {
                    p.children.remove(i);
                    if p.kind == WidgetKind::Stack && i < p.page() {
                        p.set(Prop::CurrentPage(p.page() - 1));
                    }
                }
            }
            if let Some(c) = state.widgets.get_mut(&child) {
                c.parent = None;
            }
            if let Some(n) = state.tree.nodes.get_mut(&parent.0) {
                n.children.retain(|c| *c != child.0);
            }
            if let Some(n) = state.tree.nodes.get_mut(&child.0) {
                n.off_page = false;
            }
        }
        self.after_set(parent);
    }

    fn mutate(&self, m: Mutation) {
        self.dirty.set(true);
        match m {
            Mutation::Create { id, kind } => {
                self.change(encode(&m));
                {
                    let mut s = self.state.borrow_mut();
                    s.widgets.insert(id, Widget::new(kind));
                    s.tree.nodes.insert(id.0, measure::node(kind));
                }
                self.after_set(id);
                if kind == WidgetKind::Canvas {
                    self.emit(UiEvent::CanvasAppearance(id, CanvasAppearance { dark: self.appearance().dark, accent: self.accent_now() }));
                    self.canvas_metrics(id, &CanvasFont::default());
                }
            }
            Mutation::Set { id, prop } => {
                let accepted = match self.state.borrow().widgets.get(&id) {
                    Some(w) => w.accepts(&prop).then_some(w.kind).ok_or(w.kind),
                    None => return,
                };
                if let Err(kind) = accepted {
                    report_unsupported_prop(Platform::IOS, kind, &prop);
                    self.change(json!(["refused", id.0, format!("{kind:?}"), model::name(&prop)]));
                    return;
                }
                match &prop {
                    Prop::CanvasFont(f) => self.canvas_metrics(id, f),
                    // Dans un tiroir, `SidebarVisible` l'ouvre ou le ferme.
                    Prop::SidebarVisible(on) => {
                        let mut s = self.state.borrow_mut();
                        s.drawer = *on && s.reported.contains_key(&id);
                    }
                    _ => {}
                }
                self.store_blob(id, &prop);
                self.change(self.encode_prop(id, &prop));
                self.structure(id, &prop);
                if let Some(w) = self.state.borrow_mut().widgets.get_mut(&id) {
                    w.set(prop);
                }
                self.after_set(id);
            }
            Mutation::Insert { parent, child, index } => {
                {
                    let mut state = self.state.borrow_mut();
                    let state = &mut *state;
                    if !state.widgets.contains_key(&child) {
                        return;
                    }
                    let Some(p) = state.widgets.get_mut(&parent) else { return };
                    let index = index.min(p.children.len());
                    p.children.insert(index, child);
                    // La page affichée ne change pas parce qu'une autre arrive avant.
                    if p.kind == WidgetKind::Stack && index <= p.page() && p.children.len() > 1 {
                        p.set(Prop::CurrentPage(p.page() + 1));
                    }
                    if let Some(c) = state.widgets.get_mut(&child) {
                        c.parent = Some(parent);
                    }
                    if let Some(n) = state.tree.nodes.get_mut(&parent.0) {
                        n.children.insert(index, child.0);
                    }
                }
                self.change(encode(&m));
                self.after_set(parent);
            }
            Mutation::Remove { parent, child } => {
                self.change(encode(&m));
                self.detach(parent, child);
            }
            Mutation::Destroy { id } => {
                self.mutate(Mutation::Close { window: id });
                let parent = self.state.borrow().widgets.get(&id).and_then(|w| w.parent);
                if let Some(p) = parent {
                    self.detach(p, id);
                }
                self.change(encode(&m));
                let mut s = self.state.borrow_mut();
                s.widgets.remove(&id);
                s.tree.nodes.remove(&id.0);
                s.scroll.remove(&id);
                s.viewports.remove(&id);
                s.canvas.remove(&id);
                s.reported.remove(&id);
                let mut blobs = self.blobs.lock().unwrap_or_else(|e| e.into_inner());
                blobs.remove(&format!("d{}", id.0));
                blobs.remove(&format!("i{}", id.0));
            }
            Mutation::Present { window } => {
                let mut s = self.state.borrow_mut();
                let popup = matches!(s.widgets.get(&window).map(|w| w.kind), Some(WidgetKind::Dialog | WidgetKind::Popover));
                let list = if popup { &mut s.popups } else { &mut s.windows };
                list.retain(|w| *w != window);
                list.push(window);
                self.change(encode(&m));
                if !popup {
                    self.emit(UiEvent::Lifecycle(LifecycleEvent::WindowActivated(window, true)));
                }
            }
            Mutation::Close { window } => {
                let mut s = self.state.borrow_mut();
                let shown = s.windows.contains(&window) || s.popups.contains(&window);
                s.windows.retain(|w| *w != window);
                s.popups.retain(|w| *w != window);
                s.large.retain(|w| *w != window);
                if shown {
                    self.change(encode(&m));
                }
            }
        }
    }

    fn canvas_metrics(&self, id: WidgetId, f: &CanvasFont) {
        let font = font::Font::of(if f.family == FontFamily::Ui { TextStyle::Body } else { TextStyle::Monospace }, 1.0).sized(f.size as f64);
        let m = &releve()["police-label-mono"];
        let ascent = m["ascender"].as_f64().unwrap_or(13.3) / m["size"].as_f64().unwrap_or(14.0) * font.size;
        self.emit(UiEvent::CanvasMetrics(id, CanvasMetrics { char_width: font.width("M") as f32, line_height: font.line.ceil() as f32, ascent: ascent as f32 }));
    }

    fn refuse(&self, c: Capability, what: String, why: &'static str) -> PlatformError {
        Unsupported::new(Platform::IOS, c, what).with_reason(why).into()
    }
}

fn encode(m: &Mutation) -> Value {
    serde_json::from_str(&protocol::encode(m).json).unwrap_or(Value::Null)
}

/// Au centième : plus fin que le pixel d'un iPhone.
fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn permission_named(name: &Value) -> Option<Permission> {
    use Permission::*;
    [Camera, Microphone, Location, Notifications, Photos].into_iter().find(|p| *name == format!("{p:?}"))
}

fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty())
        .and_then(|l| l.split('.').next().map(|s| s.replace('_', "-")))
        .filter(|l| l != "C" && l != "POSIX")
        .unwrap_or_else(|| "fr-FR".into())
}

/// Ouvre la page dans le navigateur ; sans effet s'il n'y en a pas, l'adresse
/// est déjà écrite.
fn open_browser(url: &str) {
    let (program, args): (&str, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    use std::process::{Command, Stdio};
    let _ = Command::new(program).args(args).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

impl Backend for Simulator {
    fn capabilities(&self) -> Capabilities {
        capabilities()
    }

    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
    }

    fn apply(&self, m: Mutation) {
        self.mutate(m);
    }

    fn set_color_scheme(&self, scheme: ColorScheme) {
        if self.scheme.replace(scheme) != scheme {
            self.appearance_changed();
        }
    }

    fn set_accent_color(&self, color: Option<Color>) {
        if self.accent.replace(color) != color {
            self.appearance_changed();
        }
    }

    fn run(&self) {
        self.running.set(true);
        while self.running.get() {
            self.turn(Duration::from_secs(3600));
        }
    }

    /// Une application iOS ne se ferme pas elle-même.
    fn quit(&self) {
        eprintln!("NativeUI (simulateur d'iPhone) : quit ignoré, comme sur iOS ; arrêter depuis la page ou par Ctrl+C");
    }

    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        let id = self.id();
        let every = Duration::from_millis(interval_ms.max(1));
        self.timers.borrow_mut().push(Timer { id, due: Instant::now() + every, every, call: Rc::new(RefCell::new(callback)) });
        TimerToken(id)
    }

    fn stop_timer(&self, token: TimerToken) {
        // Libéré hors de l'emprunt : la closure peut posséder un minuteur.
        let gone: Vec<_> = {
            let mut t = self.timers.borrow_mut();
            let (gone, kept) = std::mem::take(&mut *t).into_iter().partition(|t| t.id == token.0);
            *t = kept;
            gone
        };
        drop(gone);
    }

    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        Arc::new(Queue(Mutex::new(self.outbox.clone())))
    }

    fn appearance(&self) -> Appearance {
        let p = self.phone.borrow();
        let (dark, reduced_motion, high_contrast) = (self.is_dark(&p), p.reduced_motion, p.high_contrast);
        drop(p);
        Appearance { dark, accent: Some(self.accent_now()), reduced_motion, high_contrast }
    }

    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        *self.clipboard.borrow_mut() = text.into();
        self.change(json!(["copy", text]));
        Ok(())
    }

    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        let text = self.clipboard.borrow().clone();
        callback((!text.is_empty()).then_some(text));
        Ok(())
    }

    fn show_dialog(&self, _parent: Option<WidgetId>, d: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        self.ask(|id| json!(["ask", id, "alert", protocol::dialog(&d)]), Box::new(move |v| done(protocol::dialog_response(v))));
        Ok(())
    }

    fn show_file_dialog(&self, _parent: Option<WidgetId>, d: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        if !matches!(d.mode, FileDialogMode::OpenFile | FileDialogMode::OpenFiles) {
            let what = format!("FileDialogMode::{:?}", d.mode);
            return Err(self.refuse(C::FileDialogs, what, "iOS ne donne pas de chemin où écrire : utiliser le dossier de l'application ou une extension native"));
        }
        let types: Vec<_> = d.filters.iter().flat_map(|f| &f.extensions).map(|e| format!(".{}", e.trim_start_matches(['*', '.']))).collect();
        let several = d.mode == FileDialogMode::OpenFiles;
        self.ask(|id| json!(["ask", id, "files", { "title": d.title, "types": types, "several": several }]), Box::new(move |v| done(protocol::paths(v))));
        Ok(())
    }

    fn bounds(&self, id: WidgetId) -> PlatformResult<Option<Rect>> {
        if self.dirty.get() {
            self.dirty.set(false);
            self.layout();
        }
        Ok(self.state.borrow().places.get(&id).copied())
    }

    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        if !uri.contains(':') {
            return Err("adresse invalide".into());
        }
        self.change(json!(["open", uri]));
        Ok(())
    }

    fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        let granted = self.permissions.borrow().get(&Permission::Notifications) == Some(&PermissionStatus::Granted);
        self.change(json!(["notify", title, body, granted]));
        Ok(())
    }

    fn announce(&self, _source: Option<WidgetId>, text: &str, _politeness: Politeness) -> PlatformResult<()> {
        self.change(json!(["announce", text]));
        Ok(())
    }

    fn set_soft_keyboard(&self, _window: WidgetId, visible: bool) -> PlatformResult<()> {
        // iOS montre le clavier avec le focus d'un champ : rien à forcer.
        if !visible {
            self.change(json!(["blur"]));
        }
        Ok(())
    }

    fn set_orientation_lock(&self, _window: WidgetId, lock: OrientationLock) -> PlatformResult<()> {
        let mut p = self.phone.borrow_mut();
        p.lock = lock;
        match lock {
            OrientationLock::Portrait => p.landscape = false,
            OrientationLock::Landscape => p.landscape = true,
            _ => {}
        }
        self.dirty.set(true);
        Ok(())
    }

    fn request_permission(&self, permission: Permission, done: Box<dyn FnOnce(PermissionStatus)>) -> PlatformResult<()> {
        let known = self.permissions.borrow().get(&permission).copied();
        // Jamais pendant l'appel : au tour suivant, par une réponse déjà prête.
        if let Some(s) = known {
            let slot = RefCell::new(Some(done));
            self.start_timer(
                1,
                Box::new(move || {
                    if let Some(f) = slot.borrow_mut().take() {
                        f(s);
                    }
                    false
                }),
            );
            return Ok(());
        }
        let (what, key) = match permission {
            Permission::Camera => (self.label("accéder à l'appareil photo", "access the camera"), "NSCameraUsageDescription"),
            Permission::Microphone => (self.label("accéder au micro", "access the microphone"), "NSMicrophoneUsageDescription"),
            Permission::Location => (self.label("utiliser votre position", "use your location"), "NSLocationWhenInUseUsageDescription"),
            Permission::Notifications => (self.label("vous envoyer des notifications", "send you notifications"), ""),
            Permission::Photos => (self.label("accéder à vos photos", "access your photos"), "NSPhotoLibraryUsageDescription"),
            p => return Err(self.refuse(C::Permissions, format!("Permission::{p:?}"), "autorisation inconnue de ce backend")),
        };
        self.ask(
            |id| json!(["ask", id, "permission", { "what": what, "key": key, "name": format!("{permission:?}") }]),
            Box::new(move |v| done(protocol::permission_status(v))),
        );
        Ok(())
    }

    fn share(&self, _parent: Option<WidgetId>, c: &ShareContent) -> PlatformResult<()> {
        let files: Vec<_> = c.files.iter().map(|f| f.file_name().unwrap_or_default().to_string_lossy()).collect();
        self.change(json!(["share", { "title": c.title, "text": c.text, "url": c.url, "files": files }]));
        Ok(())
    }

    fn grab_to_png(&self, _window: WidgetId, _path: &Path) -> PlatformResult<()> {
        Err(self.refuse(C::WindowCapture, "Backend::grab_to_png".into(), "le simulateur web ne sait pas se photographier ; iOS, si"))
    }

    fn system_info(&self) -> SystemInfo {
        let mut info = SystemInfo::basic(if self.phone.borrow().device.is_pad() { "iPadOS" } else { "iOS" });
        let p = self.phone.borrow();
        let (w, h) = p.device.size(p.landscape);
        info.device_model = Some(if p.device.is_pad() { "iPad" } else { "iPhone" }.into());
        info.architecture = "aarch64".into();
        info.screens.push(Screen { bounds: Rect::new(0.0, 0.0, w, h), scale: if p.device.is_pad() || p.device.id == "iphone-se" { 2.0 } else { 3.0 }, refresh_rate: Some(60.0) });
        info
    }

    fn locale(&self) -> String {
        system_locale()
    }

    /// Aucune vue d'UIKit à donner.
    fn native(&self) -> Option<&dyn std::any::Any> {
        None
    }
}

#[cfg(test)]
mod tests;
