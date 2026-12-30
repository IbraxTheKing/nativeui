//! Diagnostics d'une vue `.nuiv` ou d'un style `.nuis`.
//!
//! Une erreur est ce que `nativeui` refuserait au lancement ; un
//! avertissement, ce qui n'aurait pas l'effet voulu.

use std::collections::HashMap;
use std::ops::Range;

use nativeui_core::{InlineStyle, StyleSheet};
use nativeui_platform::StandardIcon;

use crate::document::{Attribute, Document, Node};
use crate::registry::{Children, Property, Registry, ValueType};

/// Gravité.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// La vue ne se charge pas.
    Error,
    /// La vue se charge, mais pas comme prévu.
    Warning,
}

/// Remarque sur un fichier.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    /// Place dans le texte.
    pub span: Range<usize>,
    /// Gravité.
    pub severity: Severity,
    /// Identifiant stable (`unknown-element`).
    pub code: &'static str,
    /// Explication.
    pub message: String,
}

/// Vérifie une vue.
pub fn check_view(doc: &Document, registry: &Registry) -> Vec<Diagnostic> {
    let mut c = Checker { registry, out: Vec::new(), ids: HashMap::new() };
    for e in &doc.errors {
        c.error(e.span.clone(), "syntax", e.message.clone());
    }
    if let Some(root) = &doc.root {
        root.walk(&mut |_, n, parent| c.element(n, parent));
    }
    c.out.sort_by_key(|d| d.span.start);
    c.out
}

/// Vérifie une feuille de style. Le lecteur s'arrête à la première faute.
pub fn check_style(text: &str) -> Vec<Diagnostic> {
    let Err(e) = StyleSheet::parse(text) else { return Vec::new() };
    let start = offset(text, e.line, e.col);
    let word = text[start..].chars().take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '$' | '#')).map(char::len_utf8).sum::<usize>();
    let next = text[start..].chars().next().map_or(0, char::len_utf8);
    vec![Diagnostic { span: start..start + word.max(next), severity: Severity::Error, code: "style", message: e.message }]
}

/// Place d'une ligne et d'une colonne, comptées depuis 1.
fn offset(text: &str, line: u32, col: u32) -> usize {
    let start = text.split_inclusive('\n').take(line.saturating_sub(1) as usize).map(str::len).sum::<usize>();
    let rest = &text[start.min(text.len())..];
    start + rest.char_indices().nth(col.saturating_sub(1) as usize).map_or(rest.len(), |(i, _)| i)
}

struct Checker<'a> {
    registry: &'a Registry,
    out: Vec<Diagnostic>,
    ids: HashMap<String, ()>,
}

