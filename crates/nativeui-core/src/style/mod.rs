//! Feuilles de style NativeUI (`.nuis`).
//!
//! Un style ne dessine rien : il **règle des propriétés natives** ([`Prop`](nativeui_platform::Prop))
//! que chaque backend applique à ses propres contrôles (marges, espacement,
//! typographie du système, ton sémantique, couleurs, matériau…). Une
//! propriété sans équivalent sur un OS y est ignorée, comme toute `Prop`.
//!
//! Cascade : les règles s'appliquent par spécificité (`#nom` > `.classe` >
//! `Type`) puis par ordre (couches dans l'ordre d'ajout, règles dans l'ordre
//! du fichier) ; le style en ligne d'une vue passe après. Une propriété
//! réglée par le code (`label.set_tone(…)`) l'emporte toujours sur le style,
//! comme un attribut explicite.

mod parse;
mod props;

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use nativeui_platform::{Appearance, Color, ColorScheme, Orientation, Platform, WidgetKind};

pub use props::{known_property, PROPERTIES};
pub(crate) use props::{compute_props, neutral, Eval};

/// Erreur de lecture d'une feuille de style ou d'une vue.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleError {
    /// Fichier fautif.
    pub file: Option<PathBuf>,
    /// Ligne, à partir de 1.
    pub line: u32,
    /// Colonne, à partir de 1.
    pub col: u32,
    /// Explication.
    pub message: String,
}

impl fmt::Display for StyleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.file {
            Some(p) => write!(f, "{}:{}:{}: {}", p.display(), self.line, self.col, self.message),
            None => write!(f, "{}:{}: {}", self.line, self.col, self.message),
        }
    }
}

impl std::error::Error for StyleError {}

/// Élément brut d'une valeur, avant résolution des variables.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Token {
    Ident(String),
    Hash(String),
    Var(String),
    Number(f64, String),
    Str(String),
    Func(String, Vec<Vec<Token>>),
    Comma,
}

/// Valeur résolue d'une propriété (lue par l'application pour les
/// propriétés personnalisées `--nom`, voir [`crate::Context::style_var`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum StyleValue {
    /// Nombre.
    Number(f64),
    /// Couleur.
    Color(Color),
    /// Mot-clé.
    Ident(String),
    /// Texte entre guillemets.
    Str(String),
    /// Séparateur `,` d'une liste.
    Comma,
}

