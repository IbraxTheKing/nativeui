//! Image de l'aperçu : une suite de tracés simples, qu'un éditeur dessine
//! avec ses propres moyens ou reçoit en SVG.

use std::fmt::Write;

use nativeui_platform::{Color, PathSeg, StandardIcon};
use serde_json::{json, Value};

use super::text::Font;

/// Rectangle, en pixels logiques.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    /// Gauche.
    pub x: f64,
    /// Haut.
    pub y: f64,
    /// Largeur.
    pub w: f64,
    /// Hauteur.
    pub h: f64,
}

impl Rect {
    pub(super) const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// Le point est-il dedans ?
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    /// Partie commune.
    pub(super) fn cut(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (r, b) = ((self.x + self.w).min(o.x + o.w), (self.y + self.h).min(o.y + o.h));
        Rect::new(x, y, (r - x).max(0.0), (b - y).max(0.0))
    }

    /// Retiré de `dx` de chaque côté, `dy` en haut et en bas.
    pub(super) fn inset(&self, dx: f64, dy: f64) -> Rect {
        Rect::new(self.x + dx, self.y + dy, (self.w - 2.0 * dx).max(0.0), (self.h - 2.0 * dy).max(0.0))
    }

    /// Même milieu, autre taille.
    pub(super) fn centered(&self, w: f64, h: f64) -> Rect {
        Rect::new(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h)
    }

    pub(super) fn middle(&self) -> f64 {
        self.y + self.h / 2.0
    }
}

/// Tracé.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum Op {
    /// Rectangle, plein, entouré ou les deux.
    Rect {
        /// Place.
        rect: Rect,
        /// Rayon des coins.
        radius: f64,
        /// Fond.
        fill: Option<Color>,
        /// Contour et son épaisseur, à l'intérieur du rectangle.
        stroke: Option<(Color, f64)>,
        /// Contour en tirets.
        dashed: bool,
    },
    /// Texte sur une ligne.
    Text {
        /// Point d'ancrage ; `y` est le milieu de la ligne.
        x: f64,
        /// Voir `x`.
        y: f64,
        /// Texte.
        text: String,
        /// Police.
        font: Font,
        /// Couleur.
        color: Color,
        /// 0 : commence en `x` ; 0,5 : centré ; 1 : finit en `x`.
        align: f64,
    },
    /// Icône standard, dans un carré.
    Icon {
        /// Place.
        rect: Rect,
        /// Icône.
        icon: StandardIcon,
        /// Couleur.
        color: Color,
    },
    /// La suite ne dépasse pas ce rectangle, jusqu'au `Unclip` correspondant.
    Clip(Rect),
    /// Fin du dernier `Clip`.
    Unclip,
}

/// Image de l'aperçu.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Scene {
    /// Largeur.
    pub width: f64,
    /// Hauteur.
    pub height: f64,
    /// Tracés, du fond vers l'avant.
    pub ops: Vec<Op>,
}

fn color(c: Color) -> String {
    if c.a == 255 { c.to_hex() } else { format!("{}{:02x}", c.to_hex(), c.a) }
}

/// Au centième : un message plus court, sans différence visible.
fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn frame(r: &Rect) -> Value {
    json!([round(r.x), round(r.y), round(r.w), round(r.h)])
}

impl Scene {
    /// La scène en JSON. Format : `docs/architecture/outils.md`.
    pub fn to_json(&self) -> Value {
        let ops: Vec<Value> = self
            .ops
            .iter()
            .map(|op| match op {
                Op::Rect { rect, radius, fill, stroke, dashed } => {
                    let mut v = json!({"op": "rect", "rect": frame(rect), "radius": round(*radius)});
                    if let Some(f) = fill {
                        v["fill"] = json!(color(*f));
                    }
                    if let Some((c, w)) = stroke {
                        v["stroke"] = json!(color(*c));
                        v["strokeWidth"] = json!(w);
                    }
                    if *dashed {
                        v["dashed"] = json!(true);
                    }
                    v
                }
                Op::Text { x, y, text, font, color: c, align } => json!({
                    "op": "text", "x": round(*x), "y": round(*y), "text": text, "size": font.size,
                    "bold": font.bold, "mono": font.mono, "color": color(*c), "align": align,
                }),
                Op::Icon { rect, icon, color: c } => json!({"op": "icon", "rect": frame(rect), "icon": icon.name(), "color": color(*c)}),
                Op::Clip(r) => json!({"op": "clip", "rect": frame(r)}),
                Op::Unclip => json!({"op": "unclip"}),
            })
            .collect();
        json!({"width": round(self.width), "height": round(self.height), "ops": ops})
    }

    /// La scène en SVG.
    pub fn to_svg(&self) -> String {
        let (w, h) = (round(self.width), round(self.height));
        let mut o = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"Inter, sans-serif\">\n");
        // Un rectangle entouré est tracé sur le milieu de son contour.
        let attrs = |r: &Rect| format!("x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"", round(r.x), round(r.y), round(r.w), round(r.h));
        for (i, op) in self.ops.iter().enumerate() {
            // Écrire dans une chaîne n'échoue pas.
            let _ = match op {
                Op::Rect { rect, radius, fill, stroke, dashed } => {
                    let line = stroke.map_or(0.0, |s| s.1);
                    let r = rect.inset(line / 2.0, line / 2.0);
                    let mut s = format!("<rect {} rx=\"{}\" fill=\"{}\"", attrs(&r), round((radius - line / 2.0).max(0.0)), fill.map_or("none".into(), color));
                    if let Some((c, w)) = stroke {
                        s += &format!(" stroke=\"{}\" stroke-width=\"{w}\"", color(*c));
                    }
                    if *dashed {
                        s += " stroke-dasharray=\"4 3\"";
                    }
                    writeln!(o, "{s}/>")
                }
                Op::Text { x, y, text, font, color: c, align } => {
                    let anchor = if *align < 0.25 { "start" } else if *align > 0.75 { "end" } else { "middle" };
                    let family = if font.mono { " font-family=\"monospace\"" } else { "" };
                    let weight = if font.bold { 600 } else { 400 };
                    let text = crate::document::escape_text(text);
                    writeln!(o, "<text x=\"{}\" y=\"{}\" font-size=\"{}\" font-weight=\"{weight}\"{family} text-anchor=\"{anchor}\" fill=\"{}\" xml:space=\"preserve\">{text}</text>", round(*x), round(y + font.size * 0.36), font.size, color(*c))
                }
                Op::Icon { rect, icon, color: c } => {
                    let mut d = String::new();
                    for s in icon.bundled_shape().segs {
                        d += &match s {
                            PathSeg::MoveTo(p) => format!("M{} {}", p.x, p.y),
                            PathSeg::LineTo(p) => format!("L{} {}", p.x, p.y),
                            PathSeg::CubicTo(a, b, p) => format!("C{} {} {} {} {} {}", a.x, a.y, b.x, b.y, p.x, p.y),
                            PathSeg::Close => "Z".into(),
                        };
                    }
                    writeln!(o, "<path transform=\"translate({} {}) scale({})\" d=\"{d}\" fill=\"{}\"/>", round(rect.x), round(rect.y), rect.w / 256.0, color(*c))
                }
                Op::Clip(r) => writeln!(o, "<clipPath id=\"c{i}\"><rect {}/></clipPath><g clip-path=\"url(#c{i})\">", attrs(r)),
                Op::Unclip => writeln!(o, "</g>"),
            };
        }
        o + "</svg>\n"
    }
}
