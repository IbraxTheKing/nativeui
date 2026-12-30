//! # nativeui-conformance — suite de conformité commune aux backends
//!
//! Fiche d'évolution, § 12.2 : « Un backend qui compile n'est pas
//! nécessairement fonctionnel. » Cette suite pilote un **vrai** backend
//! (GTK, WinUI, AppKit…) à travers le seul contrat [`Backend`] et vérifie
//! ce que tout backend doit garantir :
//!
//! - capacités déclarées cohérentes avec le niveau de validation ;
//! - création, insertion, mise à jour et destruction de chaque type de
//!   widget, propriétés communes et propres à chaque type ;
//! - mises à jour des modèles (listes, arborescences, incrémentales) ;
//! - événements (défilement), mise en page (positions des widgets) ;
//! - minuteurs, exécution sur le thread UI depuis un autre thread, dans
//!   l'ordre et jamais au milieu d'une mutation ;
//! - focus, fenêtre active, silence d'un widget détruit ;
//! - erreurs explicites : une capacité absente renvoie `Unsupported` ;
//! - presse-papiers, accessibilité, apparence, cycle de vie des fenêtres.
//!
//! Chaque backend la lance depuis un test `tests/conformite.rs` :
//!
//! ```ignore
//! let report = nativeui_conformance::run(GtkBackend::new()?);
//! report.write_if_requested();          // NATIVEUI_CONFORMANCE_REPORT=chemin.md
//! assert!(report.failures().is_empty(), "{}", report.to_markdown());
//! ```
//!
//! Les propriétés qu'un backend signale comme non appliquées
//! ([`report_unsupported_prop`])
//! ne font pas échouer la suite : elles sont listées dans le rapport, qui
//! sert de matrice de prise en charge.

#![forbid(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use nativeui_platform::*;

/// Résultat d'un cas.
#[derive(Clone, PartialEq, Debug)]
pub enum Outcome {
    Passed,
    Failed(String),
    /// Capacité non déclarée : rien à vérifier (la raison est donnée).
    Skipped(String),
}

#[derive(Clone, Debug)]
pub struct CaseResult {
    pub name: &'static str,
    pub outcome: Outcome,
    /// Remarques (propriétés signalées non appliquées…).
    pub notes: Vec<String>,
}

/// Rapport de conformité d'un backend.
#[derive(Clone, Debug)]
pub struct Report {
    pub platform: Platform,
    pub declared: Validation,
    /// Capacités déclarées par le backend.
    pub capabilities: Capabilities,
    pub results: Vec<CaseResult>,
}

impl Report {
    pub fn failures(&self) -> Vec<&CaseResult> {
        self.results.iter().filter(|r| matches!(r.outcome, Outcome::Failed(_))).collect()
    }

    pub fn passed(&self) -> usize {
        self.results.iter().filter(|r| r.outcome == Outcome::Passed).count()
    }

    /// Rapport lisible (tableau Markdown).
    pub fn to_markdown(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "# Conformité NativeUI : {:?}\n", self.platform);
        let _ = writeln!(s, "Validation déclarée : `{:?}`. Cas réussis : {} / {}.\n", self.declared, self.passed(), self.results.len());
        let _ = writeln!(s, "| Cas | Résultat |\n|---|---|");
        for r in &self.results {
            let out = match &r.outcome {
                Outcome::Passed => "✅".to_string(),
                Outcome::Failed(m) => format!("❌ {}", m.replace('|', "\\|").replace('\n', " ")),
                Outcome::Skipped(m) => format!("⏭ {}", m.replace('|', "\\|")),
            };
            let _ = writeln!(s, "| `{}` | {out} |", r.name);
        }
        let notes: Vec<_> = self.results.iter().filter(|r| !r.notes.is_empty()).collect();
        if !notes.is_empty() {
            let _ = writeln!(s, "\n## Remarques\n");
            for r in notes {
                for n in &r.notes {
                    let _ = writeln!(s, "- `{}` : {n}", r.name);
                }
            }
        }
        s
    }

    /// Écrit le rapport dans `NATIVEUI_CONFORMANCE_REPORT` si elle est définie.
    pub fn write_if_requested(&self) {
        if let Some(path) = std::env::var_os("NATIVEUI_CONFORMANCE_REPORT") {
            if let Err(e) = std::fs::write(&path, self.to_markdown()) {
                eprintln!("NativeUI conformité : rapport non écrit ({e})");
            }
        }
    }
}

/// `true` si `NATIVEUI_CONFORMANCE=1` : les tests `conformite` des backends
/// ne tournent que sur demande (il leur faut un écran, réel ou Xvfb).
pub fn requested() -> bool {
    matches!(std::env::var("NATIVEUI_CONFORMANCE").as_deref(), Ok("1") | Ok("true"))
}

/// Tableau des capacités des backends officiels.
const DOCUMENTED: &str = include_str!("../../../docs/architecture/capacites.md");

/// Écarts entre ce que déclare un backend **officiel** et le tableau de
/// `docs/architecture/capacites.md`. Un backend tiers n'y figure pas : ne pas
/// l'appeler.
pub fn check_documented(report: &Report) -> Vec<String> {
    let caps = &report.capabilities;
    let column = match caps.platform {
        Platform::Linux => 1,
        Platform::Windows => 2,
        Platform::MacOS => 3,
        Platform::Android => 4,
        Platform::IOS => 5,
        other => return vec![format!("{other:?} n'a pas de colonne")],
    };
    let mut out = Vec::new();
    for c in Capability::ALL {
        let expected = match caps.support(*c) {
            Support::Supported => "✅",
            Support::Partial { .. } => "◐",
            Support::Unsupported { .. } => "❌",
            _ => "NativeOnly",
        };
        let row = DOCUMENTED.lines().find(|l| l.starts_with(&format!("| `{c:?}` |")));
        match row.and_then(|l| l.split('|').nth(column + 1)).map(str::trim) {
            None => out.push(format!("`{c:?}` manque au tableau")),
            Some("↕") => {}
            Some(cell) if cell == expected => {}
            Some(cell) => out.push(format!("`{c:?}` : {cell} dans le tableau, {expected} déclaré")),
        }
    }
    out
}

/// Affiche le rapport d'un backend officiel, l'écrit si c'est demandé, et dit
/// si tout est bon : aucun cas en échec, tableau des capacités à jour.
pub fn conclude(report: &Report) -> bool {
    println!("{}", report.to_markdown());
    report.write_if_requested();
    let drift = check_documented(report);
    for d in &drift {
        eprintln!("docs/architecture/capacites.md : {d}");
    }
    let failures = report.failures().len();
    if failures > 0 {
        eprintln!("conformité {} : {failures} cas en échec", report.capabilities.toolkit);
    }
    failures == 0 && drift.is_empty()
}

enum Poll {
    Done(Outcome),
    /// Rappeler au prochain tour de boucle.
    Wait,
}

type Step = Box<dyn FnMut(&Suite) -> Poll>;