impl StyleValue {
    /// La couleur, si c'en est une.
    pub fn as_color(&self) -> Option<Color> {
        match self {
            StyleValue::Color(c) => Some(*c),
            _ => None,
        }
    }
    /// Le nombre, si c'en est un.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            StyleValue::Number(n) => Some(*n),
            _ => None,
        }
    }
    /// Le texte ou le mot-clé.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            StyleValue::Ident(s) | StyleValue::Str(s) => Some(s),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Condition {
    Platform(Vec<Platform>),
    Dark(bool),
    HighContrast(bool),
    ReducedMotion(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Combinator {
    Descendant,
    Child,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Compound {
    pub kind: Option<String>,
    pub name: Option<String>,
    pub classes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Selector {
    /// De gauche à droite ; le combinateur relie la partie à la précédente.
    pub parts: Vec<(Combinator, Compound)>,
}

/// Déclaration `nom: valeur`.
#[derive(Clone, Debug, PartialEq)]
pub struct Decl {
    /// Nom de la propriété.
    pub name: String,
    pub(crate) value: Vec<Token>,
    /// Ligne.
    pub line: u32,
    /// Colonne.
    pub col: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct Rule {
    pub selectors: Vec<Selector>,
    pub decls: Vec<Decl>,
    pub conds: Rc<Vec<Condition>>,
    pub order: usize,
    #[allow(dead_code)]
    pub line: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct VarDecl {
    pub name: String,
    pub value: Vec<Token>,
    pub conds: Rc<Vec<Condition>>,
    #[allow(dead_code)]
    pub line: u32,
}

/// Ce qu'un thème dit de lui : le bloc `@theme` d'une feuille `.nuis`.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ThemeInfo {
    /// Nom montré à l'utilisateur.
    pub name: String,
    /// Auteur.
    pub author: Option<String>,
    /// Version du thème.
    pub version: Option<String>,
    /// Clair ou sombre, si le thème n'est fait que pour l'un des deux.
    pub scheme: Option<ColorScheme>,
    /// Couleur d'accent.
    pub accent: Option<Color>,
}

pub(crate) fn next_watch() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Couche du thème choisi par l'utilisateur : toujours après les autres.
pub const THEME_LAYER: &str = "nativeui-theme";

/// Feuille de style `.nuis` analysée.
#[derive(Clone, Debug, Default)]
pub struct StyleSheet {
    pub(crate) rules: Vec<Rule>,
    pub(crate) vars: Vec<VarDecl>,
    pub(crate) theme: Option<ThemeInfo>,
    /// Surveillance de fichier qui a posé cette feuille.
    pub(crate) watch: Option<u64>,
    pub(crate) file: Option<PathBuf>,
}

impl StyleSheet {
    /// Analyse une feuille. Les propriétés inconnues sont refusées ici, pour
    /// qu'une faute de frappe se voie tout de suite.
    pub fn parse(src: &str) -> Result<StyleSheet, StyleError> {
        let sheet = parse::parse(src)?;
        for r in &sheet.rules {
            check_decls(&r.decls)?;
        }
        Ok(sheet)
    }

    /// Lit et analyse un fichier `.nuis`.
    pub fn load(path: impl Into<PathBuf>) -> Result<StyleSheet, StyleError> {
        let path = path.into();
        let src = std::fs::read_to_string(&path).map_err(|e| StyleError {
            file: Some(path.clone()),
            line: 0,
            col: 0,
            message: format!("lecture impossible : {e}"),
        })?;
        Self::parse_file(&src, path)
    }

    /// Analyse un texte en indiquant son fichier d'origine (messages
    /// d'erreur, rechargement à chaud).
    pub fn parse_file(src: &str, path: impl Into<PathBuf>) -> Result<StyleSheet, StyleError> {
        let path = path.into();
        let mut s = Self::parse(src).map_err(|mut e| {
            e.file = Some(path.clone());
            e
        })?;
        s.file = Some(path);
        Ok(s)
    }

    /// Fichier d'origine.
    pub fn file(&self) -> Option<&std::path::Path> {
        self.file.as_deref()
    }

    /// Le bloc `@theme`, si la feuille est un thème.
    pub fn theme(&self) -> Option<&ThemeInfo> {
        self.theme.as_ref()
    }

    /// Nombre de règles.
    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }
}

fn check_decls(decls: &[Decl]) -> Result<(), StyleError> {
    for d in decls {
        if !known_property(&d.name) {
            return Err(StyleError {
                file: None,
                line: d.line,
                col: d.col,
                message: format!("propriété inconnue « {} »", d.name),
            });
        }
    }
    Ok(())
}

/// Style en ligne (`style="margin: 4; tone: dim"`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InlineStyle {
    pub(crate) decls: Vec<Decl>,
}

impl InlineStyle {
    /// Lit des déclarations (`margin: 8; tone: dim`).
    pub fn parse(src: &str) -> Result<InlineStyle, StyleError> {
        let decls = parse::parse_inline(src)?;
        check_decls(&decls)?;
        Ok(InlineStyle { decls })
    }
}

/// Ce dont dépendent les blocs conditionnels et les couleurs `accent`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Env {
    pub platform: Platform,
    pub appearance: Appearance,
}

impl Condition {
    fn holds(&self, env: &Env) -> bool {
        match self {
            Condition::Platform(p) => p.contains(&env.platform),
            Condition::Dark(d) => env.appearance.dark == *d,
            Condition::HighContrast(v) => env.appearance.high_contrast == *v,
            Condition::ReducedMotion(v) => env.appearance.reduced_motion == *v,
        }
    }
}

pub(crate) fn conds_hold(conds: &[Condition], env: &Env) -> bool {
    conds.iter().all(|c| c.holds(env))
}

/// Noms de type d'un widget dans les sélecteurs et les vues.
pub fn kind_names(kind: WidgetKind) -> &'static [&'static str] {
    use WidgetKind as K;
    match kind {
        K::Window => &["Window"],
        K::Box(Orientation::Vertical) => &["VBox", "Box"],
        K::Box(Orientation::Horizontal) => &["HBox", "Box"],
        K::Grid => &["Grid"],
        K::Card => &["Card"],
        K::ScrollArea => &["ScrollArea"],
        K::Stack => &["Stack"],
        K::Label => &["Label"],
        K::Badge => &["Badge"],
        K::Button => &["Button"],
        K::LineEdit => &["LineEdit", "TextField"],
        K::PasswordField => &["PasswordField", "TextField"],
        K::SearchField => &["SearchField", "TextField"],
        K::Switch => &["Switch"],
        K::ProgressBar => &["ProgressBar"],
        K::Icon => &["Icon"],
        K::TextEdit => &["TextEdit"],
        K::Image => &["Image"],
        K::ComboBox => &["ComboBox"],
        K::Segmented => &["Segmented"],
        K::ItemList => &["List"],
        K::Separator => &["Separator"],
        K::Splitter(Orientation::Horizontal) => &["HSplitter", "Splitter"],
        K::Splitter(Orientation::Vertical) => &["VSplitter", "Splitter"],
        K::TabView => &["Tabs"],
        K::Canvas => &["Canvas"],
        K::Native => &["Native"],
        K::Spacer => &["Spacer"],
        K::Slider => &["Slider"],
        K::NumberField => &["NumberField"],
        K::CheckBox => &["CheckBox"],
        K::DatePicker => &["DatePicker"],
        K::Expander => &["Expander"],
        K::Tree => &["Tree"],
        K::Flow => &["Flow"],
        K::Overlay => &["Overlay"],
        K::InfoBar => &["InfoBar"],
        K::Spinner => &["Spinner"],
        K::Dialog => &["Dialog"],
        K::Popover => &["Popover"],
        K::RichText => &["RichText", "Label"],
    }
}

