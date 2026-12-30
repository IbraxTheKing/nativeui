//! Ce qui relie une vue à l'application, quel que soit son langage :
//! évènements (`on:click="…"`), liaisons (`bind:text="…"`) et éléments
//! apportés par un module.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use nativeui_core::{Connection, Property, Signal, StyleError};
use nativeui_platform::WidgetId;

use super::{attr_err, err_at, AnyWidget, Attr, Element};
use crate::widget::{ctx, impl_widget, Widget, WidgetExt};

// ── Ce que chaque élément accepte ───────────────────────────────────────

/// Nature d'une valeur liée ou transmise par un évènement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValueKind {
    /// Texte (`String`).
    Text,
    /// Vrai ou faux (`bool`).
    Bool,
    /// Nombre (`f64`).
    Number,
    /// Position dans une liste (`Option<usize>`).
    Index,
}

/// Éléments fournis par NativeUI, dans l'ordre de la documentation.
const ELEMENTS: &[&str] = &[
    "Window", "VBox", "HBox", "Grid", "Flow", "Overlay", "Card", "ScrollArea", "Stack", "Splitter", "HSplitter", "VSplitter", "Tabs",
    "Tab", "Expander", "Label", "Badge", "RichText", "Markdown", "Button", "LineEdit", "PasswordField", "SearchField", "Switch",
    "CheckBox", "ProgressBar", "Slider", "NumberField", "Icon", "TextEdit", "ComboBox", "Segmented", "Item", "List", "Tree",
    "DatePicker", "Image", "Canvas", "Separator", "InfoBar", "Spinner", "Spacer", "Slot",
];

/// Ce qu'un élément accepte, en plus des attributs communs et des propriétés
/// de style. Sert aux outils (registre des composants, éditeurs).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ElementInfo {
    /// Nom de la balise.
    pub name: String,
    /// Attributs propres.
    pub attributes: Vec<String>,
    /// Évènements (`on:…`).
    pub events: Vec<&'static str>,
    /// Attributs liables (`bind:…`) et leur nature.
    pub bindings: Vec<(&'static str, ValueKind)>,
    /// Élément apporté par [`register_element`].
    pub custom: bool,
}

/// Éléments utilisables dans une vue : ceux de NativeUI, puis ceux des modules.
pub fn elements() -> Vec<ElementInfo> {
    let own = ELEMENTS.iter().map(|n| ElementInfo {
        name: n.to_string(),
        attributes: super::attributes(n).iter().map(|a| a.to_string()).collect(),
        events: events(n).to_vec(),
        bindings: bindings(n),
        custom: false,
    });
    let custom = CUSTOM.with(|c| {
        let mut v: Vec<_> = c
            .borrow()
            .iter()
            .map(|(name, d)| ElementInfo {
                name: name.clone(),
                attributes: d.attributes.clone(),
                events: Vec::new(),
                bindings: bindings(name),
                custom: true,
            })
            .collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    });
    own.chain(custom).collect()
}

/// Évènements d'un élément.
pub(super) fn events(name: &str) -> &'static [&'static str] {
    match name {
        "Button" => &["click"],
        "LineEdit" | "PasswordField" | "SearchField" => &["change", "submit"],
        "TextEdit" | "Switch" | "CheckBox" | "Slider" | "NumberField" | "ComboBox" | "Segmented" | "List" | "DatePicker" | "Expander" | "Tabs" => {
            &["change"]
        }
        "InfoBar" => &["close"],
        _ => &[],
    }
}

/// Attributs liables d'un élément.
fn bindings(name: &str) -> Vec<(&'static str, ValueKind)> {
    use ValueKind::*;
    let mut v: Vec<(&'static str, ValueKind)> = match name {
        "Tab" | "Item" => return Vec::new(),
        "Window" => return vec![("title", Text)],
        "Label" | "Badge" | "RichText" | "Markdown" | "Button" | "LineEdit" | "PasswordField" | "SearchField" | "TextEdit" => {
            vec![("text", Text)]
        }
        "CheckBox" => vec![("text", Text), ("checked", Bool)],
        "Switch" => vec![("checked", Bool)],
        "Slider" | "NumberField" | "ProgressBar" => vec![("value", Number)],
        "ComboBox" | "Segmented" => vec![("selected", Index)],
        "Expander" => vec![("title", Text), ("expanded", Bool)],
        "InfoBar" => vec![("title", Text), ("text", Text)],
        "Spinner" => vec![("active", Bool)],
        _ => Vec::new(),
    };
    v.push(("visible", Bool));
    v.push(("enabled", Bool));
    v
}