impl Checker<'_> {
    fn error(&mut self, span: Range<usize>, code: &'static str, message: impl Into<String>) {
        self.out.push(Diagnostic { span, severity: Severity::Error, code, message: message.into() });
    }
    fn warn(&mut self, span: Range<usize>, code: &'static str, message: impl Into<String>) {
        self.out.push(Diagnostic { span, severity: Severity::Warning, code, message: message.into() });
    }

    fn element(&mut self, n: &Node, parent: Option<&Node>) {
        if n.name.is_empty() {
            return;
        }
        let at = n.name_span.clone();
        if let Some(a) = n.attribute("id") {
            if self.ids.insert(a.value.clone(), ()).is_some() {
                self.error(a.value_span.clone(), "duplicate-id", format!("id « {} » en double", a.value));
            }
        }
        let Some(c) = self.registry.get(&n.name) else {
            let names = self.registry.components.iter().map(|c| c.name.as_str());
            return match closest(&n.name, names) {
                Some(s) => self.error(at, "unknown-element", format!("élément <{}> inconnu : <{s}> ?", n.name)),
                // Peut-être un composant que l'application enregistre elle-même.
                None => self.warn(
                    at,
                    "unknown-element",
                    format!("<{}> n'est ni dans NativeUI ni dans les modules du projet ; un composant de l'application se décrit dans nativeui-components.json", n.name),
                ),
            };
        };
        if c.root_only && parent.is_some() {
            self.error(at.clone(), "wrong-parent", format!("<{}> n'est permis qu'à la racine", n.name));
        }
        if !c.parents.is_empty() && !parent.is_some_and(|p| c.parents.contains(&p.name)) {
            let list = c.parents.iter().map(|p| format!("<{p}>")).collect::<Vec<_>>().join(" ou ");
            self.error(at.clone(), "wrong-parent", format!("<{}> n'est permis que dans {list}", n.name));
        }
        if c.requires_id && n.attr("id").is_none_or(str::is_empty) {
            self.error(at.clone(), "missing-id", format!("<{}> doit avoir un id", n.name));
        }
        self.children(n, c.children, at);
        if !n.text.is_empty() {
            let place = n.text_spans[0].clone();
            if !c.text_content {
                self.warn(place, "ignored-text", format!("<{}> n'affiche pas ce texte", n.name));
            } else if n.attribute("text").is_some() {
                self.warn(place, "ignored-text", "l'attribut text l'emporte sur ce texte");
            }
        }
        for a in &n.attrs {
            self.attribute(n, parent, a);
        }
    }

    fn children(&mut self, n: &Node, rule: Children, at: Range<usize>) {
        let kids = &n.children;
        match rule {
            Children::None => {
                if let Some(k) = kids.first() {
                    self.error(k.name_span.clone(), "children", format!("<{}> n'a pas d'enfants", n.name));
                }
            }
            Children::One => {
                if let Some(k) = kids.get(1) {
                    self.error(k.name_span.clone(), "children", format!("<{}> n'a qu'un enfant : mettez-y une VBox", n.name));
                }
                if kids.is_empty() && matches!(n.name.as_str(), "Window" | "Tab") {
                    self.error(at, "children", format!("<{}> contient un élément : mettez-y une VBox", n.name));
                }
            }
            Children::Two => {
                if kids.len() != 2 {
                    self.error(at, "children", format!("<{}> attend exactement deux enfants (début, fin)", n.name));
                }
            }
            Children::Many => {}
            Children::Tabs | Children::Items => {
                let only = if rule == Children::Tabs { "Tab" } else { "Item" };
                for k in kids.iter().filter(|k| k.name != only) {
                    self.error(k.name_span.clone(), "children", format!("<{}> n'accepte que des <{only}>", n.name));
                }
            }
        }
    }

    fn attribute(&mut self, n: &Node, parent: Option<&Node>, a: &Attribute) {
        let name_span = a.span.start..a.span.start + a.name.len();
        let c = self.registry.get(&n.name).expect("élément connu");
        if let Some((space, name)) = a.name.split_once(':') {
            let known: Vec<&str> = match space {
                "design" => return,
                "on" => c.events.iter().map(|e| e.name.as_str()).collect(),
                "bind" => self.registry.properties_of(&n.name, None).iter().filter(|p| p.bindable).map(|p| p.name.as_str()).collect(),
                _ => return self.error(name_span, "unknown-attribute", format!("préfixe « {space}: » inconnu (on:, bind: ou design:)")),
            };
            if !known.contains(&name) {
                let has = if known.is_empty() { "aucun".into() } else { known.join(", ") };
                self.error(name_span, "unknown-attribute", format!("« {} » impossible sur <{}> ({has})", a.name, n.name));
            } else if a.value.trim().is_empty() {
                self.error(name_span, "invalid-value", format!("{} : nom attendu", a.name));
            }
            return;
        }
        let Some(p) = self.registry.property(&n.name, parent.map(|p| p.name.as_str()), &a.name) else {
            let all = self.registry.properties_of(&n.name, parent.map(|p| p.name.as_str()));
            let hint = closest(&a.name, all.iter().map(|p| p.name.as_str())).map(|s| format!(" : {s} ?")).unwrap_or_default();
            return self.error(name_span, "unknown-attribute", format!("attribut « {} » inconnu sur <{}>{hint}", a.name, n.name));
        };
        let own = c.property(&a.name).is_some() || !self.registry.style.iter().any(|s| s.name == a.name);
        if let Err((severity, message)) = check_value(p, &a.value, own) {
            self.out.push(Diagnostic { span: a.value_span.clone(), severity, code: "invalid-value", message: format!("{} : {message}", a.name) });
        }
        if a.name == "selected" && a.value.trim().parse::<usize>().is_ok_and(|i| i >= item_count(n) && item_count(n) > 0) {
            self.warn(a.value_span.clone(), "invalid-value", format!("selected : le dernier choix est {}", item_count(n) - 1));
        }
    }
}