/// Ce que le moteur sait d'un widget pour la correspondance des sélecteurs.
pub(crate) trait StyleTree {
    fn kind(&self, id: u64) -> Option<WidgetKind>;
    fn name(&self, id: u64) -> Option<&str>;
    fn has_class(&self, id: u64, class: &str) -> bool;
    fn parent(&self, id: u64) -> Option<u64>;
}

impl Compound {
    fn matches(&self, t: &dyn StyleTree, id: u64) -> bool {
        if let Some(k) = &self.kind {
            match t.kind(id) {
                Some(kind) if kind_names(kind).contains(&k.as_str()) => {}
                _ => return false,
            }
        }
        if let Some(n) = &self.name {
            if t.name(id) != Some(n.as_str()) {
                return false;
            }
        }
        self.classes.iter().all(|c| t.has_class(id, c))
    }
}

impl Selector {
    pub(crate) fn matches(&self, t: &dyn StyleTree, id: u64) -> bool {
        Self::match_from(&self.parts, t, id)
    }

    fn match_from(parts: &[(Combinator, Compound)], t: &dyn StyleTree, id: u64) -> bool {
        let Some(((comb, last), rest)) = parts.split_last() else { return true };
        if !last.matches(t, id) {
            return false;
        }
        if rest.is_empty() {
            return true;
        }
        match comb {
            Combinator::Child => t.parent(id).is_some_and(|p| Self::match_from(rest, t, p)),
            Combinator::Descendant => {
                let mut cur = t.parent(id);
                while let Some(p) = cur {
                    if Self::match_from(rest, t, p) {
                        return true;
                    }
                    cur = t.parent(p);
                }
                false
            }
        }
    }

    /// (noms, classes, types).
    pub(crate) fn specificity(&self) -> (u32, u32, u32) {
        let mut s = (0, 0, 0);
        for (_, c) in &self.parts {
            s.0 += c.name.is_some() as u32;
            s.1 += c.classes.len() as u32;
            s.2 += c.kind.is_some() as u32;
        }
        s
    }
}

/// Déclarations retenues pour un widget, de la plus faible à la plus forte.
pub(crate) fn cascade<'a>(
    sheets: &'a [(String, Rc<StyleSheet>)],
    inline: Option<&'a InlineStyle>,
    t: &dyn StyleTree,
    id: u64,
    env: &Env,
) -> Vec<&'a Decl> {
    type Hit<'r> = ((u32, u32, u32), usize, usize, &'r Rule);
    let mut hits: Vec<Hit<'a>> = Vec::new();
    for (layer, (_, sheet)) in sheets.iter().enumerate() {
        for r in &sheet.rules {
            if !conds_hold(&r.conds, env) {
                continue;
            }
            let best = r.selectors.iter().filter(|s| s.matches(t, id)).map(|s| s.specificity()).max();
            if let Some(spec) = best {
                hits.push((spec, layer, r.order, r));
            }
        }
    }
    hits.sort_by_key(|h| (h.0, h.1, h.2));
    let mut out: Vec<&Decl> = hits.iter().flat_map(|h| h.3.decls.iter()).collect();
    if let Some(i) = inline {
        out.extend(i.decls.iter());
    }
    out
}

/// Variables visibles (`$nom`) : la dernière définition dont les
/// conditions sont remplies l'emporte, toutes couches confondues.
pub(crate) fn variables<'a>(sheets: &'a [(String, Rc<StyleSheet>)], env: &Env) -> HashMap<&'a str, &'a [Token]> {
    let mut m = HashMap::new();
    for (_, s) in sheets {
        for v in &s.vars {
            if conds_hold(&v.conds, env) {
                m.insert(v.name.as_str(), v.value.as_slice());
            }
        }
    }
    m
}

#[cfg(test)]
mod tests;
