//! Documents imprimables : des pages dessinées avec [`Drawing`], écrites en PDF
//! et confiées au dialogue d'impression du système.
//!
//! ```no_run
//! use nativeui::prelude::*;
//! use nativeui::print::{Document, PageSize};
//!
//! let mut doc = Document::new("Facture 12", PageSize::A4);
//! doc.page(|width, _height| {
//!     let mut d = Drawing::new();
//!     d.text(width / 2.0, 60.0, "Facture 12", 24.0, Color::rgb(0, 0, 0), TextAlign::Center, TextBaseline::Top);
//!     d
//! });
//! doc.print(None, |result| println!("{result:?}"))?;
//! # Ok::<(), PlatformError>(())
//! ```
//!
//! L'unité est le point (1/72 de pouce), l'origine en haut à gauche. Les textes
//! utilisent Helvetica, que tout lecteur de PDF possède : lettres latines d'Europe
//! de l'Ouest, chiffres, symboles courants. Un autre caractère est une erreur
//! explicite, jamais un carré vide. Pour d'autres écritures ou une police propre,
//! produire le PDF avec une bibliothèque dédiée et l'imprimer avec
//! [`print_file`].

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use nativeui_platform::{Color, DrawOp, Drawing, FontWeight, LineCap, LineJoin, Paint, PathSeg, PlatformError, PlatformResult, Point, Rect, TextAlign, TextBaseline};

use crate::system::TempFile;
use crate::widget::{ctx, Widget};

/// Format de papier, en points.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PageSize {
    /// Largeur.
    pub width: f64,
    /// Hauteur.
    pub height: f64,
}

impl PageSize {
    /// 210 × 297 mm.
    pub const A4: Self = Self { width: 595.276, height: 841.89 };
    /// 148 × 210 mm.
    pub const A5: Self = Self { width: 419.528, height: 595.276 };
    /// 8,5 × 11 pouces.
    pub const LETTER: Self = Self { width: 612.0, height: 792.0 };

    /// Le même papier tourné d'un quart de tour.
    pub const fn landscape(self) -> Self {
        Self { width: self.height, height: self.width }
    }
}

/// Document à imprimer ou à enregistrer en PDF.
#[derive(Clone, Debug)]
pub struct Document {
    title: String,
    size: PageSize,
    pages: Vec<Drawing>,
}

impl Document {
    /// Document vide.
    pub fn new(title: &str, size: PageSize) -> Self {
        Self { title: title.into(), size, pages: Vec::new() }
    }

    /// Ajoute une page ; `draw` reçoit sa largeur et sa hauteur.
    pub fn page(&mut self, draw: impl FnOnce(f64, f64) -> Drawing) -> &mut Self {
        self.pages.push(draw(self.size.width, self.size.height));
        self
    }

    /// Nombre de pages.
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Contenu du fichier PDF. `Err` : document vide, ou caractère absent de
    /// Helvetica.
    pub fn to_pdf(&self) -> PlatformResult<Vec<u8>> {
        if self.pages.is_empty() {
            return Err("document sans page".into());
        }
        pdf(self)
    }

    /// Enregistre le document en PDF.
    pub fn save_pdf(&self, path: &Path) -> PlatformResult<()> {
        Ok(std::fs::write(path, self.to_pdf()?)?)
    }

    /// Ouvre le dialogue d'impression. `done` reçoit `Ok(true)` une fois le
    /// document remis au système, `Ok(false)` si l'utilisateur renonce ; il
    /// n'est jamais appelé si `print` rend `Err`.
    pub fn print(&self, parent: Option<&dyn Widget>, done: impl FnOnce(PlatformResult<bool>) + 'static) -> PlatformResult<()> {
        let file = TempFile::new("impression", "pdf")?;
        self.save_pdf(file.path())?;
        let path = file.path().to_path_buf();
        ctx().backend().print_pdf(
            parent.map(|w| w.widget_id()),
            &self.title,
            &path,
            Box::new(move |r| {
                // Le fichier disparaît une fois le document remis.
                drop(file);
                done(r);
            }),
        )
    }
}

