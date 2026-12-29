//! Valeurs des propriétés `.nuis` et leur traduction en [`Prop`] natives.

use std::collections::HashMap;

use nativeui_platform::{
    Align, ButtonStyle, CanvasFont, Capabilities, Color, CursorShape, FontFamily, Margins, Prop,
    StackTransition, TextStyle, Tone, WidgetKind,
};

use super::{Decl, Env, StyleValue, Token};
use crate::material::{Material, MaterialTarget};

/// Propriétés reconnues, avec la [`Prop`] native qu'elles règlent.
pub const PROPERTIES: &[(&str, &str)] = &[
    ("margin", "Margins — 1 à 4 valeurs : haut droite bas gauche"),
    ("margin-top", "Margins"),
    ("margin-right", "Margins"),
    ("margin-bottom", "Margins"),
    ("margin-left", "Margins"),
    ("padding", "Padding — 1 à 4 valeurs"),
    ("padding-top", "Padding"),
    ("padding-right", "Padding"),
    ("padding-bottom", "Padding"),
    ("padding-left", "Padding"),
    ("spacing", "Spacing"),
    ("row-spacing", "RowSpacing"),
    ("column-spacing", "ColumnSpacing"),
    ("homogeneous", "Homogeneous"),
    ("min-width", "MinSize"),
    ("min-height", "MinSize"),
    ("max-width", "MaxWidth"),
    ("expand", "HExpand + VExpand : none | horizontal | vertical | both"),
    ("h-expand", "HExpand"),
    ("v-expand", "VExpand"),
    ("align", "HAlign [VAlign] : fill | start | center | end"),
    ("h-align", "HAlign"),
    ("v-align", "VAlign"),
    ("visible", "Visible"),
    ("text-style", "TextStyle : large-title | title | heading | body | caption | numeric | monospace | display | strong"),
    ("tone", "Tone : neutral | accent | success | warning | error | dim"),
    ("button-style", "ButtonStyle : standard | accent | flat | destructive | glass | link | tonal"),
    ("compact", "Compact"),
    ("wrap", "Wrap"),
    ("framed", "Framed"),
    ("icon-size", "IconSize"),
    ("material", "Material : solid | glass | clear-glass | surface | sidebar"),
    ("tint", "Tint"),
    ("background", "Background"),
    ("color", "Foreground"),
    ("border", "Border : none | <épaisseur> <couleur>"),
    ("corner-radius", "CornerRadius"),
    ("opacity", "Opacity"),
    ("translate", "Translation"),
    ("scale", "Scale"),
    ("transform-origin", "TransformOrigin"),
    ("font", "CanvasFont : monospace | ui | \"Nom\" [taille]"),
    ("font-family", "CanvasFont"),
    ("font-size", "CanvasFont"),
    ("cursor", "Cursor : default | text | pointer"),
    ("follow-end", "FollowEnd"),
    ("animated-children", "AnimatedChildren"),
    ("page-transition", "StackTransition : platform | none | crossfade | slide-forward | slide-back"),
    ("native-class", "StyleClass (classe propre au toolkit : GTK, …)"),
];

/// Propriété connue (ou personnalisée `--nom`).
pub fn known_property(name: &str) -> bool {
    name.starts_with("--") || PROPERTIES.iter().any(|(n, _)| *n == name)
}

// ── Évaluation des valeurs ──────────────────────────────────────────────

pub(crate) struct Eval<'a> {
    pub vars: &'a HashMap<&'a str, &'a [Token]>,
    pub env: &'a Env,
    depth: u32,
}

impl<'a> Eval<'a> {
    pub fn new(vars: &'a HashMap<&'a str, &'a [Token]>, env: &'a Env) -> Self {
        Self {
            vars,
            env,
            depth: 0,
        }
    }

