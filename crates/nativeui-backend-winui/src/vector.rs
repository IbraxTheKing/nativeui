//! Dessin vectoriel du `Canvas` sous WinUI : la liste d'opérations devient
//! un fragment XAML (`Canvas` de `Path`, `Rectangle` et `TextBlock`) chargé
//! par `XamlReader.Load`. Les tracés sont rendus par la composition XAML
//! (Direct2D, anticrénelés), le texte par DirectWrite, comme le reste de
//! l'interface.
//!
//! * chemins : mini-langage `Data` (règle de remplissage non nulle, `F1`) ;
//! * dégradés : `LinearGradientBrush` en coordonnées absolues ;
//! * tirets : `StrokeDashArray` (exprimé en épaisseurs de trait) ;
//! * découpes : `Canvas` imbriqués avec `RectangleGeometry` ;
//! * texte aligné : boîte large centrée ou calée à droite du point.
//!
//! Module sans dépendance Windows : il est testé sur toutes les plateformes.

#![cfg_attr(not(windows), allow(dead_code))]

use std::fmt::Write;

use nativeui_platform::{
    Color, DrawOp, FontWeight, LineCap, LineJoin, Paint, Path, PathSeg, Stroke, TextAlign,
    TextBaseline,
};

/// Police des opérations `Text` (grille de caractères).
pub(crate) struct LegacyFont<'a> {
    pub family: &'a str,
    pub size: f64,
}

pub(crate) fn has_vector(ops: &[DrawOp]) -> bool {
    ops.iter()
        .any(|o| !matches!(o, DrawOp::Rect { .. } | DrawOp::Text { .. }))
}

fn color(c: Color) -> String {
    format!("#{:02X}{:02X}{:02X}{:02X}", c.a, c.r, c.g, c.b)
}

fn n(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.into()
    }
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\n' => o.push_str("&#10;"),
            c if (c as u32) < 0x20 => {}
            c => o.push(c),
        }
    }
    o
}

fn data(p: &Path) -> String {
    let mut d = String::from("F1");
    for s in &p.segs {
        match s {
            PathSeg::MoveTo(a) => {
                let _ = write!(d, " M{},{}", n(a.x), n(a.y));
            }
            PathSeg::LineTo(a) => {
                let _ = write!(d, " L{},{}", n(a.x), n(a.y));
            }
            PathSeg::CubicTo(a, b, c) => {
                let _ = write!(
                    d,
                    " C{},{} {},{} {},{}",
                    n(a.x),
                    n(a.y),
                    n(b.x),
                    n(b.y),
                    n(c.x),
                    n(c.y)
                );
            }
            PathSeg::Close => d.push_str(" Z"),
        }
    }
    d
}

fn gradient(tag: &str, p: &Paint) -> String {
    let Paint::Linear { from, to, stops } = p else {
        return String::new();
    };
    let mut s = format!(
        "<Path.{tag}><LinearGradientBrush MappingMode=\"Absolute\" StartPoint=\"{},{}\" EndPoint=\"{},{}\">",
        n(from.x),
        n(from.y),
        n(to.x),
        n(to.y)
    );
    for (o, c) in stops {
        let _ = write!(
            s,
            "<GradientStop Offset=\"{}\" Color=\"{}\"/>",
            n(*o as f64),
            color(*c)
        );
    }
    let _ = write!(s, "</LinearGradientBrush></Path.{tag}>");
    s
}

fn cap(c: LineCap) -> &'static str {
    match c {
        LineCap::Butt => "Flat",
        LineCap::Round => "Round",
        LineCap::Square => "Square",
    }
}

fn join(j: LineJoin) -> &'static str {
    match j {
        LineJoin::Miter => "Miter",
        LineJoin::Round => "Round",
        LineJoin::Bevel => "Bevel",
    }
}

fn path(out: &mut String, p: &Path, fill: Option<&Paint>, stroke: Option<&Stroke>) {
    if p.segs.is_empty() {
        return;
    }
    let _ = write!(out, "<Path Data=\"{}\"", data(p));
    if let Some(Paint::Solid(c)) = fill {
        let _ = write!(out, " Fill=\"{}\"", color(*c));
    }
    if let Some(s) = stroke {
        if let Paint::Solid(c) = &s.paint {
            let _ = write!(out, " Stroke=\"{}\"", color(*c));
        }
        let w = s.width.max(0.0);
        let _ = write!(
            out,
            " StrokeThickness=\"{}\" StrokeStartLineCap=\"{c}\" StrokeEndLineCap=\"{c}\" StrokeDashCap=\"{c}\" StrokeLineJoin=\"{}\"",
            n(w),
            join(s.join),
            c = cap(s.cap)
        );
        if !s.dash.is_empty() && w > 0.0 {
            let dash: Vec<String> = s.dash.iter().map(|d| n(d / w)).collect();
            let _ = write!(out, " StrokeDashArray=\"{}\"", dash.join(" "));
        }
    }
    let fill_grad = fill.map(|f| gradient("Fill", f)).unwrap_or_default();
    let stroke_grad = stroke
        .map(|s| gradient("Stroke", &s.paint))
        .unwrap_or_default();
    if fill_grad.is_empty() && stroke_grad.is_empty() {
        out.push_str("/>");
    } else {
        let _ = write!(out, ">{fill_grad}{stroke_grad}</Path>");
    }
}