/// Imprime un fichier PDF existant ; mêmes règles que [`Document::print`].
/// Le fichier doit rester en place jusqu'à la réponse.
pub fn print_file(parent: Option<&dyn Widget>, title: &str, pdf: &Path, done: impl FnOnce(PlatformResult<bool>) + 'static) -> PlatformResult<()> {
    if !pdf.is_file() {
        return Err(PlatformError::Failed(format!("{} n'existe pas", pdf.display())));
    }
    ctx().backend().print_pdf(parent.map(|w| w.widget_id()), title, pdf, Box::new(done))
}

/// Largeur d'un texte en Helvetica, en points : pour couper des lignes ou
/// aligner des colonnes. `None` : un caractère n'existe pas dans cette police.
pub fn text_width(text: &str, size: f64, weight: FontWeight) -> Option<f64> {
    let table = if weight == FontWeight::Regular { &REGULAR } else { &BOLD };
    text.chars().map(|c| byte(c).map(|b| table[b as usize - 32] as f64)).sum::<Option<f64>>().map(|w| w * size / 1000.0)
}

// ── Écriture du PDF ─────────────────────────────────────────────────────

/// Octet de `c` dans l'encodage WinAnsi (celui de Windows-1252).
fn byte(c: char) -> Option<u8> {
    match c {
        ' '..='~' | '\u{a0}'..='\u{ff}' => Some(c as u8),
        // Espaces fines des nombres et de la ponctuation françaises.
        '\u{202f}' | '\u{2009}' => Some(0xa0),
        // Signe moins : même dessin que le tiret demi-cadratin.
        '\u{2212}' => Some(0x96),
        _ => HIGH.iter().position(|h| *h == c && c != '\0').map(|i| 0x80 + i as u8),
    }
}

/// Caractères 0x80 à 0x9f ; `\0` : inutilisé.
const HIGH: [char; 32] = [
    '€', '\0', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\0', 'Ž', '\0', //
    '\0', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\0', 'ž', 'Ÿ',
];

fn literal(text: &str) -> PlatformResult<String> {
    let mut out = String::from("<");
    for c in text.chars() {
        let b = byte(c).ok_or_else(|| PlatformError::Failed(format!("« {c} » (U+{:04X}) n'existe pas dans la police d'impression", c as u32)))?;
        let _ = write!(out, "{b:02x}");
    }
    out.push('>');
    Ok(out)
}

/// Contenu d'une page et opacités utilisées, en pour cent.
#[derive(Default)]
struct Content {
    out: String,
    alphas: BTreeSet<u8>,
}

impl Content {
    fn color(&mut self, c: Color, stroke: bool) {
        let n = |v: u8| v as f64 / 255.0;
        let alpha = (c.a as f64 / 255.0 * 100.0).round() as u8;
        self.alphas.insert(alpha);
        let _ = writeln!(self.out, "/A{alpha} gs {:.4} {:.4} {:.4} {}", n(c.r), n(c.g), n(c.b), if stroke { "RG" } else { "rg" });
    }

    fn path(&mut self, segs: &[PathSeg]) {
        for s in segs {
            let _ = match s {
                PathSeg::MoveTo(p) => writeln!(self.out, "{:.3} {:.3} m", p.x, p.y),
                PathSeg::LineTo(p) => writeln!(self.out, "{:.3} {:.3} l", p.x, p.y),
                PathSeg::CubicTo(a, b, c) => writeln!(self.out, "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c", a.x, a.y, b.x, b.y, c.x, c.y),
                PathSeg::Close => writeln!(self.out, "h"),
            };
        }
    }

    fn text(&mut self, at: Point, text: &str, size: f64, font: &str, color: Color) -> PlatformResult<()> {
        let text = literal(text)?;
        self.color(color, false);
        // La page a l'axe vertical vers le bas : le texte se remet à l'endroit.
        let _ = writeln!(self.out, "BT /{font} {size:.3} Tf 1 0 0 -1 {:.3} {:.3} Tm {text} Tj ET", at.x, at.y);
        Ok(())
    }

    fn fill(&mut self, segs: &[PathSeg], paint: &Paint) -> PlatformResult<()> {
        match paint {
            Paint::Solid(c) => {
                self.color(*c, false);
                self.path(segs);
                self.out.push_str("f\n");
            }
            Paint::Linear { from, to, stops } => {
                self.out.push_str("q\n");
                self.path(segs);
                self.out.push_str("W n\n");
                self.gradient(*from, *to, stops);
                self.out.push_str("Q\n");
            }
            other => return Err(PlatformError::Failed(format!("remplissage non imprimable : {other:?}"))),
        }
        Ok(())
    }