    pub fn eval(&mut self, toks: &[Token]) -> Result<Vec<StyleValue>, String> {
        let mut out = Vec::new();
        for t in toks {
            match t {
                Token::Var(v) => {
                    let Some(val) = self.vars.get(v.as_str()).copied() else {
                        return Err(format!("variable ${v} non définie"));
                    };
                    self.depth += 1;
                    if self.depth > 16 {
                        return Err(format!("variable ${v} définie en boucle"));
                    }
                    let r = self.eval(val);
                    self.depth -= 1;
                    out.extend(r?);
                }
                Token::Comma => out.push(StyleValue::Comma),
                Token::Ident(i) => out.push(StyleValue::Ident(i.clone())),
                Token::Str(s) => out.push(StyleValue::Str(s.clone())),
                Token::Hash(h) => out.push(StyleValue::Color(hex(h)?)),
                Token::Number(n, unit) => out.push(StyleValue::Number(match unit.as_str() {
                    "" | "px" => *n,
                    "%" => n / 100.0,
                    u => {
                        return Err(format!(
                            "unité « {u} » inconnue (pixels logiques sans unité, ou %)"
                        ))
                    }
                })),
                Token::Func(name, args) => out.push(self.func(name, args)?),
            }
        }
        Ok(out)
    }

    fn func(&mut self, name: &str, args: &[Vec<Token>]) -> Result<StyleValue, String> {
        let mut vals = Vec::new();
        for a in args {
            let v = self.eval(a)?;
            if v.len() != 1 {
                return Err(format!("{name}() : un argument par virgule"));
            }
            vals.push(v.into_iter().next().unwrap());
        }
        let num = |i: usize| {
            vals.get(i)
                .and_then(|v| v.as_number())
                .ok_or_else(|| format!("{name}() : nombre attendu en argument {}", i + 1))
        };
        let env = self.env;
        let col = |i: usize| {
            vals.get(i)
                .and_then(|v| as_color(v, env))
                .ok_or_else(|| format!("{name}() : couleur attendue en argument {}", i + 1))
        };
        let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
        let alpha = |v: f64| if v <= 1.0 { byte(v * 255.0) } else { byte(v) };
        Ok(StyleValue::Color(match (name, vals.len()) {
            ("rgb", 3) => Color::rgb(byte(num(0)?), byte(num(1)?), byte(num(2)?)),
            ("rgba", 4) => Color::rgba(byte(num(0)?), byte(num(1)?), byte(num(2)?), alpha(num(3)?)),
            ("hsl", 3) => Color::hsl(num(0)?, num(1)?, num(2)?),
            ("mix", 3) => col(0)?.mix(col(1)?, num(2)?),
            ("alpha", 2) => col(0)?.with_alpha(alpha(num(1)?)),
            _ => return Err(format!("fonction {name}() inconnue ou mauvais nombre d'arguments (rgb, rgba, hsl, mix, alpha)")),
        }))
    }
}

fn hex(h: &str) -> Result<Color, String> {
    let ok = h.chars().all(|c| c.is_ascii_hexdigit());
    match h.len() {
        3 if ok => {
            let d: String = h.chars().flat_map(|c| [c, c]).collect();
            Ok(Color::hex(&d))
        }
        6 | 8 if ok => Ok(Color::hex(h)),
        _ => Err(format!(
            "couleur « #{h} » invalide (#rgb, #rrggbb ou #rrggbbaa)"
        )),
    }
}

/// Couleur d'une valeur : littérale ou nommée (`accent`, `transparent`…).
pub(crate) fn as_color(v: &StyleValue, env: &Env) -> Option<Color> {
    match v {
        StyleValue::Color(c) => Some(*c),
        StyleValue::Ident(i) => named_color(i, env),
        _ => None,
    }
}

