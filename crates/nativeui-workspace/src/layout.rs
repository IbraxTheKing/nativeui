//! Disposition enregistrée, en texte lisible.

use std::fmt;
use std::str::FromStr;

/// Première ligne du format : le numéro change si une ancienne version ne peut
/// plus lire les fichiers écrits.
const HEAD: &str = "nativeui-workspace 1";

/// Un côté de l'espace de travail.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PanelLayout {
    /// Largeur ou hauteur, en pixels logiques ; `0` : ne pas la changer.
    pub size: i32,
    /// Le côté est-il montré ?
    pub visible: bool,
    /// Panneau affiché.
    pub current: Option<String>,
}

/// Disposition d'un [`Workspace`](crate::Workspace).
///
/// `to_string` et `parse` la convertissent en texte, à ranger où
/// l'application garde ses réglages. Une ligne inconnue est ignorée : un
/// fichier écrit par une version plus récente se lit encore.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Layout {
    /// Panneaux de gauche.
    pub left: PanelLayout,
    /// Panneaux de droite.
    pub right: PanelLayout,
    /// Panneaux du bas.
    pub bottom: PanelLayout,
    /// Documents ouverts, dans l'ordre des onglets.
    pub documents: Vec<String>,
    /// Document affiché.
    pub current: Option<String>,
}

/// Le texte n'est pas une disposition lisible.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LayoutError {
    line: usize,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "disposition illisible, ligne {}", self.line)
    }
}

impl std::error::Error for LayoutError {}

/// Un identifiant tient sur une ligne, quoi qu'il contienne.
fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('r') => '\r',
                Some(c) => c,
                None => '\\',
            },
            c => c,
        });
    }
    out
}

impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{HEAD}")?;
        for (name, p) in [("left", &self.left), ("right", &self.right), ("bottom", &self.bottom)] {
            write!(f, "{name} {} {}", p.size, if p.visible { "shown" } else { "hidden" })?;
            match &p.current {
                Some(id) => writeln!(f, " {}", escape(id))?,
                None => writeln!(f)?,
            }
        }
        for d in &self.documents {
            writeln!(f, "open {}", escape(d))?;
        }
        if let Some(id) = &self.current {
            writeln!(f, "current {}", escape(id))?;
        }
        Ok(())
    }
}

impl FromStr for Layout {
    type Err = LayoutError;

    fn from_str(s: &str) -> Result<Self, LayoutError> {
        let mut lines = s.lines().enumerate();
        if lines.next().map(|l| l.1.trim_end()) != Some(HEAD) {
            return Err(LayoutError { line: 1 });
        }
        let mut out = Layout::default();
        for (n, line) in lines {
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            let side = match word {
                "left" => &mut out.left,
                "right" => &mut out.right,
                "bottom" => &mut out.bottom,
                "open" => {
                    out.documents.push(unescape(rest));
                    continue;
                }
                "current" => {
                    out.current = Some(unescape(rest));
                    continue;
                }
                _ => continue,
            };
            let mut parts = rest.splitn(3, ' ');
            let size = parts.next().and_then(|v| v.parse().ok());
            let visible = parts.next().and_then(|v| match v {
                "shown" => Some(true),
                "hidden" => Some(false),
                _ => None,
            });
            let (Some(size), Some(visible)) = (size, visible) else { return Err(LayoutError { line: n + 1 }) };
            *side = PanelLayout { size, visible, current: parts.next().map(unescape) };
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_identifier_survives_the_round_trip() {
        let l = Layout {
            left: PanelLayout { size: 240, visible: true, current: Some("fichiers récents".into()) },
            right: PanelLayout { size: 1, visible: false, current: Some(String::new()) },
            bottom: PanelLayout::default(),
            documents: vec!["C:\\new\\r.txt".into(), "a\nb".into(), " espace ".into(), String::new()],
            current: Some("a\nb".into()),
        };
        assert_eq!(l.to_string().parse(), Ok(l));
    }

    #[test]
    fn unreadable_text_is_an_error_and_unknown_lines_are_not() {
        assert!("".parse::<Layout>().is_err());
        assert!("nativeui-workspace 2\n".parse::<Layout>().is_err());
        assert_eq!("nativeui-workspace 1\nleft grand\n".parse::<Layout>(), Err(LayoutError { line: 2 }));
        assert_eq!("nativeui-workspace 1\ntop 10 shown\n\n".parse(), Ok(Layout::default()));
    }
}