/// Fragment XAML complet pour `ops` (racine : un `Canvas`).
pub(crate) fn to_xaml(ops: &[DrawOp], font: &LegacyFont) -> String {
    let mut out = String::from(
        "<Canvas xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" IsHitTestVisible=\"False\">",
    );
    let mut depth = 0usize;
    for op in ops {
        match op {
            DrawOp::Rect {
                x,
                y,
                width,
                height,
                color: c,
            } => {
                let _ = write!(
                    out,
                    "<Rectangle Canvas.Left=\"{}\" Canvas.Top=\"{}\" Width=\"{}\" Height=\"{}\" Fill=\"{}\"/>",
                    n(*x as f64),
                    n(*y as f64),
                    n(width.max(0.0) as f64),
                    n(height.max(0.0) as f64),
                    color(*c)
                );
            }
            DrawOp::Text {
                x,
                y,
                text,
                color: c,
                bold,
                italic,
            } => {
                let _ = write!(
                    out,
                    "<TextBlock Canvas.Left=\"{}\" Canvas.Top=\"{}\" Text=\"{}\" Foreground=\"{}\" FontFamily=\"{}\" FontSize=\"{}\" FontWeight=\"{}\" FontStyle=\"{}\" IsTextScaleFactorEnabled=\"False\"/>",
                    n(*x as f64),
                    n(*y as f64),
                    esc(text),
                    color(*c),
                    esc(font.family),
                    n(font.size),
                    if *bold { "Bold" } else { "Normal" },
                    if *italic { "Italic" } else { "Normal" }
                );
            }
            DrawOp::Path {
                path: p,
                fill,
                stroke,
            } => path(&mut out, p, fill.as_ref(), stroke.as_ref()),
            DrawOp::TextAt {
                x,
                y,
                text,
                size,
                weight,
                color: c,
                align,
                baseline,
                ..
            } => {
                const BOX: f64 = 2000.0;
                let (left, width, ta) = match align {
                    TextAlign::Start => (*x, None, "Left"),
                    TextAlign::Center => (x - BOX / 2.0, Some(BOX), "Center"),
                    TextAlign::End => (x - BOX, Some(BOX), "Right"),
                };
                // Boîte de ligne ≈ 1,33 × la taille (Segoe UI Variable).
                let line = size * 1.33;
                let top = match baseline {
                    TextBaseline::Top => *y,
                    TextBaseline::Middle => y - line / 2.0,
                    TextBaseline::Bottom => y - line,
                };
                let fw = match weight {
                    FontWeight::Regular => "Normal",
                    FontWeight::Semibold => "SemiBold",
                    FontWeight::Bold => "Bold",
                    _ => "Normal",
                };
                let _ = write!(
                    out,
                    "<TextBlock Canvas.Left=\"{}\" Canvas.Top=\"{}\" Text=\"{}\" Foreground=\"{}\" FontSize=\"{}\" FontWeight=\"{}\" TextAlignment=\"{}\" TextWrapping=\"NoWrap\" LineStackingStrategy=\"BlockLineHeight\" LineHeight=\"{}\" IsTextScaleFactorEnabled=\"False\"",
                    n(left),
                    n(top),
                    esc(text),
                    color(*c),
                    n(*size),
                    fw,
                    ta,
                    n(line)
                );
                if let Some(w) = width {
                    let _ = write!(out, " Width=\"{}\"", n(w));
                }
                out.push_str("/>");
            }
            DrawOp::PushClip(r) => {
                depth += 1;
                let _ = write!(
                    out,
                    "<Canvas><Canvas.Clip><RectangleGeometry Rect=\"{},{},{},{}\"/></Canvas.Clip>",
                    n(r.x),
                    n(r.y),
                    n(r.width.max(0.0)),
                    n(r.height.max(0.0))
                );
            }
            DrawOp::PopClip => {
                if depth > 0 {
                    depth -= 1;
                    out.push_str("</Canvas>");
                }
            }
            other => {
                nativeui_platform::report_unhandled(nativeui_platform::Platform::Windows, other)
            }
        }
    }
    for _ in 0..depth {
        out.push_str("</Canvas>");
    }
    out.push_str("</Canvas>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use nativeui_platform::{Drawing, Point, Rect};

    #[test]
    fn builds_balanced_xaml() {
        let mut d = Drawing::default();
        d.push_clip(Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        });
        let mut p = Path::new();
        p.move_to(0.0, 0.0).line_to(10.5, 20.25).close();
        d.fill_paint(
            p.clone(),
            Paint::Linear {
                from: Point::new(0.0, 0.0),
                to: Point::new(0.0, 50.0),
                stops: vec![
                    (0.0, Color::rgb(255, 0, 0)),
                    (1.0, Color::rgba(255, 0, 0, 0)),
                ],
            },
        );
        d.stroke(p, Stroke::new(2.0, Color::rgb(0, 0, 0)).dashed(&[4.0, 2.0]));
        d.text(
            50.0,
            25.0,
            "A < B & \"C\"",
            12.0,
            Color::rgb(1, 2, 3),
            TextAlign::Center,
            TextBaseline::Middle,
        );
        let x = to_xaml(
            &d.into_ops(),
            &LegacyFont {
                family: "Consolas",
                size: 12.0,
            },
        );
        assert!(x.contains("F1 M0,0 L10.5,20.25 Z"));
        assert!(x.contains("StrokeDashArray=\"2 1\""));
        assert!(x.contains("A &lt; B &amp; &quot;C&quot;"));
        assert!(x.contains("TextAlignment=\"Center\""));
        assert_eq!(
            x.matches("<Canvas").count() - x.matches("<Canvas.Clip>").count(),
            x.matches("</Canvas>").count()
        );
    }
}