fn named_color(name: &str, env: &Env) -> Option<Color> {
    Some(match name {
        "transparent" => Color::rgba(0, 0, 0, 0),
        "white" => Color::rgb(255, 255, 255),
        "black" => Color::rgb(0, 0, 0),
        // Accent choisi par l'utilisateur dans son système.
        "accent" => env.appearance.accent.unwrap_or(Color::hex("#3584e4")),
        _ => return None,
    })
}

// ── Traduction en Prop ──────────────────────────────────────────────────

/// Résultat du calcul du style d'un widget.
#[derive(Default)]
pub(crate) struct Computed {
    pub props: Vec<Prop>,
    pub vars: HashMap<String, Vec<StyleValue>>,
    /// (ligne, colonne, message) des valeurs refusées.
    pub errors: Vec<(u32, u32, String)>,
}

#[derive(Default)]
struct Acc {
    margin: Option<Margins>,
    padding: Option<Margins>,
    min: Option<(i32, i32)>,
    font: Option<CanvasFont>,
    props: Vec<Prop>,
}

impl Acc {
    fn put(&mut self, p: Prop) {
        let d = std::mem::discriminant(&p);
        self.props.retain(|q| std::mem::discriminant(q) != d);
        self.props.push(p);
    }
}

fn int(v: &StyleValue) -> Result<i32, String> {
    v.as_number()
        .map(|n| n.round() as i32)
        .ok_or_else(|| "nombre attendu".to_string())
}

fn one(vals: &[StyleValue]) -> Result<&StyleValue, String> {
    match vals {
        [v] => Ok(v),
        _ => Err("une seule valeur attendue".into()),
    }
}

fn ident(vals: &[StyleValue]) -> Result<&str, String> {
    one(vals)?
        .as_str()
        .ok_or_else(|| "mot-clé attendu".to_string())
}

fn boolean(vals: &[StyleValue]) -> Result<bool, String> {
    match ident(vals)? {
        "true" | "yes" | "on" => Ok(true),
        "false" | "no" | "off" => Ok(false),
        o => Err(format!("« {o} » : true ou false attendu")),
    }
}

fn color_opt(vals: &[StyleValue], env: &Env) -> Result<Option<Color>, String> {
    match one(vals)? {
        StyleValue::Ident(i) if i == "none" => Ok(None),
        v => as_color(v, env)
            .map(Some)
            .ok_or_else(|| "couleur ou none attendu".into()),
    }
}

fn sides(vals: &[StyleValue]) -> Result<Margins, String> {
    let n: Vec<i32> = vals.iter().map(int).collect::<Result<_, _>>()?;
    Ok(match n.as_slice() {
        [a] => Margins::all(*a),
        [v, h] => Margins::symmetric(*v, *h),
        [t, h, b] => Margins::new(*t, *h, *b, *h),
        [t, r, b, l] => Margins::new(*t, *r, *b, *l),
        _ => return Err("1 à 4 nombres attendus".into()),
    })
}

fn align(s: &str) -> Result<Align, String> {
    Ok(match s {
        "fill" => Align::Fill,
        "start" => Align::Start,
        "center" => Align::Center,
        "end" => Align::End,
        o => return Err(format!("« {o} » : fill, start, center ou end")),
    })
}

fn pair(vals: &[StyleValue], default_second: Option<f64>) -> Result<(f64, f64), String> {
    let n: Vec<f64> = vals
        .iter()
        .map(|v| v.as_number().ok_or("nombre attendu"))
        .collect::<Result<_, _>>()?;
    match (n.as_slice(), default_second) {
        ([a, b], _) => Ok((*a, *b)),
        ([a], Some(_)) => Ok((*a, *a)),
        _ => Err("deux nombres attendus".into()),
    }
}

