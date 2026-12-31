//! Mesure des textes avec les avances de la police d'iOS (`releve/ios.json`) :
//! les retours à la ligne et les largeurs sont ceux de l'iPhone même si le
//! navigateur dessine les lettres avec une autre police.

use std::collections::HashMap;
use std::sync::OnceLock;

use nativeui_platform::{TextSpan, TextStyle};
use serde_json::Value;

/// Relevé fait sur le vrai iOS.
pub const RELEVE: &str = include_str!("../../releve/ios.json");

pub fn releve() -> &'static Value {
    static R: OnceLock<Value> = OnceLock::new();
    R.get_or_init(|| serde_json::from_str(RELEVE).expect("releve/ios.json"))
}

/// Une police relevée.
#[derive(Debug)]
struct Face {
    size: f64,
    line: f64,
    /// En centièmes de point, à `size`.
    advances: HashMap<char, f64>,
}

/// Caractères relevés, dans l'ordre de `advances`.
fn chars() -> impl Iterator<Item = char> {
    (0x20..0x7Fu32).chain(0xA0..0x180).filter_map(char::from_u32).chain("–—‘’“”•…€−→".chars())
}

fn faces() -> &'static HashMap<&'static str, Face> {
    static F: OnceLock<HashMap<&'static str, Face>> = OnceLock::new();
    F.get_or_init(|| {
        let r = releve();
        ["label", "label-large", "label-title", "label-heading", "label-strong", "label-caption", "label-numeric", "label-mono"]
            .into_iter()
            .map(|name| {
                let v = &r[format!("police-{name}")];
                let n = |k: &str| v[k].as_f64().expect("mesure de police");
                let advances = chars().zip(v["advances"].as_array().expect("avances").iter().filter_map(Value::as_f64)).collect();
                (name, Face { size: n("size"), line: n("line"), advances })
            })
            .collect()
    })
}

/// Police d'un texte, agrandie de `scale` (taille de texte d'iOS).
#[derive(Clone, Copy, Debug)]
pub struct Font {
    face: &'static Face,
    pub size: f64,
    pub line: f64,
}

impl Font {
    pub fn of(style: TextStyle, scale: f64) -> Self {
        let (name, size) = match style {
            TextStyle::LargeTitle => ("label-large", None),
            TextStyle::Title => ("label-title", None),
            TextStyle::Heading => ("label-heading", None),
            TextStyle::Strong => ("label-strong", None),
            TextStyle::Caption => ("label-caption", None),
            TextStyle::Numeric => ("label-numeric", None),
            TextStyle::Display => ("label-numeric", Some(40.0)),
            TextStyle::Monospace => ("label-mono", None),
            _ => ("label", None),
        };
        let face = &faces()[name];
        Self { face, size: face.size, line: face.line }.sized(size.unwrap_or(face.size) * scale)
    }

    /// La même, dans un autre corps.
    pub fn sized(self, size: f64) -> Self {
        Self { size, line: self.face.line * size / self.face.size, ..self }
    }

    fn advance(&self, c: char) -> f64 {
        let hundredths = self.face.advances.get(&c).copied().unwrap_or_else(|| {
            let ems = match c {
                c if c.is_control() || ('\u{300}'..='\u{36F}').contains(&c) || ('\u{FE00}'..='\u{FE0F}').contains(&c) => 0.0,
                // Idéogrammes et émojis : un cadratin et un peu.
                c if c >= '\u{1F000}' => 1.25,
                c if c >= '\u{2E80}' => 1.0,
                _ => 0.6,
            };
            ems * self.face.size * 100.0
        });
        hundredths / 100.0 * self.size / self.face.size
    }

    /// Largeur d'un texte sur une ligne.
    pub fn width(&self, text: &str) -> f64 {
        text.chars().map(|c| self.advance(c)).sum()
    }

