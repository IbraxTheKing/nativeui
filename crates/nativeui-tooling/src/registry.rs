//! Registre des composants : ce que chaque élément d'une vue accepte.
//!
//! Les composants de NativeUI sont décrits par `components.json`. Un module,
//! ou une application pour ses propres composants, fournit un fichier du même
//! format, déclaré dans son `Cargo.toml` :
//!
//! ```toml
//! [package.metadata.nativeui]
//! components = "nativeui-components.json"
//! ```

use std::collections::HashMap;

use nativeui_platform::StandardIcon;
use serde_json::{json, Map, Value};

/// Version du format des fichiers de composants.
pub const FORMAT_VERSION: u64 = 1;

/// Nom du module des composants de NativeUI.
pub const BUILTIN: &str = "nativeui";

/// Enfants acceptés.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Children {
    /// Aucun.
    None,
    /// Un au plus.
    One,
    /// Exactement deux (séparateur).
    Two,
    /// Autant que voulu.
    Many,
    /// Des `<Tab>`.
    Tabs,
    /// Des `<Item>`.
    Items,
}

/// Nature d'une valeur d'attribut.
#[derive(Clone, Debug, PartialEq)]
pub enum ValueType {
    /// Texte libre.
    Text,
    /// `true` ou `false`.
    Bool,
    /// Nombre entier.
    Integer,
    /// Nombre.
    Number,
    /// Un mot parmi ceux-ci.
    Enum(Vec<String>),
    /// Nom d'icône du système.
    Icon,
    /// Couleur, ou `none`.
    Color,
    /// Autre : le nom du type, tel qu'écrit dans le registre.
    Other(String),
}

/// Attribut d'un composant.
#[derive(Clone, Debug)]
pub struct Property {
    /// Nom.
    pub name: String,
    /// Nature de la valeur.
    pub value: ValueType,
    /// Rubrique de l'inspecteur.
    pub group: String,
    /// Phrase d'explication.
    pub description: String,
    /// Valeur quand l'attribut est absent, si elle est la même partout.
    pub default: Option<String>,
    /// Plus petite valeur.
    pub min: Option<f64>,
    /// Peut être liée (`bind:…`).
    pub bindable: bool,
    /// Composants concernés ; vide : tous.
    pub applies_to: Vec<String>,
    /// Systèmes concernés (`windows`, `linux`, `macos`…) ; vide : tous.
    pub platforms: Vec<String>,
    /// À ne pas proposer.
    pub hidden: bool,
}

/// Évènement d'un composant (`on:…`).
#[derive(Clone, Debug)]
pub struct Event {
    /// Nom.
    pub name: String,
    /// Valeur transmise : `none`, `text`, `bool`, `number` ou `index`.
    pub value: String,
    /// Phrase d'explication.
    pub description: String,
}

/// Composant utilisable dans une vue.
#[derive(Clone, Debug)]
pub struct Component {
    /// Balise.
    pub name: String,
    /// Module qui le fournit ([`BUILTIN`] : NativeUI).
    pub module: String,
    /// Catégorie de la palette.
    pub category: String,
    /// Icône de la palette.
    pub icon: String,
    /// Phrase d'explication.
    pub description: String,
    /// Enfants acceptés.
    pub children: Children,
    /// Le texte peut être écrit entre les balises.
    pub text_content: bool,
    /// Balisage inséré depuis la palette.
    pub template: String,
    /// Attributs propres.
    pub properties: Vec<Property>,
    /// Attributs que ses enfants reçoivent (cellules d'une grille).
    pub child_properties: Vec<Property>,
    /// Évènements.
    pub events: Vec<Event>,
    /// Seuls parents permis ; vide : tous.
    pub parents: Vec<String>,
    /// Permis seulement à la racine.
    pub root_only: bool,
    /// Doit avoir un `id`.
    pub requires_id: bool,
}

impl Component {
    /// Attribut propre de ce nom.
    pub fn property(&self, name: &str) -> Option<&Property> {
        self.properties.iter().find(|p| p.name == name)
    }
}

/// Catégorie de la palette, ou rubrique de l'inspecteur.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// Identifiant.
    pub id: String,
    /// Titre affiché.
    pub title: String,
}

/// Tous les composants connus.
#[derive(Clone, Debug)]
pub struct Registry {
    /// Catégories de la palette, dans l'ordre.
    pub categories: Vec<Section>,
    /// Rubriques de l'inspecteur, dans l'ordre.
    pub groups: Vec<Section>,
    /// Composants, ceux de NativeUI d'abord.
    pub components: Vec<Component>,
    /// Attributs acceptés par tous.
    pub common: Vec<Property>,
    /// Propriétés de style, utilisables aussi comme attributs.
    pub style: Vec<Property>,
    index: HashMap<String, usize>,
}