fn item_count(n: &Node) -> usize {
    n.children.len() + n.attr("items").map_or(0, |i| i.split(';').count())
}

/// Vérifie la valeur d'un attribut. `own` : attribut de l'élément, lu tel
/// quel ; sinon une propriété de style, qui accepte unités et variables.
fn check_value(p: &Property, value: &str, own: bool) -> Result<(), (Severity, String)> {
    let v = value.trim();
    let bad = |m: String| Err((Severity::Error, m));
    if !own || p.name == "style" {
        let text = if p.name == "style" { value.to_string() } else { format!("{}: {value};", p.name) };
        if let Err(e) = InlineStyle::parse(&text) {
            return bad(e.message);
        }
        // Une variable n'est connue qu'avec les feuilles chargées.
        if v.contains('$') || v.contains('(') {
            return Ok(());
        }
    }
    // Une valeur de style refusée est ignorée au lancement.
    let severity = if own { Severity::Error } else { Severity::Warning };
    let number = |s: &str| -> Option<f64> {
        let s = if own { s } else { s.strip_suffix("px").or(s.strip_suffix('%')).unwrap_or(s) };
        s.trim().parse::<f64>().ok().filter(|n| n.is_finite())
    };
    let numbers = |range: std::ops::RangeInclusive<usize>, what: &str| {
        let n: Vec<_> = v.split_whitespace().map(number).collect();
        if range.contains(&n.len()) && n.iter().all(Option::is_some) { Ok(()) } else { Err((severity, format!("{what} attendu(s)"))) }
    };
    match &p.value {
        ValueType::Bool if !matches!(v, "true" | "yes" | "on" | "false" | "no" | "off") => Err((severity, "true ou false attendu".into())),
        ValueType::Enum(all) if !all.iter().any(|x| x == v) => Err((severity, format!("« {v} » n'est pas une de ces valeurs : {}", all.join(", ")))),
        ValueType::Icon if StandardIcon::from_name(v).is_none() => {
            let hint = closest(v, StandardIcon::ALL.iter().map(|i| i.name())).map(|s| format!(" : {s} ?")).unwrap_or_default();
            bad(format!("icône « {v} » inconnue{hint}"))
        }
        ValueType::Integer | ValueType::Number => match number(v) {
            None => Err((severity, "nombre attendu".into())),
            Some(n) if p.value == ValueType::Integer && n.fract() != 0.0 => Err((Severity::Warning, "nombre entier attendu".into())),
            Some(n) if p.min.is_some_and(|m| n < m) => Err((Severity::Warning, format!("au moins {} attendu", p.min.unwrap_or_default()))),
            Some(_) => Ok(()),
        },
        ValueType::Color => color(v).then_some(()).ok_or((severity, "couleur (#rrggbb, accent…) ou none attendue".into())),
        ValueType::Other(t) => match t.as_str() {
            "sides" => numbers(1..=4, "1 à 4 nombres"),
            "pair" => numbers(if p.name == "scale" { 1..=2 } else { 2..=2 }, "deux nombres"),
            "length" if v != "none" => numbers(1..=1, "nombre ou none"),
            "align" => {
                let words: Vec<_> = v.split_whitespace().collect();
                let ok = (1..=2).contains(&words.len()) && words.iter().all(|w| ["fill", "start", "center", "end"].contains(w));
                ok.then_some(()).ok_or((severity, "un ou deux de : fill, start, center, end".into()))
            }
            "name" if v.is_empty() || v.contains(char::is_whitespace) => bad("nom sans espace attendu".into()),
            _ => Ok(()),
        },
        _ => Ok(()),
    }
}