fn apply_one(
    acc: &mut Acc,
    name: &str,
    vals: &[StyleValue],
    kind: WidgetKind,
    caps: &Capabilities,
    env: &Env,
) -> Result<(), String> {
    let side = |acc: &mut Option<Margins>, which: &str, v: i32| {
        let m = acc.get_or_insert(Margins::default());
        match which {
            "top" => m.top = v,
            "right" => m.right = v,
            "bottom" => m.bottom = v,
            _ => m.left = v,
        }
    };
    match name {
        "margin" => acc.margin = Some(sides(vals)?),
        "padding" => acc.padding = Some(sides(vals)?),
        n if n.starts_with("margin-") => side(&mut acc.margin, &n[7..], int(one(vals)?)?),
        n if n.starts_with("padding-") => side(&mut acc.padding, &n[8..], int(one(vals)?)?),
        "spacing" => acc.put(Prop::Spacing(int(one(vals)?)?)),
        "row-spacing" => acc.put(Prop::RowSpacing(int(one(vals)?)?)),
        "column-spacing" => acc.put(Prop::ColumnSpacing(int(one(vals)?)?)),
        "homogeneous" => acc.put(Prop::Homogeneous(boolean(vals)?)),
        "min-width" => acc.min.get_or_insert((-1, -1)).0 = int(one(vals)?)?,
        "min-height" => acc.min.get_or_insert((-1, -1)).1 = int(one(vals)?)?,
        "max-width" => acc.put(Prop::MaxWidth(match one(vals)? {
            StyleValue::Ident(i) if i == "none" => -1,
            v => int(v)?,
        })),
        "expand" => {
            let (h, v) = match ident(vals)? {
                "none" => (false, false),
                "horizontal" => (true, false),
                "vertical" => (false, true),
                "both" => (true, true),
                o => return Err(format!("« {o} » : none, horizontal, vertical ou both")),
            };
            acc.put(Prop::HExpand(h));
            acc.put(Prop::VExpand(v));
        }
        "h-expand" => acc.put(Prop::HExpand(boolean(vals)?)),
        "v-expand" => acc.put(Prop::VExpand(boolean(vals)?)),
        "align" => {
            let words: Vec<&str> = vals
                .iter()
                .map(|v| v.as_str().ok_or("mot-clé attendu"))
                .collect::<Result<_, _>>()?;
            let (h, v) = match words.as_slice() {
                [a] => (align(a)?, align(a)?),
                [a, b] => (align(a)?, align(b)?),
                _ => return Err("1 ou 2 alignements attendus".into()),
            };
            acc.put(Prop::HAlign(h));
            acc.put(Prop::VAlign(v));
        }
        "h-align" => acc.put(Prop::HAlign(align(ident(vals)?)?)),
        "v-align" => acc.put(Prop::VAlign(align(ident(vals)?)?)),
        "visible" => acc.put(Prop::Visible(boolean(vals)?)),
        "text-style" => acc.put(Prop::TextStyle(match ident(vals)? {
            "large-title" => TextStyle::LargeTitle,
            "title" => TextStyle::Title,
            "heading" => TextStyle::Heading,
            "body" => TextStyle::Body,
            "caption" => TextStyle::Caption,
            "numeric" => TextStyle::Numeric,
            "monospace" => TextStyle::Monospace,
            "display" => TextStyle::Display,
            "strong" => TextStyle::Strong,
            o => return Err(format!("style de texte « {o} » inconnu")),
        })),
        "tone" => acc.put(Prop::Tone(tone(ident(vals)?)?)),
        "button-style" => acc.put(Prop::ButtonStyle(match ident(vals)? {
            "standard" => ButtonStyle::Standard,
            "accent" => ButtonStyle::Accent,
            "flat" => ButtonStyle::Flat,
            "destructive" => ButtonStyle::Destructive,
            "glass" => ButtonStyle::Glass,
            "link" => ButtonStyle::Link,
            "tonal" => ButtonStyle::Tonal,
            o => return Err(format!("style de bouton « {o} » inconnu")),
        })),
        "compact" => acc.put(Prop::Compact(boolean(vals)?)),
        "wrap" => acc.put(Prop::Wrap(boolean(vals)?)),
        "framed" => acc.put(Prop::Framed(boolean(vals)?)),
        "icon-size" => acc.put(Prop::IconSize(int(one(vals)?)?)),
        "material" => {
            let m = match ident(vals)? {
                "solid" | "none" => Material::Solid,
                "glass" => Material::Glass,
                "clear-glass" => Material::ClearGlass,
                "surface" => Material::Surface,
                "sidebar" => Material::Sidebar,
                o => return Err(format!("matériau « {o} » inconnu")),
            };
            let target = if kind == WidgetKind::Window {
                MaterialTarget::Window
            } else {
                MaterialTarget::Surface
            };
            acc.put(Prop::Material(m.resolve(caps, target)));
        }
        "tint" => acc.put(Prop::Tint(color_opt(vals, env)?)),
        "background" => acc.put(Prop::Background(color_opt(vals, env)?)),
        "color" => acc.put(Prop::Foreground(color_opt(vals, env)?)),
        "border" => {
            let bad = || "none ou <épaisseur> <couleur> attendu".to_string();
            acc.put(Prop::Border(match vals {
                [StyleValue::Ident(i)] if i == "none" => None,
                [StyleValue::Number(w), c] | [c, StyleValue::Number(w)] => {
                    Some((as_color(c, env).ok_or_else(bad)?, w.round() as i32))
                }
                [c] => Some((as_color(c, env).ok_or_else(bad)?, 1)),
                _ => return Err(bad()),
            }))
        }
        "corner-radius" => acc.put(Prop::CornerRadius(int(one(vals)?)?)),
        "opacity" => acc.put(Prop::Opacity(
            one(vals)?
                .as_number()
                .ok_or("nombre attendu")?
                .clamp(0.0, 1.0),
        )),
        "translate" => {
            let (x, y) = pair(vals, None)?;
            acc.put(Prop::Translation { x, y });
        }
        "scale" => {
            let (x, y) = pair(vals, Some(1.0))?;
            acc.put(Prop::Scale { x, y });
        }
        "transform-origin" => {
            let (x, y) = pair(vals, None)?;
            acc.put(Prop::TransformOrigin { x, y });
        }
        "font" | "font-family" | "font-size" => {
            let f = acc.font.get_or_insert_with(CanvasFont::default);
            for v in vals {
                match v {
                    StyleValue::Number(n) if name != "font-family" => f.size = *n as f32,
                    StyleValue::Ident(i) if i == "monospace" && name != "font-size" => {
                        f.family = FontFamily::Monospace
                    }
                    StyleValue::Ident(i) if i == "ui" && name != "font-size" => {
                        f.family = FontFamily::Ui
                    }
                    StyleValue::Str(s) if name != "font-size" => {
                        f.family = FontFamily::Named(s.clone())
                    }
                    _ => return Err("police : monospace, ui ou \"Nom\", puis une taille".into()),
                }
            }
        }
        "cursor" => acc.put(Prop::Cursor(match ident(vals)? {
            "default" => CursorShape::Default,
            "text" => CursorShape::Text,
            "pointer" => CursorShape::Pointer,
            o => return Err(format!("pointeur « {o} » inconnu")),
        })),
        "follow-end" => acc.put(Prop::FollowEnd(boolean(vals)?)),
        "animated-children" => acc.put(Prop::AnimatedChildren(boolean(vals)?)),
        "page-transition" => acc.put(Prop::StackTransition(match ident(vals)? {
            "platform" => StackTransition::Platform,
            "none" => StackTransition::None,
            "crossfade" => StackTransition::Crossfade,
            "slide-forward" => StackTransition::SlideForward,
            "slide-back" => StackTransition::SlideBack,
            o => return Err(format!("transition « {o} » inconnue")),
        })),
        "native-class" => {
            for v in vals {
                acc.props.push(Prop::StyleClass(
                    v.as_str().ok_or("nom de classe attendu")?.to_string(),
                ));
            }
        }
        o => return Err(format!("propriété inconnue « {o} »")),
    }
    Ok(())
}