    /// Dégradé en bandes, dans la découpe courante : les étapes transparentes
    /// des PDF demanderaient un masque pour le même résultat.
    fn gradient(&mut self, from: Point, to: Point, stops: &[(f32, Color)]) {
        const BANDS: usize = 96;
        const FAR: f64 = 10_000.0;
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let len = dx.hypot(dy).max(1e-6);
        let (ux, uy) = (dx / len, dy / len);
        for i in 0..BANDS {
            let c = color_at(stops, (i as f32 + 0.5) / BANDS as f32);
            let a = if i == 0 { -FAR } else { len * i as f64 / BANDS as f64 };
            let b = if i == BANDS - 1 { FAR } else { len * (i + 1) as f64 / BANDS as f64 };
            let p = |along: f64, side: f64| Point::new(from.x + ux * along - uy * side, from.y + uy * along + ux * side);
            self.color(c, false);
            self.path(&[PathSeg::MoveTo(p(a, -FAR)), PathSeg::LineTo(p(b, -FAR)), PathSeg::LineTo(p(b, FAR)), PathSeg::LineTo(p(a, FAR)), PathSeg::Close]);
            self.out.push_str("f\n");
        }
    }

    fn op(&mut self, op: &DrawOp) -> PlatformResult<()> {
        match op {
            DrawOp::Rect { x, y, width, height, color } => {
                let r = Rect::new(*x as f64, *y as f64, *width as f64, *height as f64);
                self.fill(&nativeui_platform::Path::rect(r).segs, &Paint::Solid(*color))
            }
            DrawOp::Text { x, y, text, color, bold, italic } => {
                let font = match (bold, italic) {
                    (false, false) => "M",
                    (true, false) => "MB",
                    (false, true) => "MI",
                    (true, true) => "MX",
                };
                self.text(Point::new(*x as f64, *y as f64 + 10.0), text, 12.0, font, *color)
            }
            DrawOp::Path { path, fill, stroke } => {
                if let Some(f) = fill {
                    self.fill(&path.segs, f)?;
                }
                if let Some(s) = stroke {
                    let Paint::Solid(c) = &s.paint else { return Err("trait en dégradé non imprimable".into()) };
                    self.color(*c, true);
                    let cap = match s.cap {
                        LineCap::Butt => 0,
                        LineCap::Round => 1,
                        LineCap::Square => 2,
                    };
                    let join = match s.join {
                        LineJoin::Miter => 0,
                        LineJoin::Round => 1,
                        LineJoin::Bevel => 2,
                    };
                    let dash: Vec<String> = s.dash.iter().map(|d| format!("{d:.3}")).collect();
                    let _ = writeln!(self.out, "{:.3} w {cap} J {join} j [{}] 0 d", s.width, dash.join(" "));
                    self.path(&path.segs);
                    self.out.push_str("S\n");
                }
                Ok(())
            }
            DrawOp::TextAt { x, y, text, size, weight, color, align, baseline, .. } => {
                let width = text_width(text, *size, *weight).unwrap_or(0.0);
                let x = match align {
                    TextAlign::Start => *x,
                    TextAlign::Center => x - width / 2.0,
                    TextAlign::End => x - width,
                };
                // Hauteurs de Helvetica : 0,718 au-dessus de la ligne de base
                // pour une capitale, 0,207 en dessous.
                let y = match baseline {
                    TextBaseline::Top => y + size * 0.905,
                    TextBaseline::Middle => y + size * 0.359,
                    TextBaseline::Bottom => y - size * 0.212,
                };
                self.text(Point::new(x, y), text, *size, if *weight == FontWeight::Regular { "R" } else { "B" }, *color)
            }
            DrawOp::PushClip(r) => {
                self.out.push_str("q\n");
                self.path(&nativeui_platform::Path::rect(*r).segs);
                self.out.push_str("W n\n");
                Ok(())
            }
            DrawOp::PopClip => {
                self.out.push_str("Q\n");
                Ok(())
            }
            other => Err(PlatformError::Failed(format!("dessin non imprimable : {other:?}"))),
        }
    }
}