/// `design:…` ne concerne que les outils ; `on:…` et `bind:…` doivent
/// exister pour cet élément. `None` : attribut ordinaire.
pub(super) fn check_attribute(el: &Element, a: &Attr) -> Option<Result<(), StyleError>> {
    let (space, name) = a.name.split_once(':')?;
    let known: Vec<&str> = match space {
        "design" => return Some(Ok(())),
        "on" => events(&el.name).to_vec(),
        "bind" => bindings(&el.name).into_iter().map(|(n, _)| n).collect(),
        _ => return Some(Err(attr_err(a, format!("préfixe « {space}: » inconnu (on:, bind: ou design:)")))),
    };
    if !known.contains(&name) {
        let has = if known.is_empty() { "aucun".into() } else { known.join(", ") };
        return Some(Err(attr_err(a, format!("« {} » impossible sur <{}> ({has})", a.name, el.name))));
    }
    if a.value.trim().is_empty() {
        return Some(Err(attr_err(a, format!("{} : nom attendu", a.name))));
    }
    Some(Ok(()))
}

// ── Évènements ──────────────────────────────────────────────────────────

/// Valeur transmise avec un évènement.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum EventValue {
    /// Rien à transmettre (clic).
    None,
    /// Texte saisi ; date `AAAA-MM-JJ`, vide si elle est effacée.
    Text(String),
    /// Coché, déplié.
    Bool(bool),
    /// Valeur d'un curseur ou d'un champ numérique.
    Number(f64),
    /// Choix courant.
    Index(Option<usize>),
}

/// Évènement déclaré dans une vue (`<Button on:click="save"/>`).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ViewEvent {
    /// Nom écrit dans la vue (`save`).
    pub handler: String,
    /// `click`, `change`, `submit` ou `close`.
    pub event: &'static str,
    /// `id` de l'élément, vide s'il n'en a pas.
    pub element: String,
    /// Valeur choisie par l'utilisateur.
    pub value: EventValue,
}