impl Default for Registry {
    fn default() -> Self {
        Self::builtin()
    }
}

impl Registry {
    /// Composants de NativeUI.
    pub fn builtin() -> Registry {
        let v: Value = serde_json::from_str(include_str!("components.json")).expect("components.json");
        let mut r = Registry {
            categories: sections(&v, "categories").expect("categories"),
            groups: sections(&v, "groups").expect("groups"),
            components: Vec::new(),
            common: properties(&v, "commonProperties").expect("commonProperties"),
            style: properties(&v, "styleProperties").expect("styleProperties"),
            index: HashMap::new(),
        };
        r.add(components(&v, BUILTIN).expect("components"));
        r
    }

    /// Ajoute les composants d'un module, d'après son fichier. Rien n'est
    /// ajouté si le fichier est invalide ou reprend un nom déjà pris.
    pub fn add_module(&mut self, module: &str, text: &str) -> Result<usize, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("JSON invalide : {e}"))?;
        match v.get("formatVersion").and_then(Value::as_u64) {
            Some(FORMAT_VERSION) => {}
            Some(n) => return Err(format!("formatVersion {n} n'est pas reconnue (attendu : {FORMAT_VERSION})")),
            None => return Err("formatVersion manque".into()),
        }
        let new = components(&v, module)?;
        for (i, c) in new.iter().enumerate() {
            let taken = self.get(&c.name).map(|o| o.module.as_str()).or(new[..i].iter().any(|o| o.name == c.name).then_some(module));
            if let Some(other) = taken {
                return Err(format!("<{}> existe déjà ({other})", c.name));
            }
            if c.children != Children::None {
                return Err(format!("<{}> : le composant d'un module n'a pas d'enfants", c.name));
            }
            if !c.name.starts_with(|x: char| x.is_ascii_uppercase()) || !c.name.chars().all(|x| x.is_ascii_alphanumeric()) {
                return Err(format!("« {} » : un composant commence par une majuscule, sans espace ni signe", c.name));
            }
        }
        for s in sections(&v, "categories")? {
            if !self.categories.iter().any(|c| c.id == s.id) {
                self.categories.push(s);
            }
        }
        for c in &new {
            if !self.categories.iter().any(|s| s.id == c.category) {
                return Err(format!("<{}> : catégorie « {} » inconnue", c.name, c.category));
            }
        }
        let n = new.len();
        self.add(new);
        Ok(n)
    }

    fn add(&mut self, new: Vec<Component>) {
        for c in new {
            self.index.insert(c.name.clone(), self.components.len());
            self.components.push(c);
        }
    }

    /// Composant de ce nom.
    pub fn get(&self, name: &str) -> Option<&Component> {
        self.index.get(name).map(|i| &self.components[*i])
    }

    /// Attribut `name` sur l'élément `element` placé dans `parent` : propre,
    /// commun, donné par le parent ou de style. Sans les préfixes.
    pub fn property(&self, element: &str, parent: Option<&str>, name: &str) -> Option<&Property> {
        let own = self.get(element);
        if own.is_some_and(|c| c.root_only || !c.parents.is_empty()) {
            return own?.property(name).or_else(|| self.common.iter().find(|p| name == "id" && p.name == "id"));
        }
        own.and_then(|c| c.property(name))
            .or_else(|| self.common.iter().find(|p| p.name == name))
            .or_else(|| parent.and_then(|p| self.get(p)).and_then(|p| p.child_properties.iter().find(|p| p.name == name)))
            .or_else(|| self.style_property(name))
    }

    /// Attributs à proposer pour cet élément : les propriétés de style sans
    /// effet sur lui n'y sont pas.
    pub fn properties_of(&self, element: &str, parent: Option<&str>) -> Vec<&Property> {
        let Some(c) = self.get(element) else {
            return self.common.iter().collect();
        };
        let mut v: Vec<&Property> = c.properties.iter().filter(|p| !p.hidden).collect();
        if c.root_only || !c.parents.is_empty() {
            if c.root_only {
                v.extend(self.common.iter().filter(|p| p.name == "id"));
            }
            return v;
        }
        v.extend(&self.common);
        if let Some(p) = parent.and_then(|p| self.get(p)) {
            v.extend(&p.child_properties);
        }
        v.extend(self.style.iter().filter(|p| p.applies_to.is_empty() || p.applies_to.iter().any(|a| a == element)));
        v
    }

    /// Propriété de style de ce nom.
    pub fn style_property(&self, name: &str) -> Option<&Property> {
        self.style.iter().find(|p| p.name == name)
    }

    /// Le registre en JSON, au format des fichiers de composants, avec le
    /// module de chaque composant et la liste des icônes.
    pub fn to_json(&self) -> Value {
        json!({
            "formatVersion": FORMAT_VERSION,
            "categories": self.categories.iter().map(section_json).collect::<Vec<_>>(),
            "groups": self.groups.iter().map(section_json).collect::<Vec<_>>(),
            "components": self.components.iter().map(component_json).collect::<Vec<_>>(),
            "commonProperties": self.common.iter().map(property_json).collect::<Vec<_>>(),
            "styleProperties": self.style.iter().map(property_json).collect::<Vec<_>>(),
            "icons": StandardIcon::ALL.iter().map(|i| i.name()).collect::<Vec<_>>(),
        })
    }
}