    /// Lignes d'un texte qui va à la ligne entre deux mots.
    pub fn wrap(&self, text: &str, room: f64) -> Vec<String> {
        wrap(&[(text.to_string(), *self)], room).into_iter().map(|l| l.into_iter().map(|(_, t)| t).collect()).collect()
    }
}

/// Polices des morceaux d'un texte riche.
pub fn span_fonts(spans: &[TextSpan], style: TextStyle, scale: f64) -> Vec<(String, Font)> {
    let base = Font::of(style, scale);
    spans
        .iter()
        .map(|s| {
            let f = match (s.code, s.bold) {
                (true, _) => Font::of(TextStyle::Monospace, scale).sized(base.size * 0.95),
                (_, true) => Font::of(TextStyle::Strong, scale).sized(base.size),
                _ => base,
            };
            (s.text.clone(), f)
        })
        .collect()
}

/// Coupe en lignes des morceaux de polices différentes : chaque ligne liste le
/// rang du morceau et ce qu'il y écrit.
pub fn wrap(runs: &[(String, Font)], room: f64) -> Vec<Vec<(usize, String)>> {
    let chars: Vec<(usize, char, f64)> = runs.iter().enumerate().flat_map(|(i, (t, f))| t.chars().map(move |c| (i, c, f.advance(c)))).collect();
    let mut lines = Vec::new();
    // La tolérance absorbe l'arrondi d'une place calculée au plus juste.
    let room = room + 0.01;
    let (mut start, mut at, mut used) = (0, 0, 0.0);
    // Après le dernier endroit où couper.
    let mut cut = None;
    let mut push = |range: &[(usize, char, f64)]| {
        let mut line: Vec<(usize, String)> = Vec::new();
        let end = range.iter().rposition(|c| c.1 != ' ').map_or(0, |i| i + 1);
        for (i, c, _) in &range[..end] {
            match line.last_mut() {
                Some((j, t)) if j == i => t.push(*c),
                _ => line.push((*i, c.to_string())),
            }
        }
        lines.push(line);
    };
    while at < chars.len() {
        let (_, c, w) = chars[at];
        if c == '\n' {
            push(&chars[start..at]);
            (start, used, cut) = (at + 1, 0.0, None);
        } else if used + w > room && c != ' ' && at > start {
            let end = cut.unwrap_or(at);
            push(&chars[start..end]);
            start = end;
            used = chars[start..at].iter().map(|c| c.2).sum();
            cut = None;
            // Le caractère se mesure de nouveau sur la ligne suivante.
            continue;
        } else {
            used += w;
            // Une espace insécable ne coupe pas ; un trait d'union, si.
            if c == ' ' || (c == '-' && at > start) || ('\u{2E80}'..'\u{1F000}').contains(&c) {
                cut = Some(at + 1);
            }
        }
        at += 1;
    }
    push(&chars[start..]);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_wraps_between_words() {
        let f = Font::of(TextStyle::Body, 1.0);
        assert_eq!(f.wrap("un deux trois", f.width("un deux") + 1.0), ["un deux", "trois"]);
        assert_eq!(f.wrap("a\n\nb", 100.0), ["a", "", "b"]);
        assert_eq!(f.wrap("abc", 1.0), ["a", "b", "c"]);
        assert_eq!(f.wrap("", 10.0), [""]);
        // L'espace insécable d'« Annuler ! » reste avec le mot.
        assert_eq!(f.wrap("oh non\u{a0}!", f.width("oh non")), ["oh", "non\u{a0}!"]);
    }

    #[test]
    fn a_line_keeps_track_of_its_spans() {
        let f = Font::of(TextStyle::Body, 1.0);
        let runs = [("un ".to_string(), f), ("mot".to_string(), Font::of(TextStyle::Strong, 1.0)), (" long".to_string(), f)];
        let one: Vec<_> = wrap(&runs, 1000.0);
        assert_eq!(one, [vec![(0, "un ".into()), (1, "mot".into()), (2, " long".into())]]);
        assert_eq!(wrap(&runs, f.width("un mot") + 5.0).len(), 2);
    }
}
