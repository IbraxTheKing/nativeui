//! Vues déclarées en balisage (`.nuiv`) et feuilles de style (`.nuis`).
//!
//! Une vue décrit **quels widgets natifs** composent une interface et
//! comment ils s'emboîtent ; la feuille de style règle leurs propriétés
//! natives (marges, typographie du système, tons…). Le comportement reste
//! en Rust : on récupère les widgets par leur `id`.
//!
//! ```ignore
//! use nativeui::prelude::*;
//!
//! let app = Application::new("com.exemple.vue");
//! nativeui::markup::load_style("app", nativeui::include_ui!("ui/app.nuis")).unwrap();
//! let view = View::from_source(nativeui::include_ui!("ui/main.nuiv")).unwrap();
//! let ok: PushButton = view.get("ok");
//! view.fill("contenu", &Label::new("Inséré depuis Rust"));
//! view.action_triggered().connect(|id| println!("action {id}"));
//! ```
//!
//! Avec `NATIVEUI_HOT_RELOAD=1`, les fichiers sont relus depuis le disque et
//! surveillés : un style modifié s'applique aussitôt ; une vue dont seuls
//! les attributs changent est mise à jour sur place (une vue dont la
//! structure change demande un redémarrage).

mod dynamic;
mod parse;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use nativeui_core::{InlineStyle, Property, Signal, StyleError, StyleSheet};
use nativeui_platform::{Orientation, Prop, SplitPane, StandardIcon, TabItem, Tone, WidgetId, WidgetKind};

pub use dynamic::{elements, register_element, BindError, Bindable, Binding, CustomWidget, ElementInfo, EventValue, ValueKind, ViewEvent};
pub use parse::{parse as parse_view, Attr, Element};

use self::dynamic::Events;
use crate::widget::{ctx, impl_widget, Widget, WidgetExt};
use crate::*;

// ── Sources ─────────────────────────────────────────────────────────────

/// Fichier d'interface (`.nuiv` ou `.nuis`) : texte embarqué dans
/// l'exécutable et chemin du fichier pendant le développement.
#[derive(Clone, Copy, Debug)]
pub struct Source {
    /// Contenu embarqué à la compilation.
    pub text: &'static str,
    /// Chemin absolu du fichier source (rechargement à chaud).
    pub path: &'static str,
}

impl Source {
    /// Texte à utiliser : le fichier sur disque en rechargement à chaud
    /// (s'il existe), sinon le texte embarqué.
    pub fn current_text(&self) -> String {
        if hot_reload() {
            if let Ok(t) = std::fs::read_to_string(self.path) {
                return t;
            }
        }
        self.text.to_string()
    }
}

/// Embarque un fichier d'interface, chemin relatif à la racine du crate :
/// `nativeui::include_ui!("ui/workbench.nuiv")`.
#[macro_export]
macro_rules! include_ui {
    ($path:literal) => {
        $crate::markup::Source {
            text: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $path)),
            path: concat!(env!("CARGO_MANIFEST_DIR"), "/", $path),
        }
    };
}

/// Rechargement à chaud demandé (`NATIVEUI_HOT_RELOAD=1`).
pub fn hot_reload() -> bool {
    std::env::var("NATIVEUI_HOT_RELOAD").is_ok_and(|v| v != "0" && !v.is_empty())
}

/// Intervalle de vérification des fichiers surveillés.
const WATCH_MS: u64 = 400;

/// Charge une feuille de style dans la couche `layer` (voir
/// [`nativeui_core::Context::set_style_sheet`]) ; surveillée en
/// rechargement à chaud.
pub fn load_style(layer: &str, src: Source) -> Result<(), StyleError> {
    if hot_reload() && Path::new(src.path).exists() {
        return ctx().watch_style_sheet(layer, src.path, WATCH_MS);
    }
    ctx().set_style_sheet(layer, StyleSheet::parse_file(src.text, src.path)?);
    Ok(())
}

/// Charge une feuille de style depuis un fichier (thème de l'utilisateur),
/// surveillée tant que l'application tourne.
pub fn load_style_file(layer: &str, path: impl Into<PathBuf>) -> Result<(), StyleError> {
    ctx().watch_style_sheet(layer, path, WATCH_MS)
}

thread_local! {
    static STYLE_CHANGED: RefCell<Option<Signal<()>>> = const { RefCell::new(None) };
}

/// Émis après chaque recalcul global des styles (feuille chargée ou
/// rechargée, thème clair/sombre changé) : le moment de relire les
/// propriétés personnalisées (`WidgetExt::style_color`) d'une vue dessinée.
/// Liez la connexion au widget (`Context::own`) pour la libérer avec lui.
pub fn style_changed() -> Signal<()> {
    STYLE_CHANGED.with(|s| {
        s.borrow_mut()
            .get_or_insert_with(|| {
                let sig: Signal<()> = Signal::new();
                let emit = sig.clone();
                ctx().on_style_changed(Rc::new(move || emit.emit(&())));
                sig
            })
            .clone()
    })
}

/// Feuille de style donnée en texte.
pub fn set_style(layer: &str, text: &str) -> Result<(), StyleError> {
    ctx().set_style_sheet(layer, StyleSheet::parse(text)?);
    Ok(())
}

// ── Widgets propres aux vues ────────────────────────────────────────────

/// Espace extensible (`<Spacer/>`) ou fixe (`<Spacer size="8"/>`).
#[derive(Clone)]
pub struct Spacer {
    id: WidgetId,
}

/// Emplacement (`<Slot id="…"/>`) rempli depuis Rust par [`View::fill`].
#[derive(Clone)]
pub struct Slot {
    id: WidgetId,
}

