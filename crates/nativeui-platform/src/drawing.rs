//! Dessin vectoriel d'un [`WidgetKind::Canvas`](crate::WidgetKind) : chemins,
//! dégradés, textes positionnés et découpes, ajoutés aux [`DrawOp`] du canvas.
//!
//! Le métier décrit **quoi** dessiner (chemins, textes) en pixels logiques ;
//! chaque backend le rastérise avec l'API 2D du système : cairo + Pango
//! (GTK), Direct2D + DirectWrite sur une surface Composition (WinUI 3), Core
//! Graphics + Core Text (AppKit). Rien n'est dessiné par une bibliothèque
//! maison : le texte d'un graphique a la police et l'anticrénelage de l'OS.
//!
//! Les arcs sont convertis en courbes de Bézier cubiques par les
//! constructeurs : un backend ne connaît que `MoveTo`, `LineTo`, `CubicTo` et
//! `Close`.

use crate::{Color, DrawOp};

/// Point, en pixels logiques.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[allow(missing_docs)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    /// Construit un point.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Rectangle, en pixels logiques ; `(x, y)` est le coin haut gauche.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[allow(missing_docs)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Construit un rectangle.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    /// Le point est-il dans le rectangle ?
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.y >= self.y && p.x <= self.x + self.width && p.y <= self.y + self.height
    }
    /// Centre du rectangle.
    pub fn center(&self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }
}

/// Étape d'un tracé.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathSeg {
    /// Lève le crayon et le pose au point donné.
    MoveTo(Point),
    /// Droite jusqu'au point donné.
    LineTo(Point),
    /// Courbe de Bézier : deux points de contrôle, puis l'arrivée.
    CubicTo(Point, Point, Point),
    /// Revient au début du sous-tracé.
    Close,
}

/// Chemin : suite de segments (sous-chemins séparés par `MoveTo`).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Path {
    /// Étapes, dans l'ordre.
    pub segs: Vec<PathSeg>,
}

impl Path {
    /// Tracé vide.
    pub fn new() -> Self {
        Self::default()
    }
    /// Commence un sous-tracé.
    pub fn move_to(&mut self, x: f64, y: f64) -> &mut Self {
        self.segs.push(PathSeg::MoveTo(Point::new(x, y)));
        self
    }
    /// Ajoute une droite.
    pub fn line_to(&mut self, x: f64, y: f64) -> &mut Self {
        self.segs.push(PathSeg::LineTo(Point::new(x, y)));
        self
    }
    /// Ajoute une courbe de Bézier de points de contrôle `c1` et `c2`.
    pub fn cubic_to(&mut self, c1: Point, c2: Point, p: Point) -> &mut Self {
        self.segs.push(PathSeg::CubicTo(c1, c2, p));
        self
    }
    /// Ferme le sous-tracé.
    pub fn close(&mut self) -> &mut Self {
        self.segs.push(PathSeg::Close);
        self
    }
    /// Le tracé est-il vide ?
    pub fn is_empty(&self) -> bool {
        self.segs.is_empty()
    }

    /// Arc de cercle (angles en radians, 0 = 3 h, sens horaire à l'écran).
    /// Commence par un `LineTo` vers le début de l'arc (ou `MoveTo` si le
    /// chemin est vide).
    pub fn arc(&mut self, cx: f64, cy: f64, r: f64, start: f64, sweep: f64) -> &mut Self {
        let p0 = Point::new(cx + r * start.cos(), cy + r * start.sin());
        if self.segs.is_empty() {
            self.segs.push(PathSeg::MoveTo(p0));
        } else {
            self.segs.push(PathSeg::LineTo(p0));
        }
        let n = ((sweep.abs() / (std::f64::consts::FRAC_PI_2)).ceil() as usize).max(1);
        let step = sweep / n as f64;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let mut a = start;
        for _ in 0..n {
            let b = a + step;
            let (ca, sa, cb, sb) = (a.cos(), a.sin(), b.cos(), b.sin());
            let c1 = Point::new(cx + r * (ca - k * sa), cy + r * (sa + k * ca));
            let c2 = Point::new(cx + r * (cb + k * sb), cy + r * (sb - k * cb));
            let p = Point::new(cx + r * cb, cy + r * sb);
            self.segs.push(PathSeg::CubicTo(c1, c2, p));
            a = b;
        }
        self
    }

    /// Rectangle.
    pub fn rect(r: Rect) -> Self {
        let mut p = Path::new();
        p.move_to(r.x, r.y)
            .line_to(r.x + r.width, r.y)
            .line_to(r.x + r.width, r.y + r.height)
            .line_to(r.x, r.y + r.height)
            .close();
        p
    }