fn color_at(stops: &[(f32, Color)], t: f32) -> Color {
    let Some(first) = stops.first() else { return Color::rgba(0, 0, 0, 0) };
    let mut before = first;
    for s in stops {
        if s.0 >= t {
            let span = (s.0 - before.0).max(1e-6);
            let k = ((t - before.0) / span).clamp(0.0, 1.0);
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
            let (a, b) = (before.1, s.1);
            return Color { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: mix(a.a, b.a) };
        }
        before = s;
    }
    before.1
}

const FONTS: [(&str, &str); 6] =
    [("R", "Helvetica"), ("B", "Helvetica-Bold"), ("M", "Courier"), ("MB", "Courier-Bold"), ("MI", "Courier-Oblique"), ("MX", "Courier-BoldOblique")];

fn pdf(doc: &Document) -> PlatformResult<Vec<u8>> {
    let mut contents = Vec::new();
    let mut alphas = BTreeSet::new();
    for page in &doc.pages {
        let mut c = Content::default();
        let _ = writeln!(c.out, "1 0 0 -1 0 {:.3} cm", doc.size.height);
        for op in page.clone().into_ops() {
            c.op(&op)?;
        }
        alphas.append(&mut c.alphas);
        contents.push(c.out);
    }

    // 1 catalogue, 2 pages, 3 ressources, 4 informations, puis deux par page.
    let mut objects: Vec<String> = Vec::new();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..contents.len()).map(|i| format!("{} 0 R", 5 + 2 * i)).collect();
    objects.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), kids.len()));
    let fonts: String = FONTS.iter().map(|(n, f)| format!("/{n} << /Type /Font /Subtype /Type1 /BaseFont /{f} /Encoding /WinAnsiEncoding >> ")).collect();
    let states: String = alphas.iter().map(|a| format!("/A{a} << /ca {0:.2} /CA {0:.2} >> ", *a as f64 / 100.0)).collect();
    objects.push(format!("<< /Font << {fonts}>> /ExtGState << {states}>> >>"));
    // Titre en UTF-16 : toutes les écritures.
    let title: String = doc.title.encode_utf16().map(|u| format!("{u:04x}")).collect();
    objects.push(format!("<< /Title <feff{title}> /Producer (NativeUI) >>"));
    for (i, c) in contents.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources 3 0 R /Contents {} 0 R >>",
            doc.size.width,
            doc.size.height,
            6 + 2 * i
        ));
        objects.push(format!("<< /Length {} >>\nstream\n{c}endstream", c.len()));
    }

    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let table = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for o in offsets {
        let _ = writeln!(out, "{o:010} 00000 n ");
    }
    let _ = write!(out, "trailer\n<< /Size {} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{table}\n%%EOF\n", objects.len() + 1);
    Ok(out.into_bytes())
}

// Largeurs d'Helvetica et d'Helvetica Bold, en millièmes du corps, de 0x20 à 0xff.
#[rustfmt::skip]
const REGULAR: [u16; 224] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, 750,
    556, 0, 222, 556, 333, 1000, 556, 556, 333, 1000, 667, 333, 1000, 0, 611, 0,
    0, 222, 222, 333, 333, 350, 556, 1000, 333, 1000, 500, 333, 944, 0, 500, 667,
    278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 552,
    400, 549, 333, 333, 333, 576, 537, 333, 333, 333, 365, 556, 834, 834, 834, 611,
    667, 667, 667, 667, 667, 667, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
    556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 549, 611, 556, 556, 556, 556, 500, 556, 500,
];
#[rustfmt::skip]
const BOLD: [u16; 224] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584, 750,
    556, 0, 278, 556, 500, 1000, 556, 556, 333, 1000, 667, 333, 1000, 0, 611, 0,
    0, 278, 278, 500, 500, 350, 556, 1000, 333, 1000, 556, 333, 944, 0, 500, 667,
    278, 333, 556, 556, 556, 556, 280, 556, 333, 737, 370, 556, 584, 333, 737, 552,
    400, 549, 333, 333, 333, 576, 556, 333, 333, 333, 365, 556, 834, 834, 834, 611,
    722, 722, 722, 722, 722, 722, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
    556, 556, 556, 556, 556, 556, 889, 556, 556, 556, 556, 556, 278, 278, 278, 278,
    611, 611, 611, 611, 611, 611, 611, 549, 611, 611, 611, 611, 611, 556, 611, 556,
];