struct Case {
    name: &'static str,
    step: Step,
    /// Tours de boucle au plus avant l'échec « délai dépassé ».
    max_ticks: u32,
}

/// État partagé par les cas.
pub struct Suite {
    backend: Rc<dyn Backend>,
    caps: Capabilities,
    events: RefCell<Vec<UiEvent>>,
    next: Cell<u64>,
    window: Cell<Option<WidgetId>>,
    root: Cell<Option<WidgetId>>,
    notes: RefCell<Vec<String>>,
    ui_thread: ThreadId,
    /// Une mutation est en cours : aucun événement ne doit arriver.
    applying: Cell<bool>,
    /// Manquements au contrat des threads, relevés pendant toute la suite.
    violations: RefCell<Vec<String>>,
}

impl Suite {
    fn id(&self) -> WidgetId {
        let n = self.next.get();
        self.next.set(n + 1);
        WidgetId(n)
    }

    fn apply(&self, m: Mutation) {
        self.applying.set(true);
        self.backend.apply(m);
        self.applying.set(false);
    }

    fn create(&self, kind: WidgetKind) -> WidgetId {
        let id = self.id();
        self.apply(Mutation::Create { id, kind });
        id
    }

    fn set(&self, id: WidgetId, prop: Prop) {
        self.apply(Mutation::Set { id, prop });
    }

    fn insert(&self, parent: WidgetId, child: WidgetId, index: usize) {
        self.apply(Mutation::Insert { parent, child, index });
    }

    fn remove_destroy(&self, parent: Option<WidgetId>, id: WidgetId) {
        if let Some(p) = parent {
            self.apply(Mutation::Remove { parent: p, child: id });
        }
        self.apply(Mutation::Destroy { id });
    }

    fn root(&self) -> WidgetId {
        self.root.get().expect("fenêtre de test créée par le premier cas")
    }

    fn note(&self, text: String) {
        self.notes.borrow_mut().push(text);
    }

    /// États successifs de la fenêtre de test (`WindowActivated`).
    fn activations(&self) -> Vec<bool> {
        self.events
            .borrow()
            .iter()
            .filter_map(|e| match e {
                UiEvent::Lifecycle(LifecycleEvent::WindowActivated(w, on)) if Some(*w) == self.window.get() => Some(*on),
                _ => None,
            })
            .collect()
    }

    fn has_event(&self, f: impl Fn(&UiEvent) -> bool) -> bool {
        self.events.borrow().iter().any(f)
    }
}

/// Pilote la suite pas à pas : un cas (ou une étape d'un cas) par tour de
/// boucle. [`run`] l'utilise avec un minuteur du backend ; un backend de
/// test peut appeler [`Runner::tick`] lui-même.
pub struct Runner {
    suite: Rc<Suite>,
    cases: RefCell<Vec<Case>>,
    current: Cell<usize>,
    ticks: Cell<u32>,
    results: RefCell<Vec<CaseResult>>,
}

impl Runner {
    pub fn new(backend: Rc<dyn Backend>) -> Rc<Self> {
        let caps = backend.capabilities();
        let suite = Rc::new(Suite {
            backend: backend.clone(),
            caps,
            events: RefCell::new(Vec::new()),
            next: Cell::new(0x00C0_0000),
            window: Cell::new(None),
            root: Cell::new(None),
            notes: RefCell::new(Vec::new()),
            ui_thread: std::thread::current().id(),
            applying: Cell::new(false),
            violations: RefCell::default(),
        });
        let s = Rc::downgrade(&suite);
        backend.set_event_sink(Rc::new(move |e| {
            if let Some(s) = s.upgrade() {
                if s.applying.get() {
                    s.violations.borrow_mut().push(format!("événement reçu pendant une mutation : {e:?}"));
                }
                s.events.borrow_mut().push(e);
            }
        }));
        Rc::new(Self { suite, cases: RefCell::new(cases()), current: Cell::new(0), ticks: Cell::new(0), results: RefCell::new(Vec::new()) })
    }

    /// Fait avancer la suite d'une étape. `false` quand elle est finie.
    pub fn tick(&self) -> bool {
        let mut cases = self.cases.borrow_mut();
        let i = self.current.get();
        let Some(case) = cases.get_mut(i) else { return false };
        if self.ticks.get() == 0 {
            self.suite.notes.borrow_mut().clear();
        }
        let before = unsupported_reports().len();
        let poll = catch_unwind(AssertUnwindSafe(|| (case.step)(&self.suite))).unwrap_or_else(|p| {
            let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            Poll::Done(Outcome::Failed(format!("panique : {msg}")))
        });
        for u in &unsupported_reports()[before..] {
            self.suite.note(format!("signalé : {}", u.what));
        }
        self.ticks.set(self.ticks.get() + 1);
        let outcome = match poll {
            Poll::Done(o) => Some(o),
            Poll::Wait if self.ticks.get() >= case.max_ticks => Some(Outcome::Failed(format!("délai dépassé ({} tours de boucle)", case.max_ticks))),
            Poll::Wait => None,
        };
        if let Some(outcome) = outcome {
            let notes = std::mem::take(&mut *self.suite.notes.borrow_mut());
            self.results.borrow_mut().push(CaseResult { name: case.name, outcome, notes });
            self.current.set(i + 1);
            self.ticks.set(0);
        }
        self.current.get() < cases.len()
    }

    pub fn report(&self) -> Report {
        Report { platform: self.suite.caps.platform, declared: self.suite.caps.validation, capabilities: self.suite.caps.clone(), results: self.results.borrow().clone() }
    }
}

/// Lance toute la suite dans la boucle d'événements du backend et renvoie
/// le rapport quand elle est finie.
pub fn run(backend: Rc<dyn Backend>) -> Report {
    let runner = Runner::new(backend.clone());
    let r = runner.clone();
    let b = backend.clone();
    backend.start_timer(
        30,
        Box::new(move || {
            let more = r.tick();
            if !more {
                b.quit();
            }
            more
        }),
    );
    backend.run();
    runner.report()
}

/// Comme [`run`], pour un backend dont le système tient la boucle
/// ([`Backend::has_external_loop`]) : rend la main tout de suite et appelle
/// `done` quand la suite est finie.
pub fn start(backend: Rc<dyn Backend>, done: impl FnOnce(Report) + 'static) {
    let runner = Runner::new(backend.clone());
    let mut done = Some(done);
    backend.start_timer(
        30,
        Box::new(move || {
            let more = runner.tick();
            if !more {
                if let Some(done) = done.take() {
                    done(runner.report());
                }
            }
            more
        }),
    );
}