    /// Rectangle aux coins arrondis.
    pub fn rounded_rect(r: Rect, radius: f64) -> Self {
        let rad = radius.min(r.width / 2.0).min(r.height / 2.0).max(0.0);
        if rad <= 0.0 {
            return Self::rect(r);
        }
        use std::f64::consts::{FRAC_PI_2, PI};
        let mut p = Path::new();
        p.move_to(r.x + rad, r.y);
        p.line_to(r.x + r.width - rad, r.y);
        p.arc(r.x + r.width - rad, r.y + rad, rad, -FRAC_PI_2, FRAC_PI_2);
        p.line_to(r.x + r.width, r.y + r.height - rad);
        p.arc(
            r.x + r.width - rad,
            r.y + r.height - rad,
            rad,
            0.0,
            FRAC_PI_2,
        );
        p.line_to(r.x + rad, r.y + r.height);
        p.arc(r.x + rad, r.y + r.height - rad, rad, FRAC_PI_2, FRAC_PI_2);
        p.line_to(r.x, r.y + rad);
        p.arc(r.x + rad, r.y + rad, rad, PI, FRAC_PI_2);
        p.close();
        p
    }

    /// Cercle de centre `(cx, cy)`.
    pub fn circle(cx: f64, cy: f64, r: f64) -> Self {
        let mut p = Path::new();
        p.segs.push(PathSeg::MoveTo(Point::new(cx + r, cy)));
        p.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
        p.close();
        p
    }

    /// Ligne brisée passant par `points` (les `None` coupent la ligne).
    pub fn polyline(points: impl IntoIterator<Item = Option<Point>>) -> Self {
        let mut p = Path::new();
        let mut open = false;
        for pt in points {
            match pt {
                Some(pt) if open => {
                    p.line_to(pt.x, pt.y);
                }
                Some(pt) => {
                    p.move_to(pt.x, pt.y);
                    open = true;
                }
                None => open = false,
            }
        }
        p
    }

    /// Courbe lissée (Catmull-Rom → Bézier, monotone pour ne pas dépasser
    /// les extrêmes des mesures).
    pub fn smooth(points: &[Point]) -> Self {
        let mut p = Path::new();
        let n = points.len();
        if n == 0 {
            return p;
        }
        p.move_to(points[0].x, points[0].y);
        if n < 3 {
            for pt in &points[1..] {
                p.line_to(pt.x, pt.y);
            }
            return p;
        }
        // Pentes de Fritsch-Carlson (monotone cubique).
        let mut d = vec![0.0; n - 1];
        for i in 0..n - 1 {
            let dx = points[i + 1].x - points[i].x;
            d[i] = if dx.abs() < 1e-9 {
                0.0
            } else {
                (points[i + 1].y - points[i].y) / dx
            };
        }
        let mut m = vec![0.0; n];
        m[0] = d[0];
        m[n - 1] = d[n - 2];
        for i in 1..n - 1 {
            m[i] = if d[i - 1] * d[i] <= 0.0 {
                0.0
            } else {
                (d[i - 1] + d[i]) / 2.0
            };
        }
        for i in 0..n - 1 {
            if d[i] == 0.0 {
                m[i] = 0.0;
                m[i + 1] = 0.0;
                continue;
            }
            let a = m[i] / d[i];
            let b = m[i + 1] / d[i];
            let s = a * a + b * b;
            if s > 9.0 {
                let t = 3.0 / s.sqrt();
                m[i] = t * a * d[i];
                m[i + 1] = t * b * d[i];
            }
        }
        for i in 0..n - 1 {
            let (a, b) = (points[i], points[i + 1]);
            let h = (b.x - a.x) / 3.0;
            p.cubic_to(
                Point::new(a.x + h, a.y + m[i] * h),
                Point::new(b.x - h, b.y - m[i + 1] * h),
                b,
            );
        }
        p
    }
}

/// Remplissage d'un tracé.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum Paint {
    /// Couleur unie.
    Solid(Color),
    /// Dégradé linéaire de `from` à `to`, arrêts en 0…1.
    /// Dégradé de `from` à `to` ; chaque étape a une position de 0 à 1.
    #[allow(missing_docs)]
    Linear {
        from: Point,
        to: Point,
        stops: Vec<(f32, Color)>,
    },
}

/// Extrémité d'un trait.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LineCap {
    /// S'arrête net au dernier point.
    #[default]
    Butt,
    /// Demi-cercle au-delà du dernier point.
    Round,
    /// Demi-carré au-delà du dernier point.
    Square,
}

/// Angle entre deux segments.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LineJoin {
    /// Angle vif.
    #[default]
    Miter,
    /// Angle arrondi.
    Round,
    /// Angle coupé.
    Bevel,
}

/// Trait d'un tracé.
#[derive(Clone, PartialEq, Debug)]
pub struct Stroke {
    /// Épaisseur.
    pub width: f64,
    /// Couleur ou dégradé.
    pub paint: Paint,
    /// Forme des extrémités.
    pub cap: LineCap,
    /// Forme des angles.
    pub join: LineJoin,
    /// Tirets (longueurs alternées trait / espace), vide = trait plein.
    pub dash: Vec<f64>,
}

impl Stroke {
    /// Trait uni aux extrémités et aux angles arrondis.
    pub fn new(width: f64, color: Color) -> Self {
        Self {
            width,
            paint: Paint::Solid(color),
            cap: LineCap::Round,
            join: LineJoin::Round,
            dash: Vec::new(),
        }
    }
    /// Tirets : longueurs alternées de trait et de vide.
    pub fn dashed(mut self, dash: &[f64]) -> Self {
        self.dash = dash.to_vec();
        self
    }
    /// Extrémités nettes.
    pub fn butt(mut self) -> Self {
        self.cap = LineCap::Butt;
        self
    }
}