/// Évènements d'une vue : ce qui est écrit, et ce qui est déjà branché.
#[derive(Default)]
pub(super) struct Events {
    /// (widget, évènement) → (nom, id de l'élément).
    handlers: RefCell<HashMap<(WidgetId, &'static str), (String, String)>>,
    wired: RefCell<Vec<(WidgetId, &'static str)>>,
    pub signal: Signal<ViewEvent>,
}

impl Events {
    /// Relit les `on:…` d'un élément, à la construction et au rechargement.
    pub fn apply(self: &Rc<Self>, el: &Element, w: &AnyWidget) {
        let id = w.widget_id();
        for event in events(&el.name).iter().copied() {
            let handler = el.attrs.iter().find(|a| a.name.strip_prefix("on:") == Some(event));
            match handler {
                None => {
                    self.handlers.borrow_mut().remove(&(id, event));
                }
                Some(a) => {
                    let named = (a.value.trim().to_string(), el.attr("id").unwrap_or("").to_string());
                    self.handlers.borrow_mut().insert((id, event), named);
                    if !self.wired.borrow().contains(&(id, event)) {
                        self.wired.borrow_mut().push((id, event));
                        self.wire(w, event);
                    }
                }
            }
        }
    }

    fn wire(self: &Rc<Self>, w: &AnyWidget, event: &'static str) {
        let id = w.widget_id();
        // La vue possède le signal : le widget ne la retient pas.
        let events = Rc::downgrade(self);
        let fire = move |value: EventValue| {
            let Some(e) = events.upgrade() else { return };
            let named = e.handlers.borrow().get(&(id, event)).cloned();
            if let Some((handler, element)) = named {
                e.signal.emit(&ViewEvent { handler, event, element, value });
            }
        };
        let conn: Connection = match (w, event) {
            (AnyWidget::Button(b), _) => b.clicked().connect(move |_| fire(EventValue::None)),
            (AnyWidget::LineEdit(e), "submit") => {
                let edit = e.clone();
                e.return_pressed().connect(move |_| fire(EventValue::Text(edit.text())))
            }
            (AnyWidget::LineEdit(e), _) => e.text_changed().connect(move |t| fire(EventValue::Text(t.clone()))),
            (AnyWidget::TextEdit(e), _) => e.text_changed().connect(move |t| fire(EventValue::Text(t.clone()))),
            (AnyWidget::Switch(s), _) => s.toggled().connect(move |v| fire(EventValue::Bool(*v))),
            (AnyWidget::CheckBox(s), _) => s.toggled().connect(move |v| fire(EventValue::Bool(*v))),
            (AnyWidget::Expander(s), _) => s.toggled().connect(move |v| fire(EventValue::Bool(*v))),
            (AnyWidget::Slider(s), _) => s.value_changed().connect(move |v| fire(EventValue::Number(*v))),
            (AnyWidget::Number(s), _) => s.value_changed().connect(move |v| fire(EventValue::Number(*v))),
            (AnyWidget::Combo(s), _) => s.current_index_changed().connect(move |v| fire(EventValue::Index(*v))),
            (AnyWidget::Segmented(s), _) => s.current_index_changed().connect(move |v| fire(EventValue::Index(*v))),
            (AnyWidget::List(s), _) => s.current_row_changed().connect(move |v| fire(EventValue::Index(*v))),
            (AnyWidget::Tabs(s), _) => s.current_changed().connect(move |v| fire(EventValue::Index(*v))),
            (AnyWidget::Date(d), _) => d.date_changed().connect(move |v| {
                let text = v.map(|(y, m, d)| format!("{y:04}-{m:02}-{d:02}")).unwrap_or_default();
                fire(EventValue::Text(text))
            }),
            (AnyWidget::InfoBar(b), _) => b.closed().connect(move |_| fire(EventValue::None)),
            _ => return,
        };
        ctx().own(id, conn);
    }
}

// ── Liaisons ────────────────────────────────────────────────────────────

/// Liaison écrite dans une vue (`<Label bind:text="user.name"/>`).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Binding {
    /// Nom de la donnée (`user.name`), choisi par l'application.
    pub path: String,
    /// Balise de l'élément.
    pub element: String,
    /// Son `id`, vide s'il n'en a pas.
    pub id: String,
    /// Attribut lié.
    pub attribute: String,
    /// Nature attendue.
    pub kind: ValueKind,
}

/// Liaisons `bind:…` d'un élément.
pub(super) fn bindings_of(el: &Element) -> Vec<Binding> {
    let known = bindings(&el.name);
    el.attrs
        .iter()
        .filter_map(|a| {
            let (attribute, kind) = *known.iter().find(|(n, _)| Some(*n) == a.name.strip_prefix("bind:"))?;
            Some(Binding {
                path: a.value.trim().into(),
                element: el.name.clone(),
                id: el.attr("id").unwrap_or("").into(),
                attribute: attribute.into(),
                kind,
            })
        })
        .collect()
}

/// Pourquoi [`View::bind`](super::View::bind) a refusé une propriété.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum BindError {
    /// Aucun `bind:…` de la vue ne porte ce nom.
    UnknownPath(String),
    /// La propriété n'est pas de la nature attendue par cette liaison.
    WrongKind {
        /// Liaison concernée.
        binding: Binding,
        /// Nature de la propriété donnée.
        given: ValueKind,
    },
}

impl std::fmt::Display for BindError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            BindError::UnknownPath(p) => write!(f, "aucune liaison « {p} » dans la vue"),
            BindError::WrongKind { binding: b, given } => {
                write!(f, "« {} » : bind:{} de <{}> attend {:?}, pas {given:?}", b.path, b.attribute, b.element, b.kind)
            }
        }
    }
}

impl std::error::Error for BindError {}

mod sealed {
    pub trait Sealed {}
    impl Sealed for String {}
    impl Sealed for bool {}
    impl Sealed for f64 {}
    impl Sealed for Option<usize> {}
}

/// Types qu'une vue sait lier : `String`, `bool`, `f64`, `Option<usize>`.
pub trait Bindable: sealed::Sealed + Clone + PartialEq + 'static {
    /// Nature correspondante.
    const KIND: ValueKind;
    #[doc(hidden)]
    fn attach(w: &AnyWidget, attribute: &str, p: &Property<Self>) -> Option<Refresh>;
}

/// Remet la valeur liée, après un rechargement de la vue.
#[doc(hidden)]
pub type Refresh = Rc<dyn Fn()>;

