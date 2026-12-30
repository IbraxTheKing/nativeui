//! D'une vue lue par [`crate::document`] aux widgets de Core.
//!
//! Mêmes créations et mêmes propriétés que `nativeui::markup`, que cette crate
//! ne peut pas appeler sans embarquer un toolkit. `tests/apercu.rs` compare
//! les deux sur chaque composant du registre. Une valeur illisible, déjà
//! soulignée par la vérification, est ignorée : le reste de la vue se dessine.

use std::collections::HashMap;

use nativeui_core::{Context, InlineStyle, Material};
use nativeui_platform::{Margins, Orientation, Prop, SplitPane, StandardIcon, TabItem, TextStyle, Tone, WidgetId, WidgetKind as K};

use crate::document::Node;
use crate::registry::Registry;

/// Ce que l'aperçu ne peut pas construire : le contenu vient du code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hole {
    /// `<Slot>`.
    Slot,
    /// Composant d'un module ou de l'application.
    Module,
    /// `Canvas`, `Image`, `List`, `Tree` : vides sans le code.
    Content,
}

/// D'où vient un widget.
#[derive(Clone, Debug)]
pub struct Origin {
    /// Chemin de l'élément dans la vue.
    pub path: Vec<usize>,
    /// Nom de l'élément.
    pub name: String,
    pub hole: Option<Hole>,
}

/// Vue construite.
pub struct Built {
    pub root: WidgetId,
    pub origins: HashMap<WidgetId, Origin>,
}

/// Construit le contenu de la vue. `None` : une `<Window>` vide.
pub fn build(doc: &Node, registry: &Registry, c: &Context) -> Option<Built> {
    let mut b = Builder { c, registry, origins: HashMap::new() };
    let root = if doc.name == "Window" { b.element(doc.children.first()?, vec![0]) } else { b.element(doc, Vec::new()) };
    Some(Built { root, origins: b.origins })
}

pub fn text_of(n: &Node) -> String {
    n.attr("text").unwrap_or(&n.text).to_string()
}

pub fn number(n: &Node, name: &str) -> Option<f64> {
    n.attr(name)?.trim().parse().ok()
}

pub fn flag(n: &Node, name: &str) -> Option<bool> {
    match n.attr(name)?.trim() {
        "true" | "yes" | "on" => Some(true),
        "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn icon(n: &Node, name: &str) -> Option<StandardIcon> {
    StandardIcon::from_name(n.attr(name)?.trim())
}

/// Bornes et pas d'un curseur ou d'un champ numérique.
pub fn range(n: &Node) -> (f64, f64, f64) {
    (number(n, "min").unwrap_or(0.0), number(n, "max").unwrap_or(100.0), number(n, "step").unwrap_or(1.0))
}

/// Choix d'une `ComboBox` ou d'un `Segmented`.
pub fn items(n: &Node) -> Vec<String> {
    let listed = n.attr("items").into_iter().flat_map(|s| s.split(';').map(|x| x.trim().to_string()));
    listed.chain(n.children.iter().filter(|c| c.name == "Item").map(text_of)).collect()
}

struct Builder<'a> {
    c: &'a Context,
    registry: &'a Registry,
    origins: HashMap<WidgetId, Origin>,
}

fn kind_of(n: &Node) -> Option<K> {
    Some(match n.name.as_str() {
        "VBox" | "Slot" => K::Box(Orientation::Vertical),
        "HBox" => K::Box(Orientation::Horizontal),
        "Grid" => K::Grid,
        "Flow" => K::Flow,
        "Overlay" => K::Overlay,
        "Card" => K::Card,
        "ScrollArea" => K::ScrollArea,
        "Stack" => K::Stack,
        "Splitter" | "HSplitter" | "VSplitter" => {
            let vertical = n.name == "VSplitter" || n.name == "Splitter" && n.attr("orientation") == Some("vertical");
            K::Splitter(if vertical { Orientation::Vertical } else { Orientation::Horizontal })
        }
        "Tabs" => K::TabView,
        "Expander" => K::Expander,
        "Label" => K::Label,
        "RichText" | "Markdown" => K::RichText,
        "Badge" => K::Badge,
        "Button" => K::Button,
        "LineEdit" => K::LineEdit,
        "PasswordField" => K::PasswordField,
        "SearchField" => K::SearchField,
        "Switch" => K::Switch,
        "CheckBox" => K::CheckBox,
        "ProgressBar" => K::ProgressBar,
        "Slider" => K::Slider,
        "NumberField" => K::NumberField,
        "Icon" => K::Icon,
        "TextEdit" => K::TextEdit,
        "Image" => K::Image,
        "ComboBox" => K::ComboBox,
        "Segmented" => K::Segmented,
        "List" => K::ItemList,
        "Tree" => K::Tree,
        "DatePicker" => K::DatePicker,
        "Canvas" => K::Canvas,
        "Separator" => K::Separator,
        "InfoBar" => K::InfoBar,
        "Spinner" => K::Spinner,
        "Spacer" => K::Spacer,
        _ => return None,
    })
}