/// Alignement horizontal d'un texte dessiné.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TextAlign {
    /// Commence au point donné.
    #[default]
    Start,
    /// Centré sur le point donné.
    Center,
    /// Finit au point donné.
    End,
}

/// Alignement vertical d'un texte dessiné.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TextBaseline {
    /// Sous le point donné.
    Top,
    /// Centré sur le point donné.
    #[default]
    Middle,
    /// Au-dessus du point donné.
    Bottom,
}

/// Graisse d'un texte dessiné.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum FontWeight {
    /// Normale.
    #[default]
    Regular,
    /// Demi-grasse.
    Semibold,
    /// Grasse.
    Bold,
}

/// Dessin vectoriel : une suite d'opérations pour [`DrawOp`].
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Drawing {
    /// Opérations, dans l'ordre du dessin.
    pub ops: Vec<DrawOp>,
}

impl Drawing {
    /// Dessin vide.
    pub fn new() -> Self {
        Self::default()
    }
    /// Remplit un tracé d'une couleur.
    pub fn fill(&mut self, path: Path, color: Color) -> &mut Self {
        self.ops.push(DrawOp::Path {
            path,
            fill: Some(Paint::Solid(color)),
            stroke: None,
        });
        self
    }
    /// Remplit un tracé d'une couleur ou d'un dégradé.
    pub fn fill_paint(&mut self, path: Path, paint: Paint) -> &mut Self {
        self.ops.push(DrawOp::Path {
            path,
            fill: Some(paint),
            stroke: None,
        });
        self
    }
    /// Entoure un tracé.
    pub fn stroke(&mut self, path: Path, stroke: Stroke) -> &mut Self {
        self.ops.push(DrawOp::Path {
            path,
            fill: None,
            stroke: Some(stroke),
        });
        self
    }
    /// Remplit, puis entoure un tracé.
    pub fn fill_and_stroke(&mut self, path: Path, fill: Color, stroke: Stroke) -> &mut Self {
        self.ops.push(DrawOp::Path {
            path,
            fill: Some(Paint::Solid(fill)),
            stroke: Some(stroke),
        });
        self
    }
    /// Écrit un texte ancré au point donné.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        x: f64,
        y: f64,
        text: impl Into<String>,
        size: f64,
        color: Color,
        align: TextAlign,
        baseline: TextBaseline,
    ) -> &mut Self {
        self.ops.push(DrawOp::TextAt {
            x,
            y,
            text: text.into(),
            size,
            weight: FontWeight::Regular,
            color,
            align,
            baseline,
            tabular: true,
        });
        self
    }
    /// Comme [`Drawing::text`], avec une graisse.
    #[allow(clippy::too_many_arguments)]
    pub fn text_weighted(
        &mut self,
        x: f64,
        y: f64,
        text: impl Into<String>,
        size: f64,
        weight: FontWeight,
        color: Color,
        align: TextAlign,
        baseline: TextBaseline,
    ) -> &mut Self {
        self.ops.push(DrawOp::TextAt {
            x,
            y,
            text: text.into(),
            size,
            weight,
            color,
            align,
            baseline,
            tabular: true,
        });
        self
    }
    /// Limite la suite du dessin à un rectangle.
    pub fn push_clip(&mut self, r: Rect) -> &mut Self {
        self.ops.push(DrawOp::PushClip(r));
        self
    }
    /// Retire la dernière découpe.
    pub fn pop_clip(&mut self) -> &mut Self {
        self.ops.push(DrawOp::PopClip);
        self
    }
    /// Rectangle plein (opération de base du canvas).
    pub fn rect(&mut self, r: Rect, color: Color) -> &mut Self {
        self.ops.push(DrawOp::Rect {
            x: r.x as f32,
            y: r.y as f32,
            width: r.width as f32,
            height: r.height as f32,
            color,
        });
        self
    }
    /// Donne les opérations.
    pub fn into_ops(self) -> Vec<DrawOp> {
        self.ops
    }
}

/// Phase d'un événement de pointeur sur un canevas.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_ends_where_expected() {
        let mut p = Path::new();
        p.arc(0.0, 0.0, 10.0, 0.0, std::f64::consts::PI);
        let PathSeg::CubicTo(_, _, end) = *p.segs.last().unwrap() else {
            panic!()
        };
        assert!((end.x + 10.0).abs() < 1e-9 && end.y.abs() < 1e-9);
    }

    #[test]
    fn smooth_keeps_extremes() {
        let pts = [
            Point::new(0.0, 0.0),
            Point::new(1.0, 10.0),
            Point::new(2.0, 10.0),
            Point::new(3.0, 0.0),
        ];
        let p = Path::smooth(&pts);
        for s in &p.segs {
            if let PathSeg::CubicTo(a, b, _) = s {
                assert!(a.y <= 10.0 + 1e-9 && b.y <= 10.0 + 1e-9);
            }
        }
    }
}