impl_widget!(Spacer, Slot);

macro_rules! any_widget {
    ($($v:ident($t:ty)),* $(,)?) => {
        /// Widget d'une vue, quel que soit son type.
        #[derive(Clone)]
        #[non_exhaustive]
        pub enum AnyWidget {
            $(#[doc = concat!("[`", stringify!($t), "`]")] $v($t),)*
        }

        impl Widget for AnyWidget {
            fn widget_id(&self) -> WidgetId {
                match self {
                    $(AnyWidget::$v(w) => w.widget_id(),)*
                }
            }
        }

        impl AnyWidget {
            fn type_name(&self) -> &'static str {
                match self {
                    $(AnyWidget::$v(_) => stringify!($t),)*
                }
            }
        }

        $(impl FromView for $t {
            fn from_any(w: &AnyWidget) -> Option<Self> {
                match w {
                    AnyWidget::$v(x) => Some(x.clone()),
                    _ => None,
                }
            }
        })*
    };
}

/// Types récupérables par [`View::get`].
pub trait FromView: Sized {
    /// Convertit l'élément trouvé, `None` si le type ne convient pas.
    fn from_any(w: &AnyWidget) -> Option<Self>;
}

impl FromView for AnyWidget {
    fn from_any(w: &AnyWidget) -> Option<Self> {
        Some(w.clone())
    }
}

any_widget!(
    VBox(VBoxLayout),
    HBox(HBoxLayout),
    Grid(GridLayout),
    Flow(FlowLayout),
    Overlay(Overlay),
    Card(Card),
    Scroll(ScrollArea),
    Stack(StackedWidget),
    Splitter(Splitter),
    Tabs(TabWidget),
    Expander(Expander),
    Label(Label),
    RichText(RichText),
    Markdown(Markdown),
    Badge(Badge),
    Button(PushButton),
    LineEdit(LineEdit),
    Switch(Switch),
    CheckBox(CheckBox),
    Progress(ProgressBar),
    Slider(Slider),
    Number(NumberField),
    Icon(Icon),
    TextEdit(TextEdit),
    Image(ImageView),
    Combo(ComboBox),
    Segmented(SegmentedControl),
    List(ListWidget),
    Tree(TreeView),
    Date(DatePicker),
    Canvas(Canvas),
    Separator(Separator),
    InfoBar(InfoBar),
    Spinner(Spinner),
    Spacer(Spacer),
    Slot(Slot),
    Custom(CustomWidget),
);

// ── Vue ─────────────────────────────────────────────────────────────────

struct SlotInfo {
    placeholder: WidgetId,
    /// Onglet parent : la page passe par l'API des onglets.
    tab: Option<(TabWidget, TabItem)>,
    classes: Vec<String>,
    /// Cellule d'une grille parente.
    cell: Option<Prop>,
    filled: Option<WidgetId>,
}

struct Inner {
    root: AnyWidget,
    doc: Element,
    /// Widgets dans l'ordre du document (voir `flatten`).
    order: Vec<AnyWidget>,
    by_id: HashMap<String, AnyWidget>,
    slots: HashMap<String, SlotInfo>,
    /// Actions des boutons (`action="…"`), par widget.
    actions: HashMap<WidgetId, String>,
    events: Rc<Events>,
    /// Remettent les valeurs liées après un rechargement.
    refresh: Vec<dynamic::Refresh>,
    /// Fenêtre créée par [`View::create_window`].
    window: Option<MainWindow>,
    /// Titres liés avant que la fenêtre n'existe.
    title: Option<Property<String>>,
    file: Option<PathBuf>,
}

/// Vue construite depuis un fichier `.nuiv`.
#[derive(Clone)]
pub struct View {
    inner: Rc<RefCell<Inner>>,
    action_triggered: Signal<String>,
}

impl Widget for View {
    fn widget_id(&self) -> WidgetId {
        self.inner.borrow().root.widget_id()
    }
}

impl View {
    /// Construit une vue depuis son texte.
    pub fn parse(src: &str) -> Result<View, StyleError> {
        Self::build(src, None)
    }

    /// Construit une vue depuis un fichier.
    pub fn load(path: impl Into<PathBuf>) -> Result<View, StyleError> {
        let path = path.into();
        let text = std::fs::read_to_string(&path)
            .map_err(|e| StyleError { file: Some(path.clone()), line: 0, col: 0, message: format!("lecture impossible : {e}") })?;
        Self::build(&text, Some(path))
    }

    /// Construit une vue embarquée par [`include_ui!`] ; surveillée en
    /// rechargement à chaud.
    pub fn from_source(src: Source) -> Result<View, StyleError> {
        let v = Self::build(&src.current_text(), Some(PathBuf::from(src.path)))?;
        if hot_reload() && Path::new(src.path).exists() {
            v.watch();
        }
        Ok(v)
    }

    fn build(text: &str, file: Option<PathBuf>) -> Result<View, StyleError> {
        let with_file = |mut e: StyleError| {
            e.file = file.clone();
            e
        };
        let doc = parse::parse(text).map_err(with_file)?;
        let action_triggered: Signal<String> = Signal::new();
        let inner = Rc::new(RefCell::new(Inner {
            root: AnyWidget::Spacer(Spacer { id: WidgetId(0) }),
            doc: doc.clone(),
            order: Vec::new(),
            by_id: HashMap::new(),
            slots: HashMap::new(),
            actions: HashMap::new(),
            events: Rc::default(),
            refresh: Vec::new(),
            window: None,
            title: None,
            file: file.clone(),
        }));
        let mut b = Builder { order: Vec::new(), by_id: HashMap::new(), slots: HashMap::new(), actions: HashMap::new(), signal: action_triggered.clone(), events: inner.borrow().events.clone(), view: Rc::downgrade(&inner), created: Vec::new() };
        let root = match window_content(&doc).and_then(|top| b.element(top, None)) {
            Ok(r) => r,
            Err(e) => {
                // Rien ne reste d'une vue invalide.
                for id in b.created.iter().rev() {
                    if ctx().parent(*id).is_none() {
                        ctx().destroy(*id);
                    }
                }
                return Err(with_file(e));
            }
        };
        {
            let mut i = inner.borrow_mut();
            i.root = root;
            i.order = b.order;
            i.by_id = b.by_id;
            i.slots = b.slots;
            i.actions = b.actions;
        }
        Ok(View { inner, action_triggered })
    }

