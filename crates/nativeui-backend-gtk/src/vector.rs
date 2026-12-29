//! Dessin vectoriel d'un `Canvas` (chemins, dégradés, textes positionnés)
//! rastérisé par cairo, textes par Pango : les opérations ajoutées aux
//! `DrawOp` de base (rectangles et texte du canvas).

use adw::prelude::*;
use gtk::{cairo, pango};

use nativeui_platform::{
    Color, DrawOp, FontWeight, LineCap, LineJoin, Paint, PathSeg, TextAlign, TextBaseline,
};

/// Opération rendue par cairo (et non par le snapshot de base).
pub(crate) fn is_vector(op: &DrawOp) -> bool {
    matches!(
        op,
        DrawOp::Path { .. } | DrawOp::TextAt { .. } | DrawOp::PushClip(_) | DrawOp::PopClip
    )
}

pub(crate) fn render(widget: &gtk::Widget, cr: &cairo::Context, ops: &[DrawOp]) {
    for op in ops {
        match op {
            DrawOp::Path { path, fill, stroke } => {
                cr.new_path();
                for s in &path.segs {
                    match s {
                        PathSeg::MoveTo(p) => cr.move_to(p.x, p.y),
                        PathSeg::LineTo(p) => cr.line_to(p.x, p.y),
                        PathSeg::CubicTo(a, b, p) => cr.curve_to(a.x, a.y, b.x, b.y, p.x, p.y),
                        PathSeg::Close => cr.close_path(),
                    }
                }
                if let Some(f) = fill {
                    set_paint(cr, f);
                    if stroke.is_some() {
                        let _ = cr.fill_preserve();
                    } else {
                        let _ = cr.fill();
                    }
                }
                if let Some(s) = stroke {
                    set_paint(cr, &s.paint);
                    cr.set_line_width(s.width);
                    cr.set_line_cap(match s.cap {
                        LineCap::Butt => cairo::LineCap::Butt,
                        LineCap::Round => cairo::LineCap::Round,
                        LineCap::Square => cairo::LineCap::Square,
                    });
                    cr.set_line_join(match s.join {
                        LineJoin::Miter => cairo::LineJoin::Miter,
                        LineJoin::Round => cairo::LineJoin::Round,
                        LineJoin::Bevel => cairo::LineJoin::Bevel,
                    });
                    cr.set_dash(&s.dash, 0.0);
                    let _ = cr.stroke();
                    cr.set_dash(&[], 0.0);
                }
            }
            DrawOp::TextAt {
                x: ax,
                y: ay,
                text,
                size,
                weight,
                color,
                align,
                baseline,
                tabular,
            } => {
                let layout = widget.create_pango_layout(Some(text));
                let mut font = widget
                    .pango_context()
                    .font_description()
                    .unwrap_or_default();
                font.set_absolute_size(size * pango::SCALE as f64);
                font.set_weight(match weight {
                    FontWeight::Regular => pango::Weight::Normal,
                    FontWeight::Semibold => pango::Weight::Semibold,
                    FontWeight::Bold => pango::Weight::Bold,
                    _ => pango::Weight::Normal,
                });
                layout.set_font_description(Some(&font));
                if *tabular {
                    let attrs = pango::AttrList::new();
                    attrs.insert(pango::AttrFontFeatures::new("tnum 1"));
                    layout.set_attributes(Some(&attrs));
                }
                let (lw, lh) = layout.pixel_size();
                let x = match align {
                    TextAlign::Start => *ax,
                    TextAlign::Center => ax - lw as f64 / 2.0,
                    TextAlign::End => ax - lw as f64,
                };
                let y = match baseline {
                    TextBaseline::Top => *ay,
                    TextBaseline::Middle => ay - lh as f64 / 2.0,
                    TextBaseline::Bottom => ay - lh as f64,
                };
                set_color(cr, *color);
                cr.move_to(x, y);
                pangocairo::functions::show_layout(cr, &layout);
            }
            DrawOp::PushClip(r) => {
                let _ = cr.save();
                cr.rectangle(r.x, r.y, r.width, r.height);
                cr.clip();
            }
            DrawOp::PopClip => {
                let _ = cr.restore();
            }
            // Opérations de base : rendues par le canvas (snapshot GSK).
            DrawOp::Rect { .. } | DrawOp::Text { .. } => {}
            other => nativeui_platform::report_unhandled(nativeui_platform::Platform::Linux, other),
        }
    }
}
fn set_color(cr: &cairo::Context, c: Color) {
    let [r, g, b, a] = c.to_f32();
    cr.set_source_rgba(r as f64, g as f64, b as f64, a as f64);
}

fn set_paint(cr: &cairo::Context, p: &Paint) {
    match p {
        Paint::Solid(c) => set_color(cr, *c),
        Paint::Linear { from, to, stops } => {
            let g = cairo::LinearGradient::new(from.x, from.y, to.x, to.y);
            for (o, c) in stops {
                let [r, gg, b, a] = c.to_f32();
                g.add_color_stop_rgba(*o as f64, r as f64, gg as f64, b as f64, a as f64);
            }
            let _ = cr.set_source(&g);
        }
        other => nativeui_platform::report_unhandled(nativeui_platform::Platform::Linux, other),
    }
}