pub(crate) fn tone(s: &str) -> Result<Tone, String> {
    Ok(match s {
        "neutral" => Tone::Neutral,
        "accent" => Tone::Accent,
        "success" => Tone::Success,
        "warning" => Tone::Warning,
        "error" => Tone::Error,
        "dim" => Tone::Dim,
        o => return Err(format!("ton « {o} » inconnu")),
    })
}

/// Calcule les propriétés natives d'un widget à partir de ses déclarations
/// (dans l'ordre de la cascade : la dernière l'emporte).
pub(crate) fn compute_props(
    decls: &[&Decl],
    ev: &mut Eval,
    kind: WidgetKind,
    caps: &Capabilities,
) -> Computed {
    let mut out = Computed::default();
    let mut acc = Acc::default();
    for d in decls {
        let vals = match ev.eval(&d.value) {
            Ok(v) => v,
            Err(e) => {
                out.errors
                    .push((d.line, d.col, format!("{} : {e}", d.name)));
                continue;
            }
        };
        if d.name.starts_with("--") {
            let vals = vals
                .into_iter()
                .map(|v| as_color(&v, ev.env).map(StyleValue::Color).unwrap_or(v))
                .collect();
            out.vars.insert(d.name.clone(), vals);
            continue;
        }
        if let Err(e) = apply_one(&mut acc, &d.name, &vals, kind, caps, ev.env) {
            out.errors
                .push((d.line, d.col, format!("{} : {e}", d.name)));
        }
    }
    if let Some(m) = acc.margin {
        acc.put(Prop::Margins(m));
    }
    if let Some(m) = acc.padding {
        acc.put(Prop::Padding(m));
    }
    if let Some((width, height)) = acc.min {
        acc.put(Prop::MinSize { width, height });
    }
    if let Some(f) = acc.font.take() {
        acc.put(Prop::CanvasFont(f));
    }
    out.props = acc.props;
    out
}