    /// Widget `id` de la vue, du type demandé. Panique si l'id n'existe pas
    /// ou n'a pas ce type (erreur de programmation : la vue et le code ne
    /// sont plus d'accord).
    pub fn get<T: FromView>(&self, id: &str) -> T {
        match self.try_get(id) {
            Some(w) => w,
            None => {
                let i = self.inner.borrow();
                let file = i.file.as_ref().map(|f| f.display().to_string()).unwrap_or_else(|| "vue".into());
                match i.by_id.get(id) {
                    Some(w) => panic!("{file} : « {id} » est un {}, pas un {}", w.type_name(), std::any::type_name::<T>()),
                    None => panic!("{file} : aucun élément id=\"{id}\""),
                }
            }
        }
    }

    /// Comme [`View::get`], `None` si l'élément n'existe pas ou n'est pas de ce type.
    pub fn try_get<T: FromView>(&self, id: &str) -> Option<T> {
        self.inner.borrow().by_id.get(id).and_then(T::from_any)
    }

    /// Ids déclarés par la vue.
    pub fn ids(&self) -> Vec<String> {
        let mut v: Vec<String> = self.inner.borrow().by_id.keys().cloned().collect();
        v.sort();
        v
    }

    /// Met `widget` à la place de l'emplacement `<Slot id="slot"/>`. Il en
    /// reprend l'id (`#slot` dans les styles) s'il n'a pas de nom, et les
    /// classes. Remplir à nouveau remplace le widget précédent (sans le
    /// détruire).
    pub fn fill(&self, slot: &str, widget: &impl Widget) {
        let c = ctx();
        let mut inner = self.inner.borrow_mut();
        let file = inner.file.clone();
        let Some(info) = inner.slots.get_mut(slot) else {
            panic!("{} : aucun <Slot id=\"{slot}\"/>", file.map(|f| f.display().to_string()).unwrap_or_else(|| "vue".into()));
        };
        let w = widget.widget_id();
        let current = info.filled.unwrap_or(info.placeholder);
        if current == w {
            return;
        }
        if c.style_name(w).is_none() {
            c.set_style_name(w, Some(slot));
        }
        for cl in &info.classes {
            c.set_style_class(w, cl, true);
        }
        if let Some((tabs, item)) = &info.tab {
            if let Some(i) = tabs.index_of(&Raw(current)) {
                let was = tabs.current_index();
                tabs.remove_tab(i);
                tabs.insert_tab(i, &Raw(w), item.clone());
                if was == Some(i) {
                    tabs.set_current_index(i);
                }
            }
        } else if let Some(parent) = c.parent(current) {
            let index = c.children(parent).iter().position(|x| *x == current).unwrap_or(0);
            c.remove(parent, current);
            if let Some(cell) = &info.cell {
                c.set(w, cell.clone());
            }
            c.insert(parent, w, index);
        }
        info.filled = Some(w);
        if inner.root.widget_id() == current {
            inner.root = AnyWidget::Slot(Slot { id: w });
        }
    }