/// De la propriété vers le widget. Une valeur déjà affichée n'est pas
/// renvoyée : le curseur d'un champ de texte y sauterait.
fn show<T: Clone + PartialEq + 'static>(id: WidgetId, p: &Property<T>, get: impl Fn() -> Option<T> + 'static, set: impl Fn(T) + 'static) -> Refresh {
    let update = Rc::new(move |v: &T| {
        if get().as_ref() != Some(v) {
            set(v.clone());
        }
    });
    let u = update.clone();
    ctx().own(id, p.observe(move |v| u(v)));
    let p = p.clone();
    Rc::new(move || update(&p.get()))
}

/// Dans les deux sens.
fn link<T: Clone + PartialEq + 'static>(
    id: WidgetId,
    p: &Property<T>,
    get: impl Fn() -> T + 'static,
    set: impl Fn(T) + 'static,
    changed: &Signal<T>,
) -> Refresh {
    let refresh = show(id, p, move || Some(get()), set);
    let p = p.clone();
    ctx().own(id, changed.connect(move |v| p.set(v.clone())));
    refresh
}

macro_rules! two_way {
    ($w:ident, $p:ident, $get:ident, $set:expr, $changed:ident) => {{
        let (r, s) = ($w.clone(), $w.clone());
        link($w.widget_id(), $p, move || r.$get(), move |v| $set(&s, v), $w.$changed())
    }};
}

impl Bindable for String {
    const KIND: ValueKind = ValueKind::Text;
    fn attach(w: &AnyWidget, attribute: &str, p: &Property<String>) -> Option<Refresh> {
        match (w, attribute) {
            (AnyWidget::LineEdit(e), _) => return Some(two_way!(e, p, text, |e: &crate::LineEdit, v: String| e.set_text(v), text_changed)),
            (AnyWidget::TextEdit(e), _) => {
                return Some(two_way!(e, p, to_plain_text, |e: &crate::TextEdit, v: String| e.set_plain_text(v), text_changed))
            }
            _ => {}
        }
        let (w2, title) = (w.clone(), attribute == "title");
        Some(show(w.widget_id(), p, || None, move |v: String| match &w2 {
            AnyWidget::Label(l) => l.set_text(v),
            AnyWidget::Badge(l) => l.set_text(v),
            AnyWidget::RichText(l) => l.set_markdown(&v),
            AnyWidget::Markdown(l) => l.set_markdown(&v),
            AnyWidget::Button(l) => l.set_text(v),
            AnyWidget::CheckBox(l) => l.set_text(&v),
            AnyWidget::Expander(l) => l.set_title(&v),
            AnyWidget::InfoBar(l) if title => l.set_title(&v),
            AnyWidget::InfoBar(l) => l.set_text(&v),
            _ => {}
        }))
    }
}

impl Bindable for bool {
    const KIND: ValueKind = ValueKind::Bool;
    fn attach(w: &AnyWidget, attribute: &str, p: &Property<bool>) -> Option<Refresh> {
        let any = w.clone();
        Some(match (w, attribute) {
            (_, "visible") => show(w.widget_id(), p, || None, move |v| any.set_visible(v)),
            (_, "enabled") => show(w.widget_id(), p, || None, move |v| any.set_enabled(v)),
            (AnyWidget::Switch(s), _) => two_way!(s, p, is_checked, |s: &crate::Switch, v| s.set_checked(v), toggled),
            (AnyWidget::CheckBox(s), _) => two_way!(s, p, is_checked, |s: &crate::CheckBox, v| s.set_checked(v), toggled),
            (AnyWidget::Expander(s), _) => two_way!(s, p, is_expanded, |s: &crate::Expander, v| s.set_expanded(v), toggled),
            (AnyWidget::Spinner(s), _) => {
                let s = s.clone();
                show(w.widget_id(), p, || None, move |v| s.set_active(v))
            }
            _ => return None,
        })
    }
}

impl Bindable for f64 {
    const KIND: ValueKind = ValueKind::Number;
    fn attach(w: &AnyWidget, _: &str, p: &Property<f64>) -> Option<Refresh> {
        Some(match w {
            AnyWidget::Slider(s) => two_way!(s, p, value, |s: &crate::Slider, v| s.set_value(v), value_changed),
            AnyWidget::Number(s) => two_way!(s, p, value, |s: &crate::NumberField, v| s.set_value(v), value_changed),
            AnyWidget::Progress(s) => {
                let s = s.clone();
                show(w.widget_id(), p, || None, move |v| s.set_value(v))
            }
            _ => return None,
        })
    }
}

