//! Mesure et mise à la ligne des textes, d'après les avances d'Inter.

use nativeui_platform::TextStyle;

use super::inter;

/// Police d'un texte.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Font {
    /// Corps, en pixels logiques.
    pub size: f64,
    /// Hauteur d'une ligne.
    pub line: f64,
    /// Demi-gras.
    pub bold: bool,
    /// Chasse fixe.
    pub mono: bool,
}

/// Avance d'un caractère à chasse fixe, en cadratins.
const MONO: f64 = 0.6;

fn advance(c: char, bold: bool) -> f64 {
    let (ascii, latin) = if bold { (&inter::SEMIBOLD_ASCII, &inter::SEMIBOLD_LATIN) } else { (&inter::REGULAR_ASCII, &inter::REGULAR_LATIN) };
    let n = c as usize;
    let thousandths = match n {
        0x20..=0x7E => ascii[n - 0x20],
        0xA0..=0x17F => latin[n - 0xA0],
        _ => match inter::OTHER.iter().find(|(o, _)| *o == c) {
            Some((_, w)) => *w,
            // Idéogrammes et émojis : un cadratin ; les autres écritures, une lettre moyenne.
            None if n >= 0x2E80 => 1000,
            None if c.is_control() => 0,
            None => 600,
        },
    };
    thousandths as f64 / 1000.0
}

impl Font {
    /// Largeur d'un texte sur une ligne.
    pub fn width(&self, text: &str) -> f64 {
        let ems: f64 = if self.mono { text.chars().count() as f64 * MONO } else { text.chars().map(|c| advance(c, self.bold)).sum() };
        ems * self.size
    }

    /// Lignes d'un texte qui passe à la ligne entre deux mots ; un mot plus
    /// large que la place est coupé.
    pub fn wrap(&self, text: &str, room: f64) -> Vec<String> {
        let mut out = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_inclusive(' ') {
                if !line.is_empty() && self.width(&line) + self.width(word.trim_end()) > room {
                    out.push(std::mem::take(&mut line).trim_end().to_string());
                }
                for c in word.chars() {
                    if !line.is_empty() && c != ' ' && self.width(&line) + self.width(c.encode_utf8(&mut [0; 4])) > room {
                        out.push(std::mem::take(&mut line));
                    }
                    line.push(c);
                }
            }
            out.push(line.trim_end().to_string());
        }
        out
    }

    /// Début du texte qui tient dans la place, avec « … » s'il est coupé.
    pub fn fit(&self, text: &str, room: f64) -> String {
        // La tolérance absorbe l'arrondi d'une place calculée au plus juste.
        if self.width(text) <= room + 0.5 {
            return text.into();
        }
        let mut out = String::new();
        let mut used = self.width("…");
        for c in text.chars() {
            used += self.width(c.encode_utf8(&mut [0; 4]));
            if used > room {
                break;
            }
            out.push(c);
        }
        out + "…"
    }
}

/// Tailles de l'échelle typographique d'un système.
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    pub body: f64,
    pub caption: f64,
    pub heading: f64,
    pub title: f64,
    pub large_title: f64,
    pub numeric: f64,
    pub display: f64,
    pub mono: f64,
}

impl Scale {
    pub fn font(&self, s: TextStyle) -> Font {
        let (size, bold) = match s {
            TextStyle::LargeTitle => (self.large_title, true),
            TextStyle::Title => (self.title, true),
            TextStyle::Heading => (self.heading, true),
            TextStyle::Caption => (self.caption, false),
            TextStyle::Strong => (self.body, true),
            TextStyle::Numeric => (self.numeric, true),
            TextStyle::Display => (self.display, true),
            TextStyle::Monospace => (self.mono, false),
            _ => (self.body, false),
        };
        Font { size, line: (size * 1.36).round(), bold, mono: s == TextStyle::Monospace }
    }
}

/// Bloc d'un texte Markdown.
#[derive(Clone, PartialEq, Debug)]
pub struct Block {
    pub text: String,
    pub style: TextStyle,
    /// Décalage d'un élément de liste.
    pub indent: f64,
}

/// Blocs d'un texte Markdown, mise en forme en ligne retirée.
pub fn markdown(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut code = false;
    let mut joined = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            code = !code;
            joined = false;
            continue;
        }
        if code {
            out.push(Block { text: line.into(), style: TextStyle::Monospace, indent: 12.0 });
            continue;
        }
        let level = t.chars().take_while(|c| *c == '#').count();
        let block = if t.is_empty() {
            joined = false;
            continue;
        } else if (1..=6).contains(&level) && t[level..].starts_with(' ') {
            let style = if level == 1 { TextStyle::Title } else { TextStyle::Heading };
            Block { text: plain(t[level..].trim()), style, indent: 0.0 }
        } else if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            Block { text: format!("• {}", plain(rest)), style: TextStyle::Body, indent: 12.0 }
        } else if let (true, Some(last)) = (joined, out.last_mut()) {
            // La suite du même paragraphe.
            last.text = format!("{} {}", last.text, plain(t));
            continue;
        } else {
            Block { text: plain(t.trim_start_matches("> ")), style: TextStyle::Body, indent: 0.0 }
        };
        joined = block.style == TextStyle::Body;
        out.push(block);
    }
    out
}

/// Texte sans les marques de Markdown en ligne.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        // [libellé](adresse)
        if c == '[' {
            if let Some((label, end)) = rest.find("](").and_then(|m| Some((&rest[1..m], m + rest[m..].find(')')? + 1))) {
                out.push_str(&plain(label));
                rest = &rest[end..];
                continue;
            }
        }
        if !matches!(c, '*' | '`') {
            out.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Font = Font { size: 10.0, line: 14.0, bold: false, mono: false };

    #[test]
    fn text_is_measured_and_wrapped() {
        assert!((BODY.width("ab") - (5.62 + 6.12)).abs() < 1e-9);
        assert!(Font { bold: true, ..BODY }.width("ab") > BODY.width("ab"));
        let lines = BODY.wrap("un deux trois", BODY.width("un deux") + 1.0);
        assert_eq!(lines, ["un deux", "trois"]);
        assert_eq!(BODY.wrap("a\nb", 100.0), ["a", "b"]);
        // Un mot trop long est coupé, sans boucle ni ligne vide.
        assert_eq!(BODY.wrap("abc", 1.0), ["a", "b", "c"]);
        assert_eq!(BODY.wrap("", 10.0), [""]);
    }

    #[test]
    fn a_long_text_ends_with_an_ellipsis() {
        assert_eq!(BODY.fit("abc", 100.0), "abc");
        let cut = BODY.fit("abcdef", 25.0);
        assert!(cut.ends_with('…') && BODY.width(&cut) <= 25.0, "{cut}");
    }

    #[test]
    fn markdown_keeps_its_structure() {
        let b = markdown("# Titre\nUn **mot** et\n[un lien](https://x.y).\n\n- `a`\n```\nlet x;\n```");
        let texts: Vec<_> = b.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts, ["Titre", "Un mot et un lien.", "• a", "let x;"]);
        assert_eq!(b[3].style, TextStyle::Monospace);
    }
}