    /// Composant d'un module (voir [`register_element`]), avec son type.
    pub fn custom<T: Clone + 'static>(&self, id: &str) -> Option<T> {
        self.try_get::<CustomWidget>(id)?.get()
    }

    /// Évènements déclarés dans la vue (`on:click="save"`).
    pub fn event_triggered(&self) -> Signal<ViewEvent> {
        self.inner.borrow().events.signal.clone()
    }

    /// Appelle `f` pour chaque évènement qui porte ce nom :
    /// `view.on("save", |_| save())` pour `on:click="save"`.
    pub fn on(&self, handler: &str, mut f: impl FnMut(&ViewEvent) + 'static) -> nativeui_core::Connection {
        let name = handler.to_string();
        self.event_triggered().connect(move |e| {
            if e.handler == name {
                f(e);
            }
        })
    }

    /// Liaisons écrites dans la vue, dans l'ordre du document.
    pub fn bindings(&self) -> Vec<Binding> {
        let i = self.inner.borrow();
        let mut els = Vec::new();
        flatten(&i.doc, &mut els);
        let window = (i.doc.name == "Window").then_some(&i.doc);
        window.into_iter().chain(els).flat_map(dynamic::bindings_of).collect()
    }

    /// Relie `property` à chaque `bind:…="path"` de la vue. Un champ de
    /// saisie la met aussi à jour. En cas d'erreur, rien n'est relié.
    pub fn bind<T: Bindable>(&self, path: &str, property: &Property<T>) -> Result<(), BindError> {
        let wanted: Vec<Binding> = self.bindings().into_iter().filter(|b| b.path == path).collect();
        if wanted.is_empty() {
            return Err(BindError::UnknownPath(path.into()));
        }
        if let Some(b) = wanted.into_iter().find(|b| b.kind != T::KIND) {
            return Err(BindError::WrongKind { binding: b, given: T::KIND });
        }
        let (doc, order) = {
            let i = self.inner.borrow();
            (i.doc.clone(), i.order.clone())
        };
        let mut els = Vec::new();
        flatten(&doc, &mut els);
        let mut refresh = Vec::new();
        for (el, w) in els.iter().zip(&order) {
            for b in dynamic::bindings_of(el).iter().filter(|b| b.path == path) {
                refresh.extend(T::attach(w, &b.attribute, property));
            }
        }
        let window = {
            let mut i = self.inner.borrow_mut();
            i.refresh.extend(refresh);
            if dynamic::bindings_of(&doc).iter().any(|b| doc.name == "Window" && b.path == path) {
                i.title = (property as &dyn std::any::Any).downcast_ref::<Property<String>>().cloned();
            }
            i.window.clone()
        };
        if let Some(w) = window {
            self.bind_title(&w);
        }
        Ok(())
    }

    fn bind_title(&self, w: &MainWindow) {
        let title = self.inner.borrow().title.clone();
        if let Some(p) = title {
            let win = w.clone();
            w.own(p.observe(move |t| win.set_window_title(t)));
        }
    }

    /// Fenêtre d'une vue dont la racine est `<Window title width height>`,
    /// créée au premier appel, sans l'afficher. `None` pour une autre racine.
    pub fn create_window(&self) -> Option<MainWindow> {
        let (doc, existing) = {
            let i = self.inner.borrow();
            (i.doc.clone(), i.window.clone())
        };
        if existing.is_some() || doc.name != "Window" {
            return existing;
        }
        let w = MainWindow::new();
        apply_window(&doc, &w);
        w.set_central_widget(self);
        self.inner.borrow_mut().window = Some(w.clone());
        self.bind_title(&w);
        Some(w)
    }

    /// Émis au clic d'un bouton qui porte `action="…"`, avec cet identifiant.
    pub fn action_triggered(&self) -> &Signal<String> {
        &self.action_triggered
    }

    /// Fichier d'origine de la vue.
    pub fn file(&self) -> Option<PathBuf> {
        self.inner.borrow().file.clone()
    }

    /// Surveille le fichier de la vue et applique les changements
    /// d'attributs (textes, classes, styles, icônes…) sans reconstruire.
    pub fn watch(&self) {
        let Some(path) = self.file() else { return };
        let stamp = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let mut last = stamp(&path);
        let weak = Rc::downgrade(&self.inner);
        ctx().start_timer(
            WATCH_MS,
            Box::new(move || {
                let Some(inner) = weak.upgrade() else { return false };
                let now = stamp(&path);
                if now != last {
                    last = now;
                    let mut v = View { inner, action_triggered: Signal::new() };
                    match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| v.reload(&t).map_err(|e| e.to_string())) {
                        Ok(()) => eprintln!("nuiv : {} rechargé", path.display()),
                        Err(e) => eprintln!("nuiv : {}:{e}", path.display()),
                    }
                }
                true
            }),
        );
    }

    /// Applique une nouvelle version du texte de la vue. Seuls les
    /// attributs peuvent changer ; une structure différente est refusée.
    pub fn reload(&mut self, text: &str) -> Result<(), StyleError> {
        let doc = parse::parse(text)?;
        window_content(&doc)?;
        let (old, order, events) = {
            let i = self.inner.borrow();
            (i.doc.clone(), i.order.clone(), i.events.clone())
        };
        let mut els = Vec::new();
        flatten(&doc, &mut els);
        let mut old_els = Vec::new();
        flatten(&old, &mut old_els);
        let same_parts = |a: &Element, b: &Element| dynamic::fixed_attributes(a) == dynamic::fixed_attributes(b);
        if doc.shape() != old.shape() || !same_parts(&doc, &old) || !els.iter().zip(&old_els).all(|(a, b)| same_parts(a, b)) {
            return Err(parse::error(doc.line, doc.col, "la structure de la vue a changé : relancez l'application pour l'appliquer"));
        }
        for el in &els {
            // Une cellule déplacée passe, sans effet avant le prochain lancement.
            check_attrs(el, true)?;
        }
        let mut actions = HashMap::new();
        for (el, w) in els.iter().zip(order.iter()) {
            apply_attrs(el, w, &mut actions)?;
            events.apply(el, w);
        }
        let (window, title, refresh) = {
            let mut i = self.inner.borrow_mut();
            i.actions.extend(actions);
            i.doc = doc.clone();
            (i.window.clone(), i.title.clone(), i.refresh.clone())
        };
        if let Some(w) = window {
            apply_window(&doc, &w);
            if let Some(t) = title {
                w.set_window_title(&t.get());
            }
        }
        // Le texte écrit dans la vue vient de remplacer les valeurs liées.
        for f in refresh {
            f();
        }
        Ok(())
    }
}

/// Widget désigné par son seul identifiant (insertion générique).
struct Raw(WidgetId);
impl Widget for Raw {
    fn widget_id(&self) -> WidgetId {
        self.0
    }
}

/// Éléments qui portent un widget, dans l'ordre du document.
fn flatten<'a>(el: &'a Element, out: &mut Vec<&'a Element>) {
    if el.name == "Item" {
        return;
    }
    if el.name != "Tab" && el.name != "Window" {
        out.push(el);
    }
    for c in &el.children {
        flatten(c, out);
    }
}

// ── Construction ────────────────────────────────────────────────────────

struct Builder {
    order: Vec<AnyWidget>,
    by_id: HashMap<String, AnyWidget>,
    slots: HashMap<String, SlotInfo>,
    actions: HashMap<WidgetId, String>,
    signal: Signal<String>,
    events: Rc<Events>,
    view: std::rc::Weak<RefCell<Inner>>,
    created: Vec<WidgetId>,
}

