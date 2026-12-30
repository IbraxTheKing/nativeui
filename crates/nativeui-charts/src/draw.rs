//! Dessin d'un graphique : la même fonction pour l'écran et l'impression.

use nativeui::prelude::*;

use crate::scale::Scale;
use crate::{ChartKind, Data};

/// Couleurs des séries, clair puis sombre. L'ordre garde deux voisines
/// distinctes pour toutes les visions des couleurs : ne pas le changer.
const SERIES: [(u32, u32); 8] = [
    (0x257de0, 0x338ced),
    (0xf47230, 0xe76624),
    (0x00b894, 0x00a888),
    (0xf2a600, 0xd28e05),
    (0xee7fac, 0xe24d8b),
    (0x008a17, 0x0aac23),
    (0x6a4ce2, 0x9887ef),
    (0xec4647, 0xeb6263),
];

const FONT: f64 = 11.0;
/// Épaisseur d'une barre, au plus.
const BAR: f64 = 24.0;
/// Fond visible entre deux marques qui se touchent.
const GAP: f64 = 2.0;

fn rgb(v: u32) -> Color {
    Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Couleurs d'un graphique.
pub(crate) struct Inks {
    text: Color,
    dim: Color,
    grid: Color,
    surface: Color,
    series: [Color; 8],
}

impl Inks {
    pub fn new(dark: bool) -> Self {
        let series = SERIES.map(|c| rgb(if dark { c.1 } else { c.0 }));
        if dark {
            Self { text: rgb(0xefefef), dim: rgb(0xa8a8a8), grid: Color::rgba(255, 255, 255, 28), surface: rgb(0x2a2a2a), series }
        } else {
            Self { text: rgb(0x191919), dim: rgb(0x666666), grid: Color::rgba(0, 0, 0, 24), surface: rgb(0xffffff), series }
        }
    }

    /// Couleurs du système, puis celles du style du graphique (`--chart-1` à
    /// `--chart-8`, `--chart-text`, `--chart-dim`, `--chart-grid`,
    /// `--chart-surface`).
    pub fn styled(chart: &impl Widget, dark: bool) -> Self {
        let mut ink = Self::new(dark);
        let set = |name: &str, slot: &mut Color| {
            if let Some(c) = chart.style_color(name) {
                *slot = c;
            }
        };
        set("--chart-text", &mut ink.text);
        set("--chart-dim", &mut ink.dim);
        set("--chart-grid", &mut ink.grid);
        set("--chart-surface", &mut ink.surface);
        for (i, c) in ink.series.iter_mut().enumerate() {
            set(&format!("--chart-{}", i + 1), c);
        }
        ink
    }

    fn series(&self, data: &Data, i: usize) -> Color {
        // Au-delà de huit, un gris : une teinte de plus ne se distinguerait pas.
        data.series[i].color.unwrap_or_else(|| self.series.get(i).copied().unwrap_or(self.dim))
    }
}

fn width(text: &str) -> f64 {
    // Helvetica est proche des polices d'interface ; à défaut, une moyenne large.
    nativeui::print::text_width(text, FONT, FontWeight::Regular).unwrap_or(text.chars().count() as f64 * FONT * 0.8)
}

/// Géométrie d'un graphique à une taille donnée.
pub(crate) struct Plot {
    pub area: Rect,
    scale: Scale,
    len: usize,
    bars: bool,
}

impl Plot {
    pub fn new(data: &Data, w: f64, h: f64, title: bool) -> Self {
        let bars = matches!(data.kind, ChartKind::Bars | ChartKind::StackedBars);
        let (mut min, mut max) = (f64::MAX, f64::MIN);
        for i in 0..data.len() {
            let values = (0..data.series.len()).filter_map(|s| data.value(s, i));
            if data.kind == ChartKind::StackedBars {
                let (up, down) = values.fold((0.0, 0.0), |(u, d), v| if v > 0.0 { (u + v, d) } else { (u, d + v) });
                (min, max) = (min.min(down), max.max(up));
            } else {
                for v in values {
                    (min, max) = (min.min(v), max.max(v));
                }
            }
        }
        // Une longueur se compare depuis zéro ; une courbe, non.
        if bars || data.kind == ChartKind::Area {
            (min, max) = (min.min(0.0), max.max(0.0));
        }
        let top = 10.0 + if title { 26.0 } else { 0.0 } + legend_rows(data, w).len() as f64 * 22.0;
        let height = (h - top - 26.0).max(1.0);
        let scale = Scale::new(min, max, ((height / 48.0) as usize).clamp(2, 6));
        let left = scale.ticks().map(|t| width(&(data.format)(t))).fold(0.0, f64::max) + 14.0;
        let area = Rect::new(left, top, (w - left - 12.0).max(1.0), height);
        Self { area, scale, len: data.len(), bars }
    }

    pub fn y(&self, v: f64) -> f64 {
        self.area.y + self.area.height * (1.0 - self.scale.at(v))
    }

    /// Largeur d'un emplacement.
    fn slot(&self) -> f64 {
        if self.bars { self.area.width / self.len.max(1) as f64 } else { self.area.width / (self.len.max(2) - 1) as f64 }
    }

    /// Milieu de l'emplacement `i`.
    pub fn x(&self, i: usize) -> f64 {
        match (self.bars, self.len) {
            (true, _) => self.area.x + self.slot() * (i as f64 + 0.5),
            (false, 1) => self.area.x + self.area.width / 2.0,
            _ => self.area.x + self.slot() * i as f64,
        }
    }

    /// Emplacement sous la souris : toute la colonne répond, pas seulement la marque.
    pub fn hit(&self, x: f64, y: f64) -> Option<usize> {
        let a = &self.area;
        if self.len == 0 || y < a.y || y > a.y + a.height || x < a.x - 8.0 || x > a.x + a.width + 8.0 {
            return None;
        }
        let i = if self.bars { ((x - a.x) / self.slot()).floor() } else { ((x - a.x) / self.slot()).round() };
        Some((i.max(0.0) as usize).min(self.len - 1))
    }
}

/// Séries de la légende, coupées en lignes. Une seule série : le titre suffit.
fn legend_rows(data: &Data, w: f64) -> Vec<Vec<(usize, f64)>> {
    let mut rows: Vec<Vec<(usize, f64)>> = Vec::new();
    let mut x = f64::MAX;
    for (i, s) in data.series.iter().enumerate().filter(|_| data.series.len() > 1) {
        let need = width(&s.name) + 32.0;
        if x + need > w - 12.0 {
            rows.push(Vec::new());
            x = 12.0;
        }
        rows.last_mut().expect("ligne ouverte").push((i, x));
        x += need;
    }
    rows
}

fn text(d: &mut Drawing, x: f64, y: f64, s: &str, color: Color, align: TextAlign) {
    d.text(x, y, s, FONT, color, align, TextBaseline::Middle);
}

/// Barre de `from` à `to`, arrondie seulement du côté de la valeur.
fn bar(x: f64, w: f64, from: f64, to: f64) -> Path {
    let r = 4f64.min(w / 2.0).min((to - from).abs());
    let s = if to < from { 1.0 } else { -1.0 };
    let k = r * 0.45;
    let mut p = Path::new();
    p.move_to(x, from).line_to(x, to + s * r);
    p.cubic_to(Point::new(x, to + s * k), Point::new(x + k, to), Point::new(x + r, to));
    p.line_to(x + w - r, to);
    p.cubic_to(Point::new(x + w - k, to), Point::new(x + w, to + s * k), Point::new(x + w, to + s * r));
    p.line_to(x + w, from).close();
    p
}

pub(crate) fn draw(data: &Data, w: f64, h: f64, ink: &Inks, current: Option<usize>, title: bool) -> Drawing {
    let mut d = Drawing::new();
    let plot = Plot::new(data, w, h, title);
    let a = plot.area;
    let mut top = 10.0;
    if title {
        d.text_weighted(12.0, top, &data.title, 14.0, FontWeight::Semibold, ink.text, TextAlign::Start, TextBaseline::Top);
        top += 26.0;
    }
    for (row, items) in legend_rows(data, w).iter().enumerate() {
        let y = top + row as f64 * 20.0 + 7.0;
        for (i, x) in items {
            d.fill(Path::rounded_rect(Rect::new(*x, y - 5.0, 10.0, 10.0), 3.0), ink.series(data, *i));
            text(&mut d, x + 15.0, y, &data.series[*i].name, ink.dim, TextAlign::Start);
        }
    }

    for t in plot.scale.ticks() {
        let y = plot.y(t).round() + 0.5;
        let mut p = Path::new();
        p.move_to(a.x, y).line_to(a.x + a.width, y);
        d.stroke(p, Stroke::new(1.0, if t == 0.0 { ink.dim.with_alpha(130) } else { ink.grid }));
        text(&mut d, a.x - 8.0, y, &(data.format)(t), ink.dim, TextAlign::End);
    }
    let n = plot.len;
    if n == 0 {
        text(&mut d, a.x + a.width / 2.0, a.y + a.height / 2.0, if crate::french() { "Aucune donnée" } else { "No data" }, ink.dim, TextAlign::Center);
        return d;
    }

    // Une étiquette sur `every`, pour qu'aucune ne touche sa voisine.
    let widest = (0..n).map(|i| width(&data.label(i))).fold(0.0, f64::max) + 10.0;
    let every = (widest / plot.slot()).ceil().max(1.0) as usize;
    for i in (0..n).step_by(every) {
        let label = data.label(i);
        // Aux bords, l'étiquette reste dans le graphique.
        let half = width(&label) / 2.0;
        let x = plot.x(i).min(w - half - 4.0).max(half + 4.0);
        text(&mut d, x, a.y + a.height + 14.0, &label, ink.dim, TextAlign::Center);
    }

    if let Some(i) = current.filter(|i| *i < n) {
        let x = plot.x(i);
        if plot.bars {
            d.rect(Rect::new(x - plot.slot() / 2.0, a.y, plot.slot(), a.height), ink.grid);
        } else {
            let mut p = Path::new();
            p.move_to(x, a.y).line_to(x, a.y + a.height);
            d.stroke(p, Stroke::new(1.0, ink.dim));
        }
    }

    let zero = plot.y(0.0f64.clamp(plot.scale.min, plot.scale.max));
    let count = data.series.len();
    match data.kind {
        ChartKind::Bars => {
            let thick = ((plot.slot() * 0.7 - GAP * (count - 1) as f64) / count as f64).clamp(1.0, BAR);
            let group = thick * count as f64 + GAP * (count - 1) as f64;
            for i in 0..n {
                for s in 0..count {
                    if let Some(v) = data.value(s, i).filter(|v| *v != 0.0) {
                        let x = plot.x(i) - group / 2.0 + s as f64 * (thick + GAP);
                        d.fill(bar(x, thick, zero, plot.y(v)), ink.series(data, s));
                    }
                }
            }
        }
        ChartKind::StackedBars => {
            let thick = (plot.slot() * 0.7).clamp(1.0, BAR);
            for i in 0..n {
                let x = plot.x(i) - thick / 2.0;
                for up in [true, false] {
                    let parts: Vec<(usize, f64)> = (0..count).filter_map(|s| Some((s, data.value(s, i)?))).filter(|(_, v)| *v != 0.0 && (*v > 0.0) == up).collect();
                    let mut sum = 0.0;
                    for (k, (s, v)) in parts.iter().enumerate() {
                        let (from, to) = (plot.y(sum), plot.y(sum + v));
                        sum += v;
                        // Le fond sépare deux morceaux ; un très petit reste visible.
                        let from = if k == 0 { from } else { from + (GAP.min((to - from).abs() / 2.0)) * if up { -1.0 } else { 1.0 } };
                        let color = ink.series(data, *s);
                        if k + 1 == parts.len() {
                            d.fill(bar(x, thick, from, to), color);
                        } else {
                            d.fill(Path::rect(Rect::new(x, from.min(to), thick, (to - from).abs())), color);
                        }
                    }
                }
            }
        }
        ChartKind::Line | ChartKind::Area => {
            for s in 0..count {
                let color = ink.series(data, s);
                let points: Vec<Option<Point>> = (0..n).map(|i| data.value(s, i).map(|v| Point::new(plot.x(i), plot.y(v)))).collect();
                if data.kind == ChartKind::Area {
                    for run in points.split(|p| p.is_none()).filter(|r| r.len() > 1) {
                        let run: Vec<Point> = run.iter().flatten().copied().collect();
                        let mut p = Path::new();
                        p.move_to(run[0].x, zero);
                        for q in &run {
                            p.line_to(q.x, q.y);
                        }
                        p.line_to(run[run.len() - 1].x, zero).close();
                        d.fill(p, color.with_alpha(28));
                    }
                }
                d.stroke(Path::polyline(points.iter().copied()), Stroke::new(2.0, color));
                // Une mesure sans voisine n'a pas de trait : la montrer.
                for (i, p) in points.iter().enumerate() {
                    let alone = i.checked_sub(1).is_none_or(|j| points[j].is_none()) && points.get(i + 1).is_none_or(|q| q.is_none());
                    if let Some(p) = p.filter(|_| alone || current == Some(i)) {
                        d.fill_and_stroke(Path::circle(p.x, p.y, 4.5), color, Stroke::new(2.0, ink.surface));
                    }
                }
            }
        }
    }
    if let Some(i) = current.filter(|i| *i < n) {
        tooltip(&mut d, data, &ink, &plot, i, w);
    }
    d
}

fn tooltip(d: &mut Drawing, data: &Data, ink: &Inks, plot: &Plot, i: usize, w: f64) {
    let head = data.label(i);
    let rows: Vec<(usize, String)> = (0..data.series.len()).map(|s| (s, data.value(s, i).map_or("—".into(), |v| (data.format)(v)))).collect();
    let names = data.series.iter().map(|s| width(&s.name)).fold(0.0, f64::max);
    let values = rows.iter().map(|r| width(&r.1)).fold(0.0, f64::max);
    // Le texte en gras du titre est un peu plus large.
    let bw = (names + values + 48.0).max(width(&head) * 1.1 + 20.0);
    let bh = 28.0 + rows.len() as f64 * 17.0;
    // À côté de la marque lue, jamais dessus.
    let (at, off) = (plot.x(i), 8.0 + if plot.bars { plot.slot() / 2.0 } else { 4.0 });
    let x = if at + off + bw < w { at + off } else { (at - off - bw).max(2.0) };
    let y = plot.area.y + 4.0;
    d.fill_and_stroke(Path::rounded_rect(Rect::new(x, y, bw, bh), 6.0), ink.surface, Stroke::new(1.0, ink.dim.with_alpha(90)));
    d.text_weighted(x + 10.0, y + 14.0, &head, FONT, FontWeight::Semibold, ink.text, TextAlign::Start, TextBaseline::Middle);
    for (k, (s, value)) in rows.iter().enumerate() {
        let y = y + 32.0 + k as f64 * 17.0;
        d.fill(Path::rounded_rect(Rect::new(x + 10.0, y - 4.0, 8.0, 8.0), 2.0), ink.series(data, *s));
        text(d, x + 24.0, y, &data.series[*s].name, ink.dim, TextAlign::Start);
        text(d, x + bw - 10.0, y, value, ink.text, TextAlign::End);
    }
}