const ALL_KINDS: &[WidgetKind] = &[
    WidgetKind::Box(Orientation::Vertical),
    WidgetKind::Box(Orientation::Horizontal),
    WidgetKind::Grid,
    WidgetKind::Card,
    WidgetKind::ScrollArea,
    WidgetKind::Stack,
    WidgetKind::Label,
    WidgetKind::Badge,
    WidgetKind::Button,
    WidgetKind::LineEdit,
    WidgetKind::PasswordField,
    WidgetKind::SearchField,
    WidgetKind::Switch,
    WidgetKind::ProgressBar,
    WidgetKind::Icon,
    WidgetKind::TextEdit,
    WidgetKind::Image,
    WidgetKind::ComboBox,
    WidgetKind::Segmented,
    WidgetKind::ItemList,
    WidgetKind::Separator,
    WidgetKind::Splitter(Orientation::Horizontal),
    WidgetKind::TabView,
    WidgetKind::Canvas,
    WidgetKind::Native,
    WidgetKind::Spacer,
    WidgetKind::Slider,
    WidgetKind::NumberField,
    WidgetKind::CheckBox,
    WidgetKind::DatePicker,
    WidgetKind::Expander,
    WidgetKind::Tree,
    WidgetKind::Flow,
    WidgetKind::Overlay,
    WidgetKind::InfoBar,
    WidgetKind::Spinner,
    WidgetKind::RichText,
];

fn item(t: &str) -> ListItem {
    ListItem { title: t.into(), ..Default::default() }
}

fn node(id: u64, parent: Option<u64>) -> TreeItem {
    TreeItem { id, parent, title: format!("nœud {id}"), subtitle: None, icon: None, badge: None, expanded: true, draggable: false, drop_target: false }
}

/// Propriétés propres à un type de widget.
fn specific_props(kind: WidgetKind) -> Vec<Prop> {
    match kind {
        WidgetKind::Label | WidgetKind::Badge => vec![Prop::Text("Texte".into()), Prop::TextStyle(TextStyle::Title), Prop::Tone(Tone::Accent), Prop::Wrap(true)],
        WidgetKind::Button => vec![Prop::Text("Bouton".into()), Prop::Icon(StandardIcon::Home), Prop::ButtonStyle(ButtonStyle::Accent)],
        WidgetKind::LineEdit | WidgetKind::PasswordField | WidgetKind::SearchField => vec![Prop::Placeholder("Indice".into()), Prop::Text("valeur".into())],
        // `Prop::Keyboard` dépend d'une capacité : voir `clavier.champ`.
        WidgetKind::TextEdit => vec![Prop::Text("ligne 1\nligne 2".into())],
        WidgetKind::Switch | WidgetKind::CheckBox => vec![Prop::Checked(true), Prop::Checked(false)],
        WidgetKind::ProgressBar | WidgetKind::Slider | WidgetKind::NumberField => vec![Prop::Value(0.5)],
        WidgetKind::Icon => vec![Prop::Icon(StandardIcon::Settings), Prop::IconSize(24)],
        WidgetKind::ComboBox | WidgetKind::Segmented => vec![Prop::Items(vec!["Un".into(), "Deux".into(), "Trois".into()]), Prop::SelectedIndex(Some(1))],
        WidgetKind::ItemList => vec![
            Prop::ListItems(vec![item("a"), item("b"), item("c"), item("d")]),
            Prop::SelectedIndex(Some(2)),
            Prop::ListItemsSplice { index: 1, remove: 1, insert: vec![item("B"), item("B2")] },
            Prop::ListItemsSplice { index: 0, remove: 1, insert: vec![] },
        ],
        WidgetKind::Tree => vec![
            Prop::TreeItems(vec![node(1, None), node(2, Some(1)), node(3, None)]),
            Prop::SelectedItem(Some(2)),
            Prop::TreeItems(vec![node(1, None), node(2, Some(1)), node(4, Some(1)), node(3, None)]),
        ],
        WidgetKind::Canvas => vec![Prop::DrawOps(Arc::new(vec![DrawOp::Rect { x: 0.0, y: 0.0, width: 20.0, height: 10.0, color: Color::rgb(200, 30, 30) }]))],
        WidgetKind::Expander | WidgetKind::InfoBar => vec![Prop::Title("Titre".into()), Prop::Subtitle("Sous-titre".into())],
        WidgetKind::Box(_) | WidgetKind::Flow => vec![Prop::Spacing(6), Prop::Homogeneous(false)],
        WidgetKind::Grid => vec![Prop::RowSpacing(4), Prop::ColumnSpacing(4)],
        WidgetKind::Card => vec![Prop::CornerRadius(8), Prop::Padding(Margins { top: 4, right: 4, bottom: 4, left: 4 })],
        WidgetKind::RichText => vec![Prop::Spans(vec![TextSpan { text: "riche".into(), ..Default::default() }])],
        _ => vec![],
    }
}

/// Noms des cas, dans l'ordre où ils tournent.
pub fn case_names() -> Vec<&'static str> {
    cases().iter().map(|c| c.name).collect()
}