/// Valeur rendue à un widget quand plus aucune règle ne règle la propriété
/// (rechargement à chaud). `None` : pas de valeur neutre sûre, la dernière
/// valeur reste jusqu'au prochain lancement.
pub(crate) fn neutral(p: &Prop) -> Option<Prop> {
    Some(match p {
        Prop::Margins(_) => Prop::Margins(Margins::default()),
        Prop::Padding(_) => Prop::Padding(Margins::default()),
        Prop::Background(_) => Prop::Background(None),
        Prop::Foreground(_) => Prop::Foreground(None),
        Prop::Border(_) => Prop::Border(None),
        Prop::Tint(_) => Prop::Tint(None),
        Prop::Opacity(_) => Prop::Opacity(1.0),
        Prop::Translation { .. } => Prop::Translation { x: 0.0, y: 0.0 },
        Prop::Scale { .. } => Prop::Scale { x: 1.0, y: 1.0 },
        Prop::Visible(_) => Prop::Visible(true),
        Prop::MinSize { .. } => Prop::MinSize {
            width: -1,
            height: -1,
        },
        Prop::MaxWidth(_) => Prop::MaxWidth(-1),
        Prop::TextStyle(_) => Prop::TextStyle(TextStyle::Body),
        Prop::Tone(_) => Prop::Tone(Tone::Neutral),
        Prop::ButtonStyle(_) => Prop::ButtonStyle(ButtonStyle::Standard),
        Prop::HExpand(_) => Prop::HExpand(false),
        Prop::VExpand(_) => Prop::VExpand(false),
        Prop::HAlign(_) => Prop::HAlign(Align::Fill),
        Prop::VAlign(_) => Prop::VAlign(Align::Fill),
        Prop::Cursor(_) => Prop::Cursor(CursorShape::Default),
        _ => return None,
    })
}
