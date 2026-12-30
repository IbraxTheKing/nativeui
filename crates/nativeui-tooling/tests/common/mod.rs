//! Vues d'essai tirées du registre.

use nativeui_tooling::document::Document;
use nativeui_tooling::registry::{Component, Property, Registry, ValueType};

/// Valeurs acceptées par une propriété.
pub fn values(p: &Property) -> Vec<String> {
    let v: &[&str] = match &p.value {
        ValueType::Enum(all) => return all.clone(),
        ValueType::Bool => &["true", "false"],
        ValueType::Integer | ValueType::Number => &["1"],
        ValueType::Icon => &["play"],
        ValueType::Color => &["#336699", "accent", "none"],
        ValueType::Text => &["abc"],
        ValueType::Other(t) => match t.as_str() {
            "sides" => &["1", "1 2", "1 2 3 4"],
            "pair" => &["0.5 0.5"],
            "length" => &["100", "none"],
            "align" => &["center", "start end"],
            "border" => &["none", "1 #336699"],
            "font" => &["monospace"],
            "style" => &["margin: 4"],
            "list" => &["a;b"],
            _ => &["abc"],
        },
    };
    v.iter().map(|s| s.to_string()).collect()
}

/// Le composant de la palette, avec un attribut, dans un parent qui l'accepte.
pub fn sample(r: &Registry, c: &Component, attribute: &str) -> String {
    let mut body = c.template.clone();
    if !attribute.is_empty() {
        let name = attribute.split('=').next().unwrap();
        // Remplace l'attribut du modèle, sans toucher à ses enfants.
        if let Some(a) = Document::parse(&body).root.unwrap().attribute(name) {
            body.replace_range(a.span.clone(), "");
        }
        body.insert_str(1 + c.name.len(), &format!(" {attribute}"));
    }
    match c.parents.first() {
        None => body,
        Some(p) => {
            let parent = &r.get(p).unwrap().name;
            format!("<{parent}>{body}</{parent}>")
        }
    }
}