fn err_at(el: &Element, m: impl Into<String>) -> StyleError {
    parse::error(el.line, el.col, m)
}

fn attr_err(a: &Attr, m: impl Into<String>) -> StyleError {
    parse::error(a.line, a.col, m)
}

fn num(el: &Element, name: &str) -> Result<Option<f64>, StyleError> {
    match el.attr_full(name) {
        None => Ok(None),
        Some(a) => a.value.trim().parse().map(Some).map_err(|_| attr_err(a, format!("{name} : nombre attendu"))),
    }
}

fn flag(el: &Element, name: &str) -> Result<Option<bool>, StyleError> {
    match el.attr_full(name) {
        None => Ok(None),
        Some(a) => match a.value.trim() {
            "true" | "yes" | "on" => Ok(Some(true)),
            "false" | "no" | "off" => Ok(Some(false)),
            _ => Err(attr_err(a, format!("{name} : true ou false attendu"))),
        },
    }
}

fn icon(el: &Element, name: &str) -> Result<Option<StandardIcon>, StyleError> {
    match el.attr_full(name) {
        None => Ok(None),
        Some(a) => StandardIcon::from_name(a.value.trim())
            .map(Some)
            .ok_or_else(|| attr_err(a, format!("icône « {} » inconnue (noms : folder, play, branch…)", a.value))),
    }
}

/// Texte d'un élément : attribut `text` ou contenu.
fn text_of(el: &Element) -> Option<String> {
    el.attr("text").map(String::from).or_else(|| (!el.text.is_empty()).then(|| el.text.clone()))
}

/// Attributs propres à chaque élément (en plus des attributs communs et
/// des propriétés de style).
fn allowed(name: &str) -> &'static [&'static str] {
    match name {
        "Window" => &["title", "width", "height"],
        "Label" | "Badge" | "RichText" | "Markdown" => &["text"],
        "Button" => &["text", "icon", "checked", "action"],
        "LineEdit" | "PasswordField" | "SearchField" => &["text", "placeholder"],
        "Switch" => &["checked"],
        "CheckBox" => &["text", "checked"],
        "ProgressBar" => &["min", "max", "value"],
        "Slider" => &["min", "max", "step", "value"],
        "NumberField" => &["min", "max", "step", "value", "digits"],
        "Icon" => &["icon", "size"],
        "TextEdit" => &["text", "code"],
        "ComboBox" | "Segmented" => &["items", "selected"],
        "Stack" => &["current"],
        "Splitter" | "HSplitter" | "VSplitter" => &["orientation", "keep", "position"],
        "Expander" => &["title", "subtitle", "expanded"],
        "InfoBar" => &["title", "text", "closable"],
        "Spinner" => &["active"],
        "Flow" => &["item-width"],
        "Card" => &["glass"],
        "Spacer" => &["size"],
        _ => &[],
    }
}

/// Attributs propres, `<Tab>` compris.
fn attributes(name: &str) -> &'static [&'static str] {
    if name == "Tab" {
        TAB
    } else if name == "Item" {
        &["text"]
    } else {
        allowed(name)
    }
}

/// Élément à construire : le contenu de `<Window>`, ou la racine elle-même.
fn window_content(doc: &Element) -> Result<&Element, StyleError> {
    if doc.name != "Window" {
        return Ok(doc);
    }
    for a in &doc.attrs {
        match dynamic::check_attribute(doc, a) {
            Some(r) => r?,
            None if a.name == "id" || allowed("Window").contains(&a.name.as_str()) => {}
            None => return Err(attr_err(a, format!("attribut « {} » inconnu sur <Window>", a.name))),
        }
    }
    num(doc, "width")?;
    num(doc, "height")?;
    match doc.children.as_slice() {
        [one] => Ok(one),
        [] => Err(err_at(doc, "<Window> contient un élément (mettez-y une VBox)")),
        [_, second, ..] => Err(err_at(second, "<Window> n'a qu'un enfant (mettez-y une VBox)")),
    }
}

fn apply_window(doc: &Element, w: &MainWindow) {
    w.set_window_title(doc.attr("title").unwrap_or(""));
    let size = |name| num(doc, name).ok().flatten();
    if let (Some(width), Some(height)) = (size("width"), size("height")) {
        w.resize(width as i32, height as i32);
    }
}

/// Refuse un attribut que l'élément n'accepte pas.
fn check_attrs(el: &Element, in_grid: bool) -> Result<(), StyleError> {
    for a in &el.attrs {
        if let Some(r) = dynamic::check_attribute(el, a) {
            r?;
            continue;
        }
        let ok = COMMON.contains(&a.name.as_str())
            || allowed(&el.name).contains(&a.name.as_str())
            || dynamic::custom_attribute(&el.name, &a.name)
            || nativeui_core::style::known_property(&a.name) && !a.name.starts_with("--")
            || in_grid && GRID_CELL.contains(&a.name.as_str());
        if !ok {
            return Err(attr_err(a, format!("attribut « {} » inconnu sur <{}>", a.name, el.name)));
        }
    }
    Ok(())
}

const COMMON: &[&str] = &["id", "class", "style", "tooltip", "enabled"];
const GRID_CELL: &[&str] = &["row", "column", "row-span", "column-span"];
const TAB: &[&str] = &["title", "icon", "closable", "modified"];