impl Builder<'_> {
    fn element(&mut self, n: &Node, path: Vec<usize>) -> WidgetId {
        let c = self.c;
        let kind = kind_of(n);
        let id = c.create(kind.unwrap_or(K::Native));
        let hole = match n.name.as_str() {
            "Slot" => Some(Hole::Slot),
            "Canvas" | "Image" | "List" | "Tree" => Some(Hole::Content),
            _ if kind.is_none() => Some(Hole::Module),
            _ => None,
        };
        self.origins.insert(id, Origin { path: path.clone(), name: n.name.clone(), hole });
        self.defaults(n, id);
        // Les valeurs par défaut restent modifiables par les feuilles.
        c.unpin(id);
        self.common(n, id);
        self.own(n, id);
        if kind.is_some() {
            self.children(n, id, &path);
        }
        id
    }

    /// Réglages des constructeurs de `nativeui`.
    fn defaults(&self, n: &Node, id: WidgetId) {
        let c = self.c;
        match n.name.as_str() {
            "Card" => {
                c.set(id, Prop::Padding(Margins::all(16)));
                if flag(n, "glass") == Some(true) {
                    c.set_material(id, &Material::Glass);
                }
            }
            "Expander" => c.set(id, Prop::Expanded(true)),
            "Badge" | "InfoBar" => c.set(id, Prop::Tone(Tone::Neutral)),
            "TextEdit" if flag(n, "code") == Some(true) => c.set(id, Prop::TextStyle(TextStyle::Monospace)),
            _ => {}
        }
    }

    /// Nom, classes, style en ligne, aide et état.
    fn common(&self, n: &Node, id: WidgetId) {
        let c = self.c;
        c.set_style_name(id, n.attr("id"));
        let classes = n.attr("class").unwrap_or_default().split_whitespace();
        // Markdown est une colonne qui porte cette classe.
        for class in classes.chain((n.name == "Markdown").then_some("markdown")) {
            c.set_style_class(id, class, true);
        }
        let own = self.registry.get(&n.name);
        let is_style = |name: &str| self.registry.style_property(name).is_some() && !own.is_some_and(|x| x.property(name).is_some());
        let mut inline: Vec<String> = n.attrs.iter().filter(|a| is_style(&a.name)).map(|a| format!("{}: {};", a.name, a.value)).collect();
        inline.extend(n.attr("style").map(String::from));
        // Une déclaration fausse ne retire pas les autres.
        let style = InlineStyle::parse(&inline.join("\n")).unwrap_or_else(|_| {
            let good: Vec<String> = inline.into_iter().filter(|d| InlineStyle::parse(d).is_ok()).collect();
            InlineStyle::parse(&good.join("\n")).unwrap_or_default()
        });
        c.set_inline_style(id, Some(style));
        if let Some(t) = n.attr("tooltip") {
            c.set(id, Prop::Tooltip(t.into()));
        }
        if let Some(v) = flag(n, "enabled") {
            c.set(id, Prop::Enabled(v));
        }
    }

    fn own(&self, n: &Node, id: WidgetId) {
        let c = self.c;
        let text = |p: fn(String) -> Prop| c.set(id, p(text_of(n)));
        let title = || c.set(id, Prop::Title(n.attr("title").unwrap_or_default().into()));
        match n.name.as_str() {
            "Label" | "Badge" | "RichText" | "Markdown" => text(Prop::Text),
            "Button" => {
                text(Prop::Text);
                if let Some(i) = icon(n, "icon") {
                    c.set(id, Prop::Icon(i));
                }
                if let Some(v) = flag(n, "checked") {
                    c.set(id, Prop::Checked(v));
                }
            }
            "LineEdit" | "PasswordField" | "SearchField" => {
                for (name, p) in [("placeholder", Prop::Placeholder as fn(String) -> Prop), ("text", Prop::Text)] {
                    if let Some(t) = n.attr(name) {
                        c.set(id, p(t.into()));
                    }
                }
            }
            "TextEdit" => {
                if let Some(t) = n.attr("text") {
                    c.set(id, Prop::Text(t.into()));
                }
            }
            "Switch" => c.set(id, Prop::Checked(flag(n, "checked").unwrap_or(false))),
            "CheckBox" => {
                text(Prop::Text);
                c.set(id, Prop::Checked(flag(n, "checked").unwrap_or(false)));
            }
            "ProgressBar" => {
                let (min, max) = (number(n, "min").unwrap_or(0.0), number(n, "max").unwrap_or(1.0));
                if let Some(v) = number(n, "value") {
                    c.set(id, Prop::Value(if max > min { ((v - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 }));
                }
            }
            "Slider" | "NumberField" => {
                let (min, max, step) = range(n);
                c.set(id, Prop::Range { min, max, step });
                c.set(id, Prop::Value(number(n, "value").unwrap_or(min)));
                if let Some(d) = number(n, "digits") {
                    c.set(id, Prop::Digits(d as u32));
                }
            }
            "Icon" => {
                c.set(id, Prop::Icon(icon(n, "icon").unwrap_or(StandardIcon::Info)));
                if let Some(s) = number(n, "size") {
                    c.set(id, Prop::IconSize(s as i32));
                }
            }
            "ComboBox" | "Segmented" => {
                c.set(id, Prop::Items(items(n)));
                if let Some(i) = number(n, "selected") {
                    c.set(id, Prop::SelectedIndex(Some(i as usize)));
                }
            }
            "Splitter" | "HSplitter" | "VSplitter" => match n.attr("keep") {
                Some("start") => c.set(id, Prop::SplitKeep(SplitPane::Start)),
                Some("end") => c.set(id, Prop::SplitKeep(SplitPane::End)),
                _ => {}
            },
            "Expander" => {
                title();
                if let Some(s) = n.attr("subtitle") {
                    c.set(id, Prop::Subtitle(s.into()));
                }
                if let Some(v) = flag(n, "expanded") {
                    c.set(id, Prop::Expanded(v));
                }
            }
            "InfoBar" => {
                title();
                text(Prop::Text);
                if let Some(v) = flag(n, "closable") {
                    c.set(id, Prop::Closable(v));
                }
            }
            "Spinner" => {
                let on = flag(n, "active").unwrap_or(true);
                c.set(id, Prop::Checked(on));
                c.set(id, Prop::Visible(on));
            }
            "Flow" => {
                if let Some(px) = number(n, "item-width") {
                    c.set(id, Prop::MinSize { width: px as i32, height: -1 });
                }
            }
            "Spacer" => {
                if let Some(px) = number(n, "size") {
                    c.set(id, Prop::MinSize { width: px as i32, height: px as i32 });
                    c.set(id, Prop::HExpand(false));
                    c.set(id, Prop::VExpand(false));
                }
            }
            _ => {}
        }
    }

    fn children(&mut self, n: &Node, id: WidgetId, path: &[usize]) {
        let at = |i: usize| [path, &[i]].concat();
        let c = self.c;
        match n.name.as_str() {
            "Tabs" => {
                let mut tabs = Vec::new();
                for (i, t) in n.children.iter().enumerate().filter(|(_, t)| t.name == "Tab") {
                    // Un onglet encore vide garde sa place.
                    let page = match t.children.first() {
                        Some(p) => self.element(p, [at(i), vec![0]].concat()),
                        None => c.create(K::Box(Orientation::Vertical)),
                    };
                    c.append(id, page);
                    tabs.push(TabItem {
                        title: t.attr("title").unwrap_or_default().into(),
                        icon: icon(t, "icon"),
                        closable: flag(t, "closable").unwrap_or(false),
                        modified: flag(t, "modified").unwrap_or(false),
                        ..Default::default()
                    });
                }
                let some = !tabs.is_empty();
                c.set(id, Prop::Tabs(tabs));
                if some {
                    c.set(id, Prop::CurrentPage(0));
                }
            }
            "VBox" | "HBox" | "Grid" | "Flow" | "Overlay" | "Card" | "ScrollArea" | "Stack" | "Splitter" | "HSplitter" | "VSplitter" | "Expander" => {
                for (i, k) in n.children.iter().enumerate() {
                    let child = self.element(k, at(i));
                    if n.name == "Grid" {
                        let cell = |a: &str, d: i32| number(k, a).map_or(d, |v| v as i32);
                        c.set(child, Prop::GridCell { row: cell("row", 0), column: cell("column", 0), row_span: cell("row-span", 1), column_span: cell("column-span", 1) });
                    }
                    c.append(id, child);
                }
                if let Some(i) = number(n, "current").filter(|_| n.name == "Stack") {
                    c.set(id, Prop::CurrentPage(i as usize));
                }
                if let Some(p) = number(n, "position").filter(|_| n.name.ends_with("Splitter")) {
                    c.set(id, Prop::SplitPosition(p as i32));
                }
            }
            _ => {}
        }
    }
}