// ── Lecture ─────────────────────────────────────────────────────────────

fn list<'a>(v: &'a Value, key: &str) -> Result<&'a [Value], String> {
    match v.get(key) {
        None => Ok(&[]),
        Some(Value::Array(a)) => Ok(a),
        Some(_) => Err(format!("{key} : liste attendue")),
    }
}

fn string(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(String::from)
}

fn required(v: &Value, key: &str, of: &str) -> Result<String, String> {
    string(v, key).filter(|s| !s.is_empty()).ok_or_else(|| format!("{of} : {key} manque"))
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    v.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn boolean(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn sections(v: &Value, key: &str) -> Result<Vec<Section>, String> {
    list(v, key)?.iter().map(|s| Ok(Section { id: required(s, "id", key)?, title: required(s, "title", key)? })).collect()
}

fn components(v: &Value, module: &str) -> Result<Vec<Component>, String> {
    let read = |c: &Value| -> Result<Component, String> {
        let name = required(c, "name", "components")?;
        let children = match string(c, "children").as_deref() {
            None | Some("none") => Children::None,
            Some("one") => Children::One,
            Some("two") => Children::Two,
            Some("many") => Children::Many,
            Some("tabs") => Children::Tabs,
            Some("items") => Children::Items,
            Some(o) => return Err(format!("<{name}> : children « {o} » inconnu")),
        };
        let events = list(c, "events")?
            .iter()
            .map(|e| {
                Ok(Event {
                    name: required(e, "name", &name)?,
                    value: string(e, "value").unwrap_or_else(|| "none".into()),
                    description: string(e, "description").unwrap_or_default(),
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Component {
            module: module.into(),
            category: string(c, "category").unwrap_or_else(|| "display".into()),
            icon: string(c, "icon").unwrap_or_else(|| "extensions".into()),
            description: string(c, "description").unwrap_or_default(),
            children,
            text_content: boolean(c, "textContent"),
            template: string(c, "template").unwrap_or_else(|| format!("<{name}/>")),
            properties: properties(c, "properties").map_err(|e| format!("<{name}> : {e}"))?,
            child_properties: properties(c, "childProperties").map_err(|e| format!("<{name}> : {e}"))?,
            events,
            parents: strings(c, "parents"),
            root_only: boolean(c, "rootOnly"),
            requires_id: boolean(c, "requiresId"),
            name,
        })
    };
    list(v, "components")?.iter().map(read).collect()
}

fn properties(v: &Value, key: &str) -> Result<Vec<Property>, String> {
    let read = |p: &Value| -> Result<Property, String> {
        let name = required(p, "name", key)?;
        let kind = required(p, "type", &name)?;
        let value = match kind.as_str() {
            "text" => ValueType::Text,
            "bool" => ValueType::Bool,
            "integer" => ValueType::Integer,
            "number" => ValueType::Number,
            "icon" => ValueType::Icon,
            "color" => ValueType::Color,
            "enum" => {
                let values = strings(p, "values");
                if values.is_empty() {
                    return Err(format!("{name} : values manque"));
                }
                ValueType::Enum(values)
            }
            _ => ValueType::Other(kind),
        };
        Ok(Property {
            value,
            group: string(p, "group").unwrap_or_else(|| "content".into()),
            description: string(p, "description").unwrap_or_default(),
            default: string(p, "default"),
            min: p.get("min").and_then(Value::as_f64),
            bindable: boolean(p, "bindable"),
            applies_to: strings(p, "appliesTo"),
            platforms: strings(p, "platforms"),
            hidden: boolean(p, "hidden"),
            name,
        })
    };
    list(v, key)?.iter().map(read).collect()
}

// ── Écriture ────────────────────────────────────────────────────────────

fn section_json(s: &Section) -> Value {
    json!({"id": s.id, "title": s.title})
}

pub(crate) fn property_json(p: &Property) -> Value {
    let kind = match &p.value {
        ValueType::Text => "text",
        ValueType::Bool => "bool",
        ValueType::Integer => "integer",
        ValueType::Number => "number",
        ValueType::Enum(_) => "enum",
        ValueType::Icon => "icon",
        ValueType::Color => "color",
        ValueType::Other(o) => o,
    };
    let mut m = Map::new();
    m.insert("name".into(), json!(p.name));
    m.insert("type".into(), json!(kind));
    m.insert("group".into(), json!(p.group));
    m.insert("description".into(), json!(p.description));
    if let ValueType::Enum(v) = &p.value {
        m.insert("values".into(), json!(v));
    }
    if let Some(d) = &p.default {
        m.insert("default".into(), json!(d));
    }
    if let Some(n) = p.min {
        m.insert("min".into(), json!(n));
    }
    for (key, on) in [("bindable", p.bindable), ("hidden", p.hidden)] {
        if on {
            m.insert(key.into(), json!(true));
        }
    }
    for (key, list) in [("appliesTo", &p.applies_to), ("platforms", &p.platforms)] {
        if !list.is_empty() {
            m.insert(key.into(), json!(list));
        }
    }
    Value::Object(m)
}

pub(crate) fn component_json(c: &Component) -> Value {
    let children = match c.children {
        Children::None => "none",
        Children::One => "one",
        Children::Two => "two",
        Children::Many => "many",
        Children::Tabs => "tabs",
        Children::Items => "items",
    };
    json!({
        "name": c.name,
        "module": c.module,
        "category": c.category,
        "icon": c.icon,
        "description": c.description,
        "children": children,
        "textContent": c.text_content,
        "template": c.template,
        "properties": c.properties.iter().map(property_json).collect::<Vec<_>>(),
        "childProperties": c.child_properties.iter().map(property_json).collect::<Vec<_>>(),
        "events": c.events.iter().map(|e| json!({"name": e.name, "value": e.value, "description": e.description})).collect::<Vec<_>>(),
        "parents": c.parents,
        "rootOnly": c.root_only,
        "requiresId": c.requires_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_registry_is_coherent() {
        let r = Registry::builtin();
        let all = r.components.iter().flat_map(|c| c.properties.iter().chain(&c.child_properties)).chain(&r.common).chain(&r.style);
        for p in all {
            assert!(r.groups.iter().any(|g| g.id == p.group), "{} : {}", p.name, p.group);
            for a in &p.applies_to {
                assert!(r.get(a).is_some(), "{} → {a}", p.name);
            }
        }
        for c in &r.components {
            assert!(r.categories.iter().any(|x| x.id == c.category), "{}", c.name);
            assert!(StandardIcon::from_name(&c.icon).is_some(), "{} : {}", c.name, c.icon);
        }
        // Relu depuis son propre JSON, un registre est le même.
        let json = r.to_json();
        assert_eq!(components(&json, BUILTIN).unwrap().len(), r.components.len());
    }

    #[test]
    fn style_properties_match_the_engine() {
        let r = Registry::builtin();
        let mut ours: Vec<_> = r.style.iter().map(|p| p.name.as_str()).collect();
        let mut engine: Vec<_> = nativeui_core::style::PROPERTIES.iter().map(|(n, _)| *n).collect();
        ours.sort();
        engine.sort();
        assert_eq!(ours, engine);
    }

    #[test]
    fn a_module_adds_its_components_or_nothing() {
        let mut r = Registry::builtin();
        let file = r#"{"formatVersion": 1, "categories": [{"id": "charts", "title": "Graphiques"}],
            "components": [{"name": "Chart", "category": "charts", "properties": [{"name": "kind", "type": "enum", "values": ["line", "bar"]}]}]}"#;
        assert_eq!(r.add_module("nativeui-charts", file), Ok(1));
        assert_eq!(r.get("Chart").unwrap().module, "nativeui-charts");
        assert!(r.property("Chart", None, "kind").is_some());
        assert!(r.property("Chart", Some("Grid"), "row").is_some());
        let n = r.components.len();
        for (bad, why) in [
            (r#"{"formatVersion": 1, "components": [{"name": "Gauge"}, {"name": "Button"}]}"#, "existe déjà"),
            (r#"{"formatVersion": 2, "components": []}"#, "formatVersion"),
            (r#"{"formatVersion": 1, "components": [{"name": "gauge"}]}"#, "majuscule"),
            (r#"{"formatVersion": 1, "components": [{"name": "Gauge", "category": "x"}]}"#, "catégorie"),
            ("{", "JSON"),
        ] {
            let e = r.add_module("m", bad).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        assert_eq!(r.components.len(), n);
    }

    #[test]
    fn the_inspector_only_shows_what_applies() {
        let r = Registry::builtin();
        let names = |e: &str, p| r.properties_of(e, p).iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        let label = names("Label", Some("Grid"));
        assert!(label.contains(&"text-style".into()) && label.contains(&"row".into()) && !label.contains(&"button-style".into()));
        assert!(!names("Label", Some("VBox")).contains(&"row".into()));
        assert!(!names("Window", None).contains(&"margin".into()));
        assert!(!names("HSplitter", None).contains(&"orientation".into()));
    }
}