impl Builder {
    fn element(&mut self, el: &Element, parent: Option<&Element>) -> Result<AnyWidget, StyleError> {
        check_attrs(el, parent.is_some_and(|p| p.name == "Grid"))?;
        let text = text_of(el).unwrap_or_default();
        let w = match el.name.as_str() {
            "VBox" => AnyWidget::VBox(VBoxLayout::new()),
            "HBox" => AnyWidget::HBox(HBoxLayout::new()),
            "Grid" => AnyWidget::Grid(GridLayout::new()),
            "Flow" => AnyWidget::Flow(FlowLayout::new()),
            "Overlay" => AnyWidget::Overlay(Overlay::new()),
            "Card" => AnyWidget::Card(if flag(el, "glass")? == Some(true) { Card::glass() } else { Card::new() }),
            "ScrollArea" => AnyWidget::Scroll(ScrollArea::new()),
            "Stack" => AnyWidget::Stack(StackedWidget::new()),
            "Splitter" | "HSplitter" | "VSplitter" => {
                let o = match (el.name.as_str(), el.attr("orientation")) {
                    ("VSplitter", _) | (_, Some("vertical")) => Orientation::Vertical,
                    ("HSplitter", _) | (_, None | Some("horizontal")) => Orientation::Horizontal,
                    _ => return Err(err_at(el, "orientation : horizontal ou vertical")),
                };
                AnyWidget::Splitter(Splitter::new(o))
            }
            "Tabs" => AnyWidget::Tabs(TabWidget::new()),
            "Expander" => AnyWidget::Expander(Expander::new(el.attr("title").unwrap_or(""))),
            "Label" => AnyWidget::Label(Label::new(&text)),
            "RichText" => AnyWidget::RichText(RichText::from_markdown(&text)),
            "Markdown" => AnyWidget::Markdown(Markdown::new()),
            "Badge" => AnyWidget::Badge(Badge::new(&text, Tone::Neutral)),
            "Button" => AnyWidget::Button(PushButton::new(&text)),
            "LineEdit" => AnyWidget::LineEdit(LineEdit::new()),
            "PasswordField" => AnyWidget::LineEdit(LineEdit::password()),
            "SearchField" => AnyWidget::LineEdit(LineEdit::search()),
            "Switch" => AnyWidget::Switch(Switch::new(false)),
            "CheckBox" => AnyWidget::CheckBox(CheckBox::new(&text, false)),
            "ProgressBar" => AnyWidget::Progress(ProgressBar::new()),
            "Slider" | "NumberField" => {
                let (min, max) = (num(el, "min")?.unwrap_or(0.0), num(el, "max")?.unwrap_or(100.0));
                let step = num(el, "step")?.unwrap_or(1.0);
                if el.name == "Slider" {
                    AnyWidget::Slider(Slider::new(min, max, step))
                } else {
                    AnyWidget::Number(NumberField::new(min, max, step))
                }
            }
            "Icon" => AnyWidget::Icon(Icon::new(icon(el, "icon")?.unwrap_or(StandardIcon::Info))),
            "TextEdit" => AnyWidget::TextEdit(if flag(el, "code")? == Some(true) { TextEdit::code() } else { TextEdit::new() }),
            "Image" => AnyWidget::Image(ImageView::new()),
            "ComboBox" | "Segmented" => {
                let mut items: Vec<String> = el.attr("items").map(|s| s.split(';').map(|x| x.trim().to_string()).collect()).unwrap_or_default();
                for c in &el.children {
                    if c.name != "Item" {
                        return Err(err_at(c, format!("<{}> n'accepte que des <Item>", el.name)));
                    }
                    items.push(text_of(c).unwrap_or_default());
                }
                let refs: Vec<&str> = items.iter().map(String::as_str).collect();
                if el.name == "ComboBox" {
                    AnyWidget::Combo(ComboBox::new(&refs))
                } else {
                    AnyWidget::Segmented(SegmentedControl::new(&refs))
                }
            }
            "List" => AnyWidget::List(ListWidget::new()),
            "Tree" => AnyWidget::Tree(TreeView::new()),
            "DatePicker" => AnyWidget::Date(DatePicker::new()),
            "Canvas" => AnyWidget::Canvas(Canvas::new()),
            "Separator" => AnyWidget::Separator(Separator::new()),
            "InfoBar" => AnyWidget::InfoBar(InfoBar::new(el.attr("title").unwrap_or(""), &text, Tone::Neutral)),
            "Spinner" => AnyWidget::Spinner(Spinner::new()),
            "Spacer" => AnyWidget::Spacer(Spacer { id: ctx().create(WidgetKind::Spacer) }),
            "Slot" => AnyWidget::Slot(Slot { id: ctx().create(WidgetKind::Box(Orientation::Vertical)) }),
            "Tab" | "Item" => return Err(err_at(el, format!("<{}> n'est permis que dans <{}>", el.name, if el.name == "Tab" { "Tabs" } else { "ComboBox> ou <Segmented" }))),
            "Window" => return Err(err_at(el, "<Window> n'est permis qu'à la racine")),
            o if dynamic::is_custom(o) => dynamic::build_custom(el)?,
            o => return Err(err_at(el, format!("élément <{o}> inconnu"))),
        };
        let id = w.widget_id();
        self.created.push(id);
        // Les valeurs par défaut des constructeurs restent modifiables par
        // les feuilles de style.
        if !matches!(w, AnyWidget::Custom(_)) {
            ctx().unpin(id);
        }
        if let Some(name) = el.attr("id") {
            if self.by_id.insert(name.to_string(), w.clone()).is_some() {
                return Err(err_at(el, format!("id « {name} » en double")));
            }
        }
        self.order.push(w.clone());
        apply_attrs(el, &w, &mut self.actions)?;
        self.events.apply(el, &w);
        if let AnyWidget::Button(b) = &w {
            let (sig, view) = (self.signal.clone(), self.view.clone());
            let bid = b.widget_id();
            b.clicked().connect(move |_| {
                let action = view.upgrade().and_then(|v| v.borrow().actions.get(&bid).cloned());
                if let Some(a) = action {
                    sig.emit(&a);
                }
            });
        }
        if let AnyWidget::Slot(s) = &w {
            let Some(name) = el.attr("id") else { return Err(err_at(el, "un <Slot> doit avoir un id")) };
            if !el.children.is_empty() {
                return Err(err_at(el, "un <Slot> est vide : il est rempli depuis Rust"));
            }
            let classes = el.attr("class").map(|c| c.split_whitespace().map(String::from).collect()).unwrap_or_default();
            self.slots.insert(name.to_string(), SlotInfo { placeholder: s.id, tab: None, classes, cell: None, filled: None });
        }
        self.children(el, &w)?;
        Ok(w)
    }

