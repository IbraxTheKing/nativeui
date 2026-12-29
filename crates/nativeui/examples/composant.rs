//! Composant personnalisé : un cadran dessiné dans un `Canvas`, qui se place
//! et se configure comme un widget de NativeUI. Voir
//! `docs/guides/composants.md`.
//!
//! ```sh
//! cargo run -p nativeui --example composant
//! ```

use std::f64::consts::PI;

use nativeui::prelude::*;

/// Cadran de 0 à 100. On règle la valeur avec les flèches ou la souris.
#[derive(Clone)]
struct Dial {
    canvas: Canvas,
    value: Property<f64>,
}

// C'est tout ce qu'il faut pour les méthodes de `WidgetExt` et les layouts.
impl Widget for Dial {
    fn widget_id(&self) -> WidgetId {
        self.canvas.widget_id()
    }
}

/// Le cadran s'ouvre en bas : de 225° à −45°.
fn angle(value: f64) -> f64 {
    PI * (1.25 - 1.5 * value / 100.0)
}

fn arc(cx: f64, cy: f64, r: f64, from: f64, to: f64) -> Path {
    let mut path = Path::new();
    for i in 0..=48 {
        let a = angle(from + (to - from) * f64::from(i) / 48.0);
        let (x, y) = (cx + r * a.cos(), cy - r * a.sin());
        if i == 0 {
            path.move_to(x, y)
        } else {
            path.line_to(x, y)
        };
    }
    path
}

impl Dial {
    fn new(title: &str) -> Self {
        let dial = Self {
            canvas: Canvas::new(),
            value: Property::new(0.0),
        };
        dial.set_minimum_size(180, 180);

        // Un widget dessiné n'a pas de sens pour un lecteur d'écran : le dire.
        dial.set_accessible_role(AccessibleRole::ProgressBar);
        dial.set_accessible_name(title);

        let (canvas, value) = (dial.canvas.clone(), dial.value.clone());
        dial.canvas.on_draw(move |width, height| {
            let look = canvas.appearance();
            let v = value.get();
            let (cx, cy, r) = (width / 2.0, height / 2.0, width.min(height) / 2.0 - 12.0);
            let text = if look.dark {
                Color::rgb(255, 255, 255)
            } else {
                Color::rgb(30, 30, 30)
            };
            let mut d = Drawing::new();
            d.stroke(
                arc(cx, cy, r, 0.0, 100.0),
                Stroke::new(12.0, text.with_alpha(30)),
            );
            if v > 0.0 {
                d.stroke(arc(cx, cy, r, 0.0, v), Stroke::new(12.0, look.accent));
            }
            d.text(
                cx,
                cy,
                format!("{v:.0} %"),
                28.0,
                text,
                TextAlign::Center,
                TextBaseline::Middle,
            );
            d
        });

        // Redessiner quand la valeur ou le thème change.
        let canvas = dial.canvas.clone();
        dial.value.changed().connect(move |_| canvas.update());
        let canvas = dial.canvas.clone();
        dial.canvas
            .appearance_changed()
            .connect(move |_| canvas.update());

        let value = dial.value.clone();
        dial.canvas.key_pressed().connect(move |e| {
            let step = match e.key {
                Key::Right | Key::Up => 5.0,
                Key::Left | Key::Down => -5.0,
                _ => return,
            };
            value.update(|v| *v = (*v + step).clamp(0.0, 100.0));
        });
        let (canvas, value) = (dial.canvas.clone(), dial.value.clone());
        dial.canvas.pointer().connect(move |e| {
            if e.phase == PointerPhase::Up || e.button != MouseButton::Primary {
                return;
            }
            canvas.set_focus();
            let (width, height) = canvas.size();
            let a = f64::from(height / 2.0 - e.y).atan2(f64::from(e.x - width / 2.0));
            // Sous le cadran, `atan2` passe à −180° : remettre dans le bon tour.
            let a = if a < -PI / 2.0 { a + 2.0 * PI } else { a };
            value.set(((1.25 - a / PI) / 1.5 * 100.0).clamp(0.0, 100.0).round());
        });
        dial
    }

    /// Valeur observable, à lier au reste de l'interface.
    fn value(&self) -> &Property<f64> {
        &self.value
    }
}

fn main() {
    let app = Application::new("org.nativeui.composant");
    let window = MainWindow::new();
    window.set_window_title("Composant personnalisé");
    window.resize(360, 360);

    let dial = Dial::new("Volume");
    dial.value().set(40.0);
    dial.set_vexpand(true);

    // Un curseur natif lié à la même valeur, dans les deux sens.
    let slider = Slider::new(0.0, 100.0, 1.0);
    slider.bind_value(dial.value());
    let value = dial.value().clone();
    slider.value_changed().connect(move |v| value.set(*v));

    let page = VBoxLayout::with_spacing(16);
    page.set_padding(24);
    page.add_widget(&dial);
    page.add_widget(&slider);
    window.set_central_widget(&page);
    window.show();
    app.exec();
}
