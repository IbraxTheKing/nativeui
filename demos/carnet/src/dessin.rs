//! Surface dessinée et gestes : glisser déplace, pincer agrandit, toucher
//! deux fois remet en place.

use std::cell::Cell;
use std::rc::Rc;

use nativeui::prelude::*;
use nativeui_mobile::{Gesture, GestureDetector, GesturePhase};

#[derive(Clone, Copy)]
struct View {
    x: f64,
    y: f64,
    scale: f64,
}

const HOME: View = View {
    x: 0.0,
    y: 0.0,
    scale: 1.0,
};

pub fn page() -> VBoxLayout {
    let body = VBoxLayout::with_spacing(12);
    body.set_padding(20);
    let title = Label::new("Dessin");
    title.set_text_style(TextStyle::LargeTitle);
    body.add_widget(&title);
    let status = Label::new("Glissez, pincez ou touchez deux fois.");
    status.set_tone(Tone::Dim);
    body.add_widget(&status);

    let canvas = Canvas::new();
    canvas.set_vexpand(true);
    canvas.set_accessible_name("Surface de dessin");
    let view = Rc::new(Cell::new(HOME));
    let (v, c) = (view.clone(), canvas.clone());
    canvas.on_draw(move |w, h| {
        let (view, look) = (v.get(), c.appearance());
        let mut d = Drawing::new();
        d.fill(
            Path::rounded_rect(Rect::new(0.0, 0.0, w, h), 20.0),
            look.accent.with_alpha(28),
        );
        d.push_clip(Rect::new(0.0, 0.0, w, h));
        let (cx, cy) = (w / 2.0 + view.x, h / 2.0 + view.y);
        for i in 0..5 {
            let r = (150.0 - 28.0 * i as f64) * view.scale;
            d.fill(
                Path::circle(cx, cy, r),
                look.accent.with_alpha(40 + 40 * i as u8),
            );
        }
        d.pop_clip();
        d
    });

    let (before, c) = (Rc::new(Cell::new(HOME)), canvas.clone());
    GestureDetector::attach(&canvas)
        .recognized()
        .connect(move |g| {
            let start = before.get();
            match *g {
                Gesture::Tap { count: 2, .. } => view.set(HOME),
                Gesture::Pan { dx, dy, .. } => view.set(View {
                    x: start.x + dx as f64,
                    y: start.y + dy as f64,
                    ..start
                }),
                Gesture::Pinch { scale, .. } => view.set(View {
                    scale: (start.scale * scale as f64).clamp(0.3, 4.0),
                    ..start
                }),
                _ => {}
            }
            if let Gesture::Pan {
                phase: GesturePhase::Ended,
                ..
            }
            | Gesture::Pinch {
                phase: GesturePhase::Ended,
                ..
            }
            | Gesture::Tap { .. } = g
            {
                before.set(view.get());
            }
            let v = view.get();
            status.set_text(format!(
                "Position {:.0}, {:.0} · taille {:.0} %",
                v.x,
                v.y,
                v.scale * 100.0
            ));
            c.update();
        });
    body.add_widget(&canvas);
    body
}