impl Bindable for Option<usize> {
    const KIND: ValueKind = ValueKind::Index;
    fn attach(w: &AnyWidget, _: &str, p: &Property<Option<usize>>) -> Option<Refresh> {
        Some(match w {
            AnyWidget::Combo(s) => two_way!(s, p, current_index, |s: &crate::ComboBox, v| s.set_current_index(v), current_index_changed),
            AnyWidget::Segmented(s) => {
                two_way!(s, p, current_index, |s: &crate::SegmentedControl, v| s.set_current_index(v), current_index_changed)
            }
            _ => return None,
        })
    }
}

// ── Éléments des modules ────────────────────────────────────────────────

type Factory = Rc<dyn Fn(&Element) -> Result<CustomWidget, String>>;

struct Definition {
    attributes: Vec<String>,
    build: Factory,
}

thread_local! {
    static CUSTOM: RefCell<HashMap<String, Definition>> = RefCell::default();
}

/// Widget construit par un élément de [`register_element`].
#[derive(Clone)]
pub struct CustomWidget {
    id: WidgetId,
    value: Rc<dyn Any>,
}

impl_widget!(CustomWidget);

impl CustomWidget {
    /// Le widget, avec son type : `custom.get::<Rating>()`.
    pub fn get<T: Clone + 'static>(&self) -> Option<T> {
        self.value.downcast_ref::<T>().cloned()
    }
}

/// Ajoute un élément aux vues `.nuiv`, pour un composant à soi ou celui d'un
/// module. À appeler avant de construire les vues, sur le thread de
/// l'interface ; un second appel avec le même nom remplace le premier.
///
/// `attributes` : attributs acceptés en plus des attributs communs (`id`,
/// `class`, `tooltip`, `enabled`, propriétés de style). `build` lit ceux de
/// l'élément et rend le widget, ou la raison d'un refus.
///
/// ```no_run
/// use nativeui::prelude::*;
/// use nativeui::markup::register_element;
///
/// register_element("Rating", &["max"], |el| {
///     let max: usize = el.attr("max").unwrap_or("5").parse().map_err(|_| "max : nombre attendu")?;
///     Ok(Label::new(&"★".repeat(max)))
/// });
/// let view = View::parse(r#"<VBox><Rating id="note" max="3"/></VBox>"#).unwrap();
/// let note: Label = view.custom("note").unwrap();
/// ```
///
/// # Panics
///
/// Si le nom est celui d'un élément de NativeUI ou ne commence pas par une
/// majuscule.
pub fn register_element<W: Widget + Clone + 'static>(name: &str, attributes: &[&str], build: impl Fn(&Element) -> Result<W, String> + 'static) {
    assert!(!ELEMENTS.contains(&name), "<{name}> existe déjà dans NativeUI");
    assert!(name.starts_with(|c: char| c.is_ascii_uppercase()), "« {name} » : un élément commence par une majuscule");
    let build: Factory = Rc::new(move |el| {
        let w = build(el)?;
        Ok(CustomWidget { id: w.widget_id(), value: Rc::new(w) })
    });
    let attributes = attributes.iter().map(|a| a.to_string()).collect();
    CUSTOM.with(|c| c.borrow_mut().insert(name.to_string(), Definition { attributes, build }));
}

pub(super) fn is_custom(name: &str) -> bool {
    CUSTOM.with(|c| c.borrow().contains_key(name))
}

pub(super) fn custom_attribute(element: &str, attribute: &str) -> bool {
    CUSTOM.with(|c| c.borrow().get(element).is_some_and(|d| d.attributes.iter().any(|a| a == attribute)))
}

pub(super) fn build_custom(el: &Element) -> Result<AnyWidget, StyleError> {
    // La fabrique peut construire une vue qui contient d'autres éléments.
    let build = CUSTOM.with(|c| c.borrow().get(&el.name).map(|d| d.build.clone()));
    let build = build.ok_or_else(|| err_at(el, format!("élément <{}> inconnu", el.name)))?;
    build(el).map(AnyWidget::Custom).map_err(|m| err_at(el, m))
}

/// Attributs d'un élément qu'un rechargement ne sait pas changer sur place :
/// ceux d'un élément de module, et les liaisons.
pub(super) fn fixed_attributes(el: &Element) -> Vec<(String, String)> {
    el.attrs
        .iter()
        .filter(|a| a.name.starts_with("bind:") || custom_attribute(&el.name, &a.name))
        .map(|a| (a.name.clone(), a.value.clone()))
        .collect()
}