fn cases() -> Vec<Case> {
    let mut v: Vec<Case> = Vec::new();
    let mut add = |name: &'static str, max_ticks: u32, step: Step| v.push(Case { name, step, max_ticks });

    add(
        "capacites.coherentes",
        1,
        Box::new(|s| {
            let caps = &s.caps;
            let missing = caps.missing_core();
            if caps.validation >= Validation::CoreFeatures && !missing.is_empty() {
                return Poll::Done(Outcome::Failed(format!("validation {:?} déclarée mais capacités du cœur absentes : {missing:?}", caps.validation)));
            }
            let expected = if s.backend.has_external_loop() {
                // Un backend mobile peut tourner hors de son système (Android
                // sur la JVM du poste, simulateur iOS).
                if !caps.platform.is_mobile() {
                    return Poll::Done(Outcome::Failed(format!("boucle externe déclarée par {:?}, qui n'est pas une plateforme mobile", caps.platform)));
                }
                None
            } else if cfg!(target_os = "linux") {
                Some(Platform::Linux)
            } else if cfg!(windows) {
                Some(Platform::Windows)
            } else if cfg!(target_os = "macos") {
                Some(Platform::MacOS)
            } else {
                None
            };
            if expected.is_some_and(|p| p != caps.platform) {
                return Poll::Done(Outcome::Failed(format!("plateforme déclarée {:?}, attendue {expected:?}", caps.platform)));
            }
            for c in Capability::ALL {
                if !caps.features.contains_key(c) && *c != Capability::NativeBlur {
                    s.note(format!("capacité non déclarée : {c}"));
                }
            }
            Poll::Done(Outcome::Passed)
        }),
    );

    let mut opened = 0;
    add(
        "fenetre.ouverture",
        40,
        Box::new(move |s| {
            if opened == 0 {
                let w = s.create(WidgetKind::Window);
                s.set(w, Prop::Title("Conformité NativeUI".into()));
                s.set(w, Prop::DefaultSize { width: 640, height: 480 });
                let root = s.create(WidgetKind::Box(Orientation::Vertical));
                s.set(root, Prop::Spacing(4));
                s.insert(w, root, 0);
                s.apply(Mutation::Present { window: w });
                s.window.set(Some(w));
                s.root.set(Some(root));
            }
            opened += 1;
            // Quelques tours de boucle pour que la fenêtre s'affiche.
            if opened < 5 {
                Poll::Wait
            } else {
                Poll::Done(Outcome::Passed)
            }
        }),
    );

    add(
        "ecran.mesures",
        40,
        Box::new(|s| {
            if !s.caps.supports(Capability::ScreenMetrics) {
                return Poll::Done(Outcome::Skipped("ScreenMetrics non déclarée".into()));
            }
            let events = s.events.borrow();
            let Some(m) = events.iter().find_map(|e| match e {
                UiEvent::ScreenChanged { window, metrics } if Some(*window) == s.window.get() => Some(*metrics),
                _ => None,
            }) else {
                return Poll::Wait;
            };
            let i = m.insets();
            if m.width <= i.left + i.right || m.height <= i.top + i.bottom {
                return Poll::Done(Outcome::Failed(format!("aucune place utile : {m:?}")));
            }
            Poll::Done(Outcome::Passed)
        }),
    );

    let mut created: Vec<WidgetId> = Vec::new();
    let mut phase = 0;
    add(
        "widgets.creation_destruction",
        40,
        Box::new(move |s| {
            phase += 1;
            match phase {
                1 => {
                    for kind in ALL_KINDS {
                        let id = s.create(*kind);
                        s.insert(s.root(), id, created.len());
                        created.push(id);
                    }
                    Poll::Wait
                }
                2 | 3 => Poll::Wait,
                _ => {
                    for id in created.drain(..).rev() {
                        s.remove_destroy(Some(s.root()), id);
                    }
                    // Créé puis détruit sans jamais être inséré.
                    for kind in ALL_KINDS {
                        let id = s.create(*kind);
                        s.remove_destroy(None, id);
                    }
                    Poll::Done(Outcome::Passed)
                }
            }
        }),
    );

    let mut created: Vec<WidgetId> = Vec::new();
    let mut phase = 0;
    add(
        "proprietes.communes",
        40,
        Box::new(move |s| {
            phase += 1;
            if phase == 1 {
                for kind in ALL_KINDS {
                    let id = s.create(*kind);
                    s.insert(s.root(), id, created.len());
                    for p in [
                        Prop::Visible(false),
                        Prop::Visible(true),
                        Prop::Enabled(false),
                        Prop::Enabled(true),
                        Prop::Tooltip("Info-bulle".into()),
                        Prop::MinSize { width: 10, height: 10 },
                        Prop::Margins(Margins { top: 1, right: 2, bottom: 3, left: 4 }),
                        Prop::HExpand(true),
                        Prop::VExpand(false),
                        Prop::HAlign(Align::Fill),
                        Prop::VAlign(Align::Center),
                    ] {
                        s.set(id, p);
                    }
                    created.push(id);
                }
                return Poll::Wait;
            }
            if phase < 4 {
                return Poll::Wait;
            }
            for id in created.drain(..).rev() {
                s.remove_destroy(Some(s.root()), id);
            }
            Poll::Done(Outcome::Passed)
        }),
    );

    let mut created: Vec<WidgetId> = Vec::new();
    let mut phase = 0;
    add(
        "proprietes.specifiques_et_modeles",
        40,
        Box::new(move |s| {
            phase += 1;
            if phase == 1 {
                for kind in ALL_KINDS {
                    let id = s.create(*kind);
                    s.insert(s.root(), id, created.len());
                    for p in specific_props(*kind) {
                        s.set(id, p);
                    }
                    created.push(id);
                }
                return Poll::Wait;
            }
            if phase < 4 {
                return Poll::Wait;
            }
            for id in created.drain(..).rev() {
                s.remove_destroy(Some(s.root()), id);
            }
            Poll::Done(Outcome::Passed)
        }),
    );

    let mut ids: Option<(WidgetId, WidgetId, WidgetId)> = None;
    add(
        "mise_en_page.positions",
        60,
        Box::new(move |s| {
            if !s.caps.supports(Capability::WidgetBounds) {
                return Poll::Done(Outcome::Skipped("WidgetBounds non déclarée".into()));
            }
            let (bx, a, b) = *ids.get_or_insert_with(|| {
                let bx = s.create(WidgetKind::Box(Orientation::Vertical));
                let a = s.create(WidgetKind::Label);
                let b = s.create(WidgetKind::Label);
                s.set(a, Prop::Text("Premier".into()));
                s.set(b, Prop::Text("Second".into()));
                s.insert(bx, a, 0);
                s.insert(bx, b, 1);
                s.insert(s.root(), bx, 0);
                (bx, a, b)
            });
            let (ra, rb) = match (s.backend.bounds(a), s.backend.bounds(b)) {
                (Ok(Some(ra)), Ok(Some(rb))) => (ra, rb),
                (Err(e), _) | (_, Err(e)) => return Poll::Done(Outcome::Failed(format!("bounds : {e}"))),
                _ => return Poll::Wait,
            };
            if ra.height <= 0.0 || rb.height <= 0.0 {
                return Poll::Wait;
            }
            s.remove_destroy(Some(s.root()), bx);
            if rb.y + 0.5 < ra.y + ra.height {
                return Poll::Done(Outcome::Failed(format!("boîte verticale : le second ({rb:?}) chevauche le premier ({ra:?})")));
            }
            Poll::Done(Outcome::Passed)
        }),
    );

    // Volet visible, masqué, revu ; puis pareil pour l'autre volet.
    let mut split: Option<(WidgetId, [WidgetId; 2])> = None;
    let (mut step, mut waited) = (0, 0);
    add(
        "mise_en_page.volet_masque",
        320,
        Box::new(move |s| {
            if !s.caps.supports(Capability::WidgetBounds) {
                return Poll::Done(Outcome::Skipped("WidgetBounds non déclarée".into()));
            }
            let (sp, panes) = *split.get_or_insert_with(|| {
                let sp = s.create(WidgetKind::Splitter(Orientation::Horizontal));
                s.set(sp, Prop::MinSize { width: 300, height: 80 });
                let panes = [0, 1].map(|i| {
                    let p = s.create(WidgetKind::Box(Orientation::Vertical));
                    s.insert(sp, p, i);
                    p
                });
                s.set(sp, Prop::SplitPosition(100));
                s.insert(s.root(), sp, 0);
                (sp, panes)
            });
            let width = |id| s.backend.bounds(id).ok().flatten().map_or(0.0, |r| r.width);
            let (total, a, b) = (width(sp), width(panes[0]), width(panes[1]));
            // Même place partagée ou, un volet masqué, toute à l'autre.
            let ok = total >= 299.0
                && match step {
                    1 => (total - b).abs() < 2.0,
                    3 => (total - a).abs() < 2.0,
                    _ => (a - 100.0).abs() < 2.0 && (total - a - b).abs() < 20.0,
                };
            if !ok {
                waited += 1;
                if waited < 60 {
                    return Poll::Wait;
                }
                return Poll::Done(Outcome::Failed(format!("étape {step} : volets de {a} et {b} pour {total}")));
            }
            match step {
                0 | 1 => s.set(panes[0], Prop::Visible(step == 1)),
                2 | 3 => s.set(panes[1], Prop::Visible(step == 3)),
                _ => {
                    s.remove_destroy(Some(sp), panes[1]);
                    s.remove_destroy(Some(sp), panes[0]);
                    s.remove_destroy(Some(s.root()), sp);
                    return Poll::Done(Outcome::Passed);
                }
            }
            step += 1;
            waited = 0;
            Poll::Wait
        }),
    );

    let mut sized: Option<WidgetId> = None;
    add(
        "mise_en_page.taille_minimale",
        60,
        Box::new(move |s| {
            if !s.caps.supports(Capability::WidgetBounds) {
                return Poll::Done(Outcome::Skipped("WidgetBounds non déclarée".into()));
            }
            let id = *sized.get_or_insert_with(|| {
                let id = s.create(WidgetKind::Label);
                s.set(id, Prop::Text("Petit".into()));
                s.set(id, Prop::MinSize { width: 180, height: 60 });
                s.insert(s.root(), id, 0);
                id
            });
            let r = match s.backend.bounds(id) {
                Ok(Some(r)) if r.height > 0.0 => r,
                Err(e) => return Poll::Done(Outcome::Failed(format!("bounds : {e}"))),
                _ => return Poll::Wait,
            };
            s.remove_destroy(Some(s.root()), id);
            if r.width + 1.0 < 180.0 || r.height + 1.0 < 60.0 {
                return Poll::Done(Outcome::Failed(format!("au moins 180 × 60 demandés, obtenu {r:?}")));
            }
            Poll::Done(Outcome::Passed)
        }),
    );

    let mut waited = 0;
    add(
        "fenetre.active",
        40,
        Box::new(move |s| {
            if !s.caps.supports(Capability::WindowFocusEvents) {
                return Poll::Done(Outcome::Skipped("WindowFocusEvents non déclarée".into()));
            }
            let states: Vec<bool> = s.activations();
            if states.windows(2).any(|w| w[0] == w[1]) {
                return Poll::Done(Outcome::Failed(format!("le même état annoncé deux fois : {states:?}")));
            }
            waited += 1;
            match states.last() {
                Some(true) => Poll::Done(Outcome::Passed),
                // Une session de CI peut n'activer aucune fenêtre.
                _ if waited > 20 => Poll::Done(Outcome::Skipped("le système n'a pas activé la fenêtre de test".into())),
                _ => Poll::Wait,
            }
        }),
    );

    let mut pair: Option<(WidgetId, WidgetId)> = None;
    let mut waited = 0;
    let mut away = false;
    add(
        "focus.canvas",
        80,
        Box::new(move |s| {
            let (canvas, field) = *pair.get_or_insert_with(|| {
                let canvas = s.create(WidgetKind::Canvas);
                s.set(canvas, Prop::MinSize { width: 80, height: 40 });
                let field = s.create(WidgetKind::LineEdit);
                s.insert(s.root(), canvas, 0);
                s.insert(s.root(), field, 1);
                (canvas, field)
            });
            waited += 1;
            // Affichés d'abord : un widget qui n'a pas encore de place ne
            // prend pas le focus partout.
            if waited == 4 {
                s.set(canvas, Prop::Focus);
            }
            let states: Vec<bool> = s.events.borrow().iter().filter_map(|e| if let UiEvent::FocusChanged(id, on) = e { (*id == canvas).then_some(*on) } else { None }).collect();
            if states.last() == Some(&true) && !away {
                away = true;
                s.set(field, Prop::Focus);
                return Poll::Wait;
            }
            let outcome = if away && states.last() == Some(&false) {
                Outcome::Passed
            } else if waited < 40 {
                return Poll::Wait;
            } else if !s.activations().last().copied().unwrap_or(false) {
                Outcome::Skipped("fenêtre de test inactive : pas de focus à donner".into())
            } else {
                Outcome::Failed(format!("Prop::Focus sur un canvas, puis sur un champ : FocusChanged reçus {states:?}"))
            };
            for id in [canvas, field] {
                s.remove_destroy(Some(s.root()), id);
            }
            Poll::Done(outcome)
        }),
    );

    let mut pair: Option<[WidgetId; 2]> = None;
    let mut waited = 0;
    let mut step = 0;
    add(
        "focus.clavier",
        120,
        Box::new(move |s| {
            if !s.caps.supports(Capability::FocusEvents) {
                return Poll::Done(Outcome::Skipped("FocusEvents non déclarée".into()));
            }
            let [first, second] = *pair.get_or_insert_with(|| {
                let fields = [s.create(WidgetKind::LineEdit), s.create(WidgetKind::LineEdit)];
                for (i, f) in fields.into_iter().enumerate() {
                    s.insert(s.root(), f, i);
                }
                fields
            });
            waited += 1;
            let seen: Vec<Option<WidgetId>> =
                s.events.borrow().iter().filter_map(|e| if let UiEvent::KeyboardFocus { window, widget } = e { (Some(*window) == s.window.get()).then_some(*widget) } else { None }).collect();
            if seen.windows(2).any(|w| w[0] == w[1]) {
                return Poll::Done(Outcome::Failed(format!("le même focus annoncé deux fois : {seen:?}")));
            }
            let last = seen.last().copied().flatten();
            match step {
                0 if waited == 4 => {
                    step = 1;
                    s.set(first, Prop::Focus);
                }
                1 if last == Some(first) => {
                    step = 2;
                    s.set(second, Prop::Focus);
                }
                2 if last == Some(second) => {
                    step = 3;
                    s.remove_destroy(Some(s.root()), second);
                }
                3 if last != Some(second) => {
                    s.remove_destroy(Some(s.root()), first);
                    return Poll::Done(Outcome::Passed);
                }
                _ => {}
            }
            if waited < 80 {
                return Poll::Wait;
            }
            for id in [first, second] {
                s.remove_destroy(Some(s.root()), id);
            }
            Poll::Done(if step < 3 && !s.activations().last().copied().unwrap_or(false) {
                Outcome::Skipped("fenêtre de test inactive : pas de focus à donner".into())
            } else {
                Outcome::Failed(format!("étape {step} : KeyboardFocus reçus {seen:?}, champs {first:?} puis {second:?}"))
            })
        }),
    );

    let mut phase = 0;
    let mut gone: Vec<WidgetId> = Vec::new();
    let mut before = 0;
    add(
        "destruction.silence",
        60,
        Box::new(move |s| {
            phase += 1;
            match phase {
                1 => {
                    // Un sous-arbre qui a de quoi parler : défilement, texte,
                    // dessin, valeur.
                    let scroll = s.create(WidgetKind::ScrollArea);
                    s.set(scroll, Prop::MinSize { width: 200, height: 100 });
                    let column = s.create(WidgetKind::Box(Orientation::Vertical));
                    s.set(column, Prop::MinSize { width: 100, height: 3000 });
                    s.insert(scroll, column, 0);
                    gone.extend([scroll, column]);
                    for (i, kind) in [WidgetKind::LineEdit, WidgetKind::TextEdit, WidgetKind::Canvas, WidgetKind::Slider, WidgetKind::ItemList].into_iter().enumerate() {
                        let id = s.create(kind);
                        s.insert(column, id, i);
                        for p in specific_props(kind) {
                            s.set(id, p);
                        }
                        gone.push(id);
                    }
                    s.insert(s.root(), scroll, 0);
                    s.set(scroll, Prop::ReportViewport(true));
                    Poll::Wait
                }
                2..=4 => Poll::Wait,
                5 => {
                    // De quoi mettre des événements en file, puis destruction
                    // comme le Core la fait : les enfants d'abord.
                    s.set(gone[0], Prop::ScrollOffset(500.0));
                    s.set(gone[2], Prop::Text("dernier".into()));
                    s.set(gone[2], Prop::Focus);
                    s.apply(Mutation::Remove { parent: s.root(), child: gone[0] });
                    for id in gone.iter().rev() {
                        s.apply(Mutation::Destroy { id: *id });
                    }
                    Poll::Wait
                }
                // Déjà en file au moment de la destruction : le Core les ignore.
                6 | 7 => Poll::Wait,
                8 => {
                    before = s.events.borrow().len();
                    Poll::Wait
                }
                9..=16 => Poll::Wait,
                _ => {
                    let late: Vec<String> = s.events.borrow()[before..].iter().filter(|e| gone.contains(&e.target())).map(|e| format!("{e:?}")).collect();
                    Poll::Done(if late.is_empty() { Outcome::Passed } else { Outcome::Failed(format!("un widget détruit parle encore : {}", late.join(", "))) })
                }
            }
        }),
    );

    let mut scroll: Option<WidgetId> = None;
    let mut seen_offsets = 0;
    add(
        "evenements.defilement",
        100,
        Box::new(move |s| {
            if !s.caps.supports(Capability::ViewportEvents) {
                return Poll::Done(Outcome::Skipped("ViewportEvents non déclarée".into()));
            }
            let sc = *scroll.get_or_insert_with(|| {
                let sc = s.create(WidgetKind::ScrollArea);
                s.set(sc, Prop::MinSize { width: 200, height: 150 });
                s.set(sc, Prop::VExpand(true));
                let tall = s.create(WidgetKind::Box(Orientation::Vertical));
                s.set(tall, Prop::MinSize { width: 100, height: 5000 });
                s.insert(sc, tall, 0);
                s.insert(s.root(), sc, 0);
                s.set(sc, Prop::ReportViewport(true));
                s.set(sc, Prop::ScrollOffset(400.0));
                sc
            });
            let moved = s.has_event(|e| matches!(e, UiEvent::ViewportChanged { id, offset, height } if *id == sc && *offset > 100.0 && *height > 0.0));
            // Une note par position reçue : le rapport dit où le défilement s'est arrêté.
            let seen: Vec<String> = s.events.borrow().iter().filter_map(|e| match e {
                UiEvent::ViewportChanged { id, offset, height } if *id == sc => Some(format!("partie visible reçue : {offset} (hauteur {height})")),
                _ => None,
            }).collect();
            for n in seen.iter().skip(seen_offsets) {
                s.note(n.clone());
            }
            seen_offsets = seen.len();
            if moved {
                s.remove_destroy(Some(s.root()), sc);
                Poll::Done(Outcome::Passed)
            } else {
                Poll::Wait
            }
        }),
    );

    let fired = Rc::new(Cell::new(0));
    let stopped_fired = Rc::new(Cell::new(false));
    let mut started = false;
    add(
        "minuteurs",
        100,
        Box::new(move |s| {
            if !started {
                started = true;
                let f = fired.clone();
                s.backend.start_timer(
                    10,
                    Box::new(move || {
                        f.set(f.get() + 1);
                        f.get() < 3
                    }),
                );
                let sf = stopped_fired.clone();
                let t = s.backend.start_timer(5_000, Box::new(move || {
                    sf.set(true);
                    false
                }));
                s.backend.stop_timer(t);
                return Poll::Wait;
            }
            match fired.get() {
                n if n < 3 => Poll::Wait,
                3 if !stopped_fired.get() => Poll::Done(Outcome::Passed),
                n => Poll::Done(Outcome::Failed(format!("{n} déclenchements (3 attendus) ou minuteur arrêté déclenché"))),
            }
        }),
    );

    let seen: Arc<Mutex<Option<ThreadId>>> = Arc::new(Mutex::new(None));
    let mut sent = false;
    add(
        "thread_ui.dispatcher",
        100,
        Box::new(move |s| {
            if !sent {
                sent = true;
                let d = s.backend.dispatcher();
                let seen = seen.clone();
                std::thread::spawn(move || {
                    d.invoke(Box::new(move || {
                        *seen.lock().unwrap() = Some(std::thread::current().id());
                    }));
                });
                return Poll::Wait;
            }
            match *seen.lock().unwrap() {
                None => Poll::Wait,
                Some(t) if t == s.ui_thread => Poll::Done(Outcome::Passed),
                Some(t) => Poll::Done(Outcome::Failed(format!("closure exécutée sur {t:?}, pas sur le thread UI"))),
            }
        }),
    );

    let order: Arc<Mutex<Vec<u32>>> = Arc::default();
    let mut sent = false;
    add(
        "thread_ui.ordre",
        200,
        Box::new(move |s| {
            const N: u32 = 500;
            if !sent {
                sent = true;
                let d = s.backend.dispatcher();
                let o = order.clone();
                d.invoke(Box::new(move || o.lock().unwrap().push(0)));
                if !order.lock().unwrap().is_empty() {
                    return Poll::Done(Outcome::Failed("invoke depuis le thread UI : exécuté tout de suite, au lieu de plus tard".into()));
                }
                let order = order.clone();
                std::thread::spawn(move || {
                    for i in 1..=N {
                        let o = order.clone();
                        d.invoke(Box::new(move || o.lock().unwrap().push(i)));
                    }
                });
                return Poll::Wait;
            }
            let seen = order.lock().unwrap();
            if seen.len() <= N as usize {
                drop(seen);
                // Du temps réel : dans une JVM de test, celui des minuteurs est
                // simulé et passe plus vite que le thread qui envoie.
                std::thread::sleep(std::time::Duration::from_millis(5));
                return Poll::Wait;
            }
            Poll::Done(match seen.windows(2).find(|w| w[0] > w[1]) {
                None => Outcome::Passed,
                Some(w) => Outcome::Failed(format!("{} exécutée après {}", w[1], w[0])),
            })
        }),
    );

    let got: Rc<RefCell<Option<Option<String>>>> = Rc::default();
    let mut asked = false;
    add(
        "presse_papiers",
        100,
        Box::new(move |s| {
            let (w, r) = (s.caps.supports(Capability::ClipboardWrite), s.caps.supports(Capability::ClipboardRead));
            if !w {
                return Poll::Done(match s.backend.set_clipboard_text("x") {
                    Err(PlatformError::Unsupported(_)) => Outcome::Passed,
                    other => Outcome::Failed(format!("ClipboardWrite non déclarée mais set_clipboard_text → {other:?}")),
                });
            }
            if !asked {
                asked = true;
                if let Err(e) = s.backend.set_clipboard_text("NativeUI conformité ✓") {
                    return Poll::Done(Outcome::Failed(format!("set_clipboard_text : {e}")));
                }
                if !r {
                    return Poll::Done(Outcome::Passed);
                }
                let g = got.clone();
                if let Err(e) = s.backend.request_clipboard_text(Box::new(move |t| *g.borrow_mut() = Some(t))) {
                    return Poll::Done(Outcome::Failed(format!("request_clipboard_text : {e}")));
                }
                return Poll::Wait;
            }
            match got.borrow().clone() {
                None => Poll::Wait,
                Some(Some(t)) if t == "NativeUI conformité ✓" => Poll::Done(Outcome::Passed),
                Some(t) => Poll::Done(Outcome::Failed(format!("relu {t:?}"))),
            }
        }),
    );

    add(
        "erreurs_explicites",
        1,
        Box::new(|s| {
            let caps = &s.caps;
            let mut errors = Vec::new();
            let mut check = |c: Capability, what: &str, r: PlatformResult<()>| {
                let declared = caps.supports(c);
                match (&r, declared) {
                    (Err(PlatformError::Unsupported(_)), true) => errors.push(format!("{what} : Unsupported alors que {c} est déclarée")),
                    (Ok(()), false) => errors.push(format!("{what} : Ok alors que {c} n'est pas déclarée (dégradation silencieuse)")),
                    _ => {}
                }
            };
            let probe = s.create(WidgetKind::Label);
            s.insert(s.root(), probe, 0);
            check(Capability::WidgetBounds, "bounds", s.backend.bounds(probe).map(|_| ()));
            check(Capability::AccessibilityAnnouncements, "announce", s.backend.announce(Some(probe), "Conformité", Politeness::Polite));
            let root = s.root();
            check(Capability::SoftKeyboard, "set_soft_keyboard", s.backend.set_soft_keyboard(root, false));
            check(Capability::OrientationLock, "set_orientation_lock", s.backend.set_orientation_lock(root, OrientationLock::Free));
            if !caps.supports(Capability::Permissions) {
                check(Capability::Permissions, "request_permission", s.backend.request_permission(Permission::Notifications, Box::new(|_| {})));
            }
            if !caps.supports(Capability::Trash) {
                check(Capability::Trash, "move_to_trash", s.backend.move_to_trash(std::path::Path::new("/nativeui/inexistant")));
            }
            if !caps.supports(Capability::OpenUri) {
                check(Capability::OpenUri, "open_uri", s.backend.open_uri("https://example.invalid"));
            }
            if !caps.supports(Capability::SystemNotifications) {
                check(Capability::SystemNotifications, "notify", s.backend.notify("t", "b"));
            }
            // Les services qui ouvrent une fenêtre du système ne sont sondés que
            // là où ils doivent refuser ; un partage vide ou un PDF absent ne
            // montrerait rien non plus.
            let missing = std::path::Path::new("/nativeui/inexistant.pdf");
            if !caps.supports(Capability::Printing) {
                check(Capability::Printing, "print_pdf", s.backend.print_pdf(None, "t", missing, Box::new(|_| {})));
            }
            if !caps.supports(Capability::Share) {
                check(Capability::Share, "share", s.backend.share(None, &ShareContent { text: Some("t".into()), ..Default::default() }));
            }
            if !caps.supports(Capability::GlobalShortcuts) {
                let f12 = Shortcut::parse("Primary+F12").expect("raccourci valide");
                check(Capability::GlobalShortcuts, "register_global_shortcut", s.backend.register_global_shortcut(&f12, "t", Rc::new(|| {}), Box::new(|_| {})).map(|_| ()));
            } else if *caps.support(Capability::GlobalShortcuts) == Support::Supported {
                // Pris puis rendu pour de vrai ; sous Linux, le bureau
                // demanderait l'accord de l'utilisateur.
                let rare = Shortcut::parse("Primary+Alt+Shift+F11").expect("raccourci valide");
                for _ in 0..2 {
                    let r = s.backend.register_global_shortcut(&rare, "Conformité", Rc::new(|| {}), Box::new(|_| {}));
                    match r {
                        Ok(token) => s.backend.unregister_global_shortcut(token),
                        Err(e) => return Poll::Done(Outcome::Failed(format!("raccourci global libre refusé : {e}"))),
                    }
                }
            }
            if !caps.supports(Capability::WindowCapture) {
                check(Capability::WindowCapture, "grab_to_png", s.backend.grab_to_png(s.window.get().unwrap_or(probe), &std::env::temp_dir().join("nativeui-conformite.png")));
            }
            let info = s.backend.system_info();
            if info.os_name.is_empty() || info.cpu_count == 0 || info.screens.iter().any(|s| s.scale <= 0.0 || s.bounds.width <= 0.0) {
                errors.push(format!("system_info incohérent : {info:?}"));
            }
            s.remove_destroy(Some(s.root()), probe);
            if errors.is_empty() {
                Poll::Done(Outcome::Passed)
            } else {
                Poll::Done(Outcome::Failed(errors.join(" ; ")))
            }
        }),
    );

    let mut made: Option<(WidgetId, WidgetId, WidgetId)> = None;
    add(
        "accessibilite",
        20,
        Box::new(move |s| {
            if !s.caps.supports(Capability::Accessibility) {
                return Poll::Done(Outcome::Skipped("Accessibility non déclarée".into()));
            }
            if made.is_none() {
                let label = s.create(WidgetKind::Label);
                s.set(label, Prop::Text("Nom".into()));
                let field = s.create(WidgetKind::LineEdit);
                let canvas = s.create(WidgetKind::Canvas);
                // Rôle avant l'insertion : GTK le fixe à l'affichage.
                s.set(canvas, Prop::AccessibleRole(AccessibleRole::Document));
                s.set(canvas, Prop::AccessibleName("Éditeur".into()));
                s.set(canvas, Prop::AccessibleDescription("Vue dessinée".into()));
                for id in [label, field, canvas] {
                    s.insert(s.root(), id, 0);
                }
                s.set(field, Prop::AccessibleLabelledBy(Some(label)));
                s.set(field, Prop::AccessibleState(AccessibleState { required: true, ..Default::default() }));
                s.set(label, Prop::AccessibleHidden(false));
                s.set(field, Prop::AccessibleLabelledBy(None));
                made = Some((label, field, canvas));
                return Poll::Wait;
            }
            if let Some((a, b, c)) = made.take() {
                for id in [a, b, c] {
                    s.remove_destroy(Some(s.root()), id);
                }
            }
            Poll::Done(Outcome::Passed)
        }),
    );

    // Une vue dessinée doit se lire comme le contrôle natif qu'elle imite.
    let mut made: Option<[WidgetId; 4]> = None;
    let (mut waited, mut before) = (0, None::<String>);
    add(
        "accessibilite.relue",
        60,
        Box::new(move |s| {
            if !s.caps.supports(Capability::AccessibilityInspection) {
                return Poll::Done(Outcome::Skipped("AccessibilityInspection non déclarée".into()));
            }
            let checked = |on| Prop::AccessibleState(AccessibleState { checked: Some(on), ..Default::default() });
            let ids = *made.get_or_insert_with(|| {
                let ids = [WidgetKind::Button, WidgetKind::CheckBox, WidgetKind::Canvas, WidgetKind::Canvas].map(|k| s.create(k));
                s.set(ids[0], Prop::Text("Natif".into()));
                s.set(ids[1], Prop::Text("Case".into()));
                for (id, role, name) in [(ids[2], AccessibleRole::Button, "Dessiné"), (ids[3], AccessibleRole::CheckBox, "Case dessinée")] {
                    s.set(id, Prop::AccessibleRole(role));
                    s.set(id, Prop::AccessibleName(name.into()));
                    s.set(id, Prop::AccessibleDescription("Aide".into()));
                }
                s.set(ids[3], checked(false));
                ids.iter().for_each(|id| s.insert(s.root(), *id, 0));
                ids
            });
            // Le système peut ne décrire un widget qu'une fois affiché.
            waited += 1;
            if waited < 10 {
                return Poll::Wait;
            }
            let read = ids.map(|id| s.backend.accessible_info(id));
            let [Ok(Some(button)), Ok(Some(check)), Ok(Some(drawn)), Ok(Some(drawn_check))] = read else {
                return Poll::Done(Outcome::Failed(format!("illisible : {read:?}")));
            };
            let mut wrong = Vec::new();
            for (what, native, drawn, name) in [("bouton", &button, &drawn, "Dessiné"), ("case", &check, &drawn_check, "Case dessinée")] {
                if native.role != drawn.role || drawn.role.is_empty() {
                    wrong.push(format!("{what} : rôle {:?}, natif {:?}", drawn.role, native.role));
                }
                if (drawn.name.as_str(), drawn.description.as_str(), drawn.hidden) != (name, "Aide", false) {
                    wrong.push(format!("{what} : {drawn:?}"));
                }
            }
            if button.name != "Natif" || button.hidden {
                wrong.push(format!("bouton natif : {button:?}"));
            }
            match &before {
                None if wrong.is_empty() => {
                    before = Some(drawn_check.value);
                    s.set(ids[3], checked(true));
                    waited = 5;
                    return Poll::Wait;
                }
                Some(b) if *b == drawn_check.value => wrong.push(format!("cocher ne change pas la valeur lue : {b:?}")),
                _ => {}
            }
            ids.iter().for_each(|id| s.remove_destroy(Some(s.root()), *id));
            Poll::Done(if wrong.is_empty() { Outcome::Passed } else { Outcome::Failed(wrong.join(" ; ")) })
        }),
    );

    let mut fields: Vec<WidgetId> = Vec::new();
    add(
        "clavier.champ",
        20,
        Box::new(move |s| {
            if !s.caps.supports(Capability::SoftKeyboard) {
                return Poll::Done(Outcome::Skipped("SoftKeyboard non déclarée".into()));
            }
            if fields.is_empty() {
                for input in [KeyboardInput::Text, KeyboardInput::Number, KeyboardInput::Decimal, KeyboardInput::Phone, KeyboardInput::Email, KeyboardInput::Url] {
                    let f = s.create(WidgetKind::LineEdit);
                    s.set(f, Prop::Keyboard(KeyboardHint { input, return_key: ReturnKey::Next }));
                    s.set(f, Prop::Text("12".into()));
                    s.insert(s.root(), f, 0);
                    fields.push(f);
                }
                return Poll::Wait;
            }
            for f in fields.drain(..) {
                s.remove_destroy(Some(s.root()), f);
            }
            Poll::Done(Outcome::Passed)
        }),
    );

    add(
        "extensions_natives",
        1,
        Box::new(|s| {
            let declared = s.caps.supports(Capability::NativeHandles);
            match (declared, s.backend.native().is_some()) {
                (true, true) | (false, false) => Poll::Done(Outcome::Passed),
                (true, false) => Poll::Done(Outcome::Failed("NativeHandles déclarée mais Backend::native() renvoie None".into())),
                (false, true) => Poll::Done(Outcome::Failed("Backend::native() disponible mais NativeHandles non déclarée".into())),
            }
        }),
    );

    add(
        "apparence",
        1,
        Box::new(|s| {
            let a = s.backend.appearance();
            s.note(format!("sombre : {}, contraste élevé : {}, animations réduites : {}", a.dark, a.high_contrast, a.reduced_motion));
            s.backend.set_color_scheme(ColorScheme::Dark);
            s.backend.set_color_scheme(ColorScheme::System);
            Poll::Done(Outcome::Passed)
        }),
    );

    let mut phase = 0;
    let mut second: Option<WidgetId> = None;
    add(
        "cycle_de_vie.fenetres",
        40,
        Box::new(move |s| {
            phase += 1;
            match phase {
                1 => {
                    let w = s.create(WidgetKind::Window);
                    s.set(w, Prop::Title("Seconde fenêtre".into()));
                    let l = s.create(WidgetKind::Label);
                    s.set(l, Prop::Text("Bonjour".into()));
                    s.insert(w, l, 0);
                    s.apply(Mutation::Present { window: w });
                    second = Some(w);
                    Poll::Wait
                }
                2..=4 => Poll::Wait,
                5 => {
                    if let Some(w) = second.take() {
                        s.apply(Mutation::Close { window: w });
                        s.apply(Mutation::Destroy { id: w });
                    }
                    Poll::Wait
                }
                6..=8 => Poll::Wait,
                _ => Poll::Done(Outcome::Passed),
            }
        }),
    );

    // En dernier : porte sur toute la suite.
    add(
        "thread_ui.sans_reentrance",
        1,
        Box::new(|s| {
            let v = s.violations.borrow();
            Poll::Done(match v.first() {
                None => Outcome::Passed,
                Some(first) => Outcome::Failed(format!("{} fois, dont : {first}", v.len())),
            })
        }),
    );

    add(
        "fermeture",
        1,
        Box::new(|s| {
            if let Some(w) = s.window.take() {
                s.apply(Mutation::Close { window: w });
                s.apply(Mutation::Destroy { id: w });
            }
            Poll::Done(Outcome::Passed)
        }),
    );

    v
}