    fn children(&mut self, el: &Element, w: &AnyWidget) -> Result<(), StyleError> {
        let kids = &el.children;
        let single = |what: &str| -> Result<(), StyleError> {
            if kids.len() > 1 {
                Err(err_at(&kids[1], format!("<{}> n'a qu'un enfant ({what})", el.name)))
            } else {
                Ok(())
            }
        };
        match w {
            AnyWidget::Combo(_) | AnyWidget::Segmented(_) => return Ok(()),
            AnyWidget::VBox(_) | AnyWidget::HBox(_) | AnyWidget::Flow(_) | AnyWidget::Overlay(_) | AnyWidget::Stack(_) | AnyWidget::Grid(_) => {}
            AnyWidget::Card(_) | AnyWidget::Scroll(_) | AnyWidget::Expander(_) => single("mettez-y une VBox")?,
            AnyWidget::Splitter(_) => {
                if kids.len() != 2 {
                    return Err(err_at(el, format!("<{}> attend exactement deux enfants (début, fin)", el.name)));
                }
            }
            AnyWidget::Tabs(_) => {}
            _ if !kids.is_empty() => return Err(err_at(&kids[0], format!("<{}> n'a pas d'enfants", el.name))),
            _ => return Ok(()),
        }
        for (i, k) in kids.iter().enumerate() {
            if let AnyWidget::Tabs(tabs) = w {
                if k.name != "Tab" {
                    return Err(err_at(k, "<Tabs> n'accepte que des <Tab title=\"…\">"));
                }
                for a in &k.attrs {
                    if let Some(r) = dynamic::check_attribute(k, a) {
                        r?;
                        continue;
                    }
                    if !TAB.contains(&a.name.as_str()) {
                        return Err(attr_err(a, format!("attribut « {} » inconnu sur <Tab>", a.name)));
                    }
                }
                if k.children.len() != 1 {
                    return Err(err_at(k, "<Tab> contient exactement un élément (sa page)"));
                }
                let page = self.element(&k.children[0], Some(k))?;
                let item = TabItem {
                    title: k.attr("title").unwrap_or("").into(),
                    icon: icon(k, "icon")?,
                    closable: flag(k, "closable")?.unwrap_or(false),
                    modified: flag(k, "modified")?.unwrap_or(false),
                    ..Default::default()
                };
                tabs.insert_tab(usize::MAX, &page, item.clone());
                if let AnyWidget::Slot(_) = page {
                    if let Some(info) = self.slots.get_mut(k.children[0].attr("id").unwrap_or("")) {
                        info.tab = Some((tabs.clone(), item));
                    }
                }
                continue;
            }
            let child = self.element(k, Some(el))?;
            match w {
                AnyWidget::VBox(b) => b.add_widget(&child),
                AnyWidget::HBox(b) => b.add_widget(&child),
                AnyWidget::Flow(f) => f.add_widget(&child),
                AnyWidget::Overlay(o) => o.add_widget(&child),
                AnyWidget::Stack(s) => {
                    s.add_widget(&child);
                }
                AnyWidget::Card(c) => c.set_layout(&child),
                AnyWidget::Scroll(s) => s.set_widget(&child),
                AnyWidget::Expander(e) => e.set_widget(&child),
                AnyWidget::Splitter(s) if i == 0 => s.set_start(&child),
                AnyWidget::Splitter(s) => s.set_end(&child),
                AnyWidget::Grid(g) => {
                    let n = |a: &str, d: i32| num(k, a).map(|v| v.map(|x| x as i32).unwrap_or(d));
                    let (row, column, row_span, column_span) = (n("row", 0)?, n("column", 0)?, n("row-span", 1)?, n("column-span", 1)?);
                    g.add_widget_span(&child, row, column, row_span, column_span);
                    if let (AnyWidget::Slot(_), Some(name)) = (&child, k.attr("id")) {
                        if let Some(info) = self.slots.get_mut(name) {
                            info.cell = Some(Prop::GridCell { row, column, row_span, column_span });
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
        // Valeurs qui dépendent des enfants.
        match w {
            AnyWidget::Stack(s) => {
                if let Some(i) = num(el, "current")? {
                    s.set_current_index(i as usize);
                }
            }
            AnyWidget::Splitter(s) => {
                if let Some(p) = num(el, "position")? {
                    s.set_position(p as i32);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Applique les attributs (non structurels) d'un élément à son widget :
/// à la construction et au rechargement à chaud.
fn apply_attrs(el: &Element, w: &AnyWidget, actions: &mut HashMap<WidgetId, String>) -> Result<(), StyleError> {
    let c = ctx();
    let id = w.widget_id();
    c.set_style_name(id, el.attr("id"));
    let classes: Vec<&str> = el.attr("class").map(|s| s.split_whitespace().collect()).unwrap_or_default();
    for old in c.style_classes(id) {
        if !classes.contains(&old.as_str()) {
            c.set_style_class(id, &old, false);
        }
    }
    for cl in &classes {
        c.set_style_class(id, cl, true);
    }
    // Propriétés de style en attributs + attribut style : style en ligne.
    let mut inline = String::new();
    for a in &el.attrs {
        if nativeui_core::style::known_property(&a.name) && !a.name.starts_with("--") && !allowed(&el.name).contains(&a.name.as_str()) && !dynamic::custom_attribute(&el.name, &a.name) {
            inline.push_str(&format!("{}: {};\n", a.name, a.value));
        }
    }
    if let Some(s) = el.attr("style") {
        inline.push_str(s);
    }
    let style = if inline.trim().is_empty() {
        None
    } else {
        let a = el.attr_full("style").or(el.attrs.first());
        Some(InlineStyle::parse(&inline).map_err(|e| match a {
            Some(a) => attr_err(a, format!("style : {}", e.message)),
            None => err_at(el, e.message),
        })?)
    };
    c.set_inline_style(id, style);
    if let Some(t) = el.attr("tooltip") {
        w.set_tool_tip(t);
    }
    if let Some(v) = flag(el, "enabled")? {
        w.set_enabled(v);
    }
    let text = text_of(el);
    match w {
        AnyWidget::Label(l) => l.set_text(text.unwrap_or_default()),
        AnyWidget::RichText(l) => l.set_markdown(&text.unwrap_or_default()),
        AnyWidget::Markdown(m) => m.set_markdown(&text.unwrap_or_default()),
        AnyWidget::Badge(b) => b.set_text(text.unwrap_or_default()),
        AnyWidget::Button(b) => {
            b.set_text(text.unwrap_or_default());
            if let Some(i) = icon(el, "icon")? {
                b.set_icon(i);
            }
            if let Some(v) = flag(el, "checked")? {
                b.set_checked(v);
            }
            match el.attr("action") {
                Some(a) => {
                    actions.insert(id, a.to_string());
                }
                None => {
                    actions.remove(&id);
                }
            }
        }
        AnyWidget::LineEdit(e) => {
            if let Some(t) = el.attr("placeholder") {
                e.set_placeholder_text(t);
            }
            if let Some(t) = el.attr("text") {
                e.set_text(t);
            }
        }
        AnyWidget::Switch(s) => s.set_checked(flag(el, "checked")?.unwrap_or(false)),
        AnyWidget::CheckBox(cb) => {
            cb.set_text(&text.unwrap_or_default());
            cb.set_checked(flag(el, "checked")?.unwrap_or(false));
        }
        AnyWidget::Progress(p) => {
            p.set_range(num(el, "min")?.unwrap_or(0.0), num(el, "max")?.unwrap_or(1.0));
            if let Some(v) = num(el, "value")? {
                p.set_value(v);
            }
        }
        AnyWidget::Slider(s) => {
            s.set_range(num(el, "min")?.unwrap_or(0.0), num(el, "max")?.unwrap_or(100.0), num(el, "step")?.unwrap_or(1.0));
            if let Some(v) = num(el, "value")? {
                s.set_value(v);
            }
        }
        AnyWidget::Number(s) => {
            s.set_range(num(el, "min")?.unwrap_or(0.0), num(el, "max")?.unwrap_or(100.0), num(el, "step")?.unwrap_or(1.0));
            if let Some(v) = num(el, "value")? {
                s.set_value(v);
            }
            if let Some(d) = num(el, "digits")? {
                s.set_digits(d as u32);
            }
        }
        AnyWidget::Icon(i) => {
            if let Some(ic) = icon(el, "icon")? {
                i.set_icon(ic);
            }
            if let Some(s) = num(el, "size")? {
                i.set_size(s as i32);
            }
        }
        AnyWidget::TextEdit(t) => {
            if let Some(s) = el.attr("text") {
                t.set_plain_text(s);
            }
        }
        AnyWidget::Combo(cb) => {
            if let Some(i) = num(el, "selected")? {
                cb.set_current_index(Some(i as usize));
            }
        }
        AnyWidget::Segmented(cb) => {
            if let Some(i) = num(el, "selected")? {
                cb.set_current_index(Some(i as usize));
            }
        }
        AnyWidget::Splitter(s) => {
            match el.attr("keep") {
                None => {}
                Some("start") => s.set_keep(SplitPane::Start),
                Some("end") => s.set_keep(SplitPane::End),
                Some(_) => return Err(err_at(el, "keep : start ou end")),
            }
        }
        AnyWidget::Expander(e) => {
            e.set_title(el.attr("title").unwrap_or(""));
            if let Some(s) = el.attr("subtitle") {
                e.set_subtitle(s);
            }
            if let Some(v) = flag(el, "expanded")? {
                e.set_expanded(v);
            }
        }
        AnyWidget::InfoBar(b) => {
            b.set_title(el.attr("title").unwrap_or(""));
            b.set_text(&text.unwrap_or_default());
            if let Some(v) = flag(el, "closable")? {
                b.set_closable(v);
            }
        }
        AnyWidget::Spinner(s) => s.set_active(flag(el, "active")?.unwrap_or(true)),
        AnyWidget::Flow(f) => {
            if let Some(px) = num(el, "item-width")? {
                f.set_item_width(px as i32);
            }
        }
        AnyWidget::Spacer(s) => {
            if let Some(px) = num(el, "size")? {
                let px = px as i32;
                c.set(s.id, Prop::MinSize { width: px, height: px });
                c.set(s.id, Prop::HExpand(false));
                c.set(s.id, Prop::VExpand(false));
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