fn color(v: &str) -> bool {
    let hex = v.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 6 | 8) && h.bytes().all(|c| c.is_ascii_hexdigit()));
    hex || matches!(v, "none" | "transparent" | "white" | "black" | "accent")
}

/// Le nom le plus proche, s'il ressemble à une faute de frappe.
fn closest<'a>(name: &str, among: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let limit = if name.len() < 4 { 1 } else { 2 };
    among.map(|c| (distance(&name.to_lowercase(), &c.to_lowercase()), c)).filter(|(d, _)| *d <= limit).min_by_key(|(d, _)| *d).map(|(_, c)| c)
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let replace = diagonal + usize::from(x != *y);
            diagonal = row[j + 1];
            row[j + 1] = replace.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(src: &str) -> Vec<String> {
        let d = Document::parse(src);
        check_view(&d, &Registry::builtin()).iter().map(|x| format!("{}:{}", x.code, &src[x.span.clone()])).collect()
    }

    #[test]
    fn a_correct_view_has_nothing_to_report() {
        let ok = r##"<Window title="A" width="400" height="300" design:theme="dark"><Grid row-spacing="8" margin="4px 8">
            <Label row="1" column="0" tone="dim" background="alpha(accent, 90)" color="#fff">Texte</Label>
            <Button on:click="go" bind:enabled="ready" icon="play" max-width="none"/>
            <Segmented selected="1"><Item>A</Item><Item>B</Item></Segmented><Slot id="s"/>
            <Label align="center end" scale="1.5" style="margin: $m; tone: dim" text="x"/></Grid></Window>"##;
        assert_eq!(check(ok), Vec::<String>::new());
    }

    #[test]
    fn faults_are_shown_where_they_are() {
        for (src, want) in [
            ("<VBox><Lable/></VBox>", "unknown-element:Lable"),
            ("<VBox><Rating/></VBox>", "unknown-element:Rating"),
            ("<Label txet=\"a\"/>", "unknown-attribute:txet"),
            ("<Label row=\"1\"/>", "unknown-attribute:row"),
            ("<Label on:click=\"a\"/>", "unknown-attribute:on:click"),
            ("<Switch bind:text=\"a\"/>", "unknown-attribute:bind:text"),
            ("<Label tone=\"dimm\"/>", "invalid-value:dimm"),
            ("<Icon icon=\"plya\"/>", "invalid-value:plya"),
            ("<Switch checked=\"1\"/>", "invalid-value:1"),
            ("<Slider min=\"a\"/>", "invalid-value:a"),
            ("<Label margin=\"1 2 3 4 5\"/>", "invalid-value:1 2 3 4 5"),
            ("<Label color=\"rouge\"/>", "invalid-value:rouge"),
            ("<Label style=\"colour: red\"/>", "invalid-value:colour: red"),
            ("<ComboBox items=\"a;b\" selected=\"2\"/>", "invalid-value:2"),
            ("<VBox><Label id=\"a\"/><Label id=\"a\"/></VBox>", "duplicate-id:a"),
            ("<VBox><Window><VBox/></Window></VBox>", "wrong-parent:Window"),
            ("<VBox><Tab><VBox/></Tab></VBox>", "wrong-parent:Tab"),
            ("<Card><Label/><Icon/></Card>", "children:Icon"),
            ("<Splitter><Label/></Splitter>", "children:Splitter"),
            ("<Tabs><Label/></Tabs>", "children:Label"),
            ("<Window/>", "children:Window"),
            ("<Slot/>", "missing-id:Slot"),
            ("<VBox>texte</VBox>", "ignored-text:texte"),
            ("<VBox><Label></VBox>", "syntax:<Label"),
        ] {
            assert_eq!(check(src), [want], "{src}");
        }
        let d = Document::parse("<Lable/>");
        assert!(check_view(&d, &Registry::builtin())[0].message.ends_with("<Label> ?"));
    }

    #[test]
    fn style_faults_have_a_place() {
        assert!(check_style(".a { margin: 4; }").is_empty());
        let src = "/* é */\n.a { colour: red; }";
        let d = &check_style(src)[0];
        assert_eq!(&src[d.span.clone()], "colour");
    }
}
