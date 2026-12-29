//! Aperçu d'une application mobile sur le desktop : pile d'écrans, retour,
//! zone sûre, gestes à la souris. L'encoche et la barre du bas sont simulées,
//! le backend desktop n'en a pas.
//!
//! ```sh
//! cargo run -p nativeui-mobile --example apercu_mobile
//! cargo run -p nativeui-mobile --example apercu_mobile -- note/2
//! ```

use nativeui::prelude::*;
use nativeui_core::Context;
use nativeui_mobile::{
    Gesture, GestureDetector, Insets, Navigator, SafeArea, Screen, ScreenInfo, ScreenMetrics,
};
use nativeui_platform::UiEvent;

const NOTES: [&str; 4] = ["Courses", "Idées", "Voyage", "Réunion"];

fn page(title: &str) -> VBoxLayout {
    let page = VBoxLayout::with_spacing(12);
    page.set_padding(16);
    let heading = Label::new(title);
    heading.set_text_style(TextStyle::Title);
    page.add_widget(&heading);
    page
}

fn list(nav: &Navigator) -> Screen {
    let page = page("Notes");
    for (i, name) in NOTES.iter().enumerate() {
        let open = PushButton::new(name);
        let nav = nav.clone();
        open.clicked().connect(move |_| {
            if let Err(e) = nav.push(&format!("note/{i}")) {
                eprintln!("{e}");
            }
        });
        page.add_widget(&open);
    }
    page.add_stretch();
    Screen::new("Notes", &page)
}

fn note(nav: &Navigator, id: &str) -> Screen {
    let title = id
        .parse::<usize>()
        .ok()
        .and_then(|i| NOTES.get(i))
        .copied()
        .unwrap_or("Note introuvable");
    let page = page(title);
    let info = Label::new("Touchez, glissez ou appuyez longtemps ci-dessous.");
    page.add_widget(&info);

    let pad = Canvas::new();
    pad.set_vexpand(true);
    let accent = pad.appearance().accent;
    pad.on_draw(move |w, h| {
        let mut d = Drawing::new();
        d.fill(
            Path::rounded_rect(Rect::new(0.0, 0.0, w, h), 16.0),
            accent.with_alpha(40),
        );
        d
    });
    let i = info.clone();
    GestureDetector::attach(&pad)
        .recognized()
        .connect(move |g| {
            i.set_text(match g {
                Gesture::Tap { count, .. } => format!("Toucher × {count}"),
                Gesture::LongPress { .. } => "Appui long".into(),
                Gesture::Pan { dx, dy, .. } => format!("Glissement {dx:.0}, {dy:.0}"),
                Gesture::Swipe {
                    direction,
                    velocity,
                } => format!("Balayage {direction:?} à {velocity:.0} px/s"),
                Gesture::Pinch { scale, .. } => format!("Pincement × {scale:.2}"),
                _ => return,
            });
        });
    page.add_widget(&pad);

    let back = PushButton::new("Retour");
    let nav = nav.clone();
    back.clicked().connect(move |_| {
        nav.back();
    });
    page.add_widget(&back);
    Screen::new(title, &page)
}

fn main() {
    let app = Application::new("org.nativeui.apercu-mobile");
    let window = MainWindow::new();
    window.set_window_title("Notes");
    window.resize(390, 760);
    let info = ScreenInfo::of(&window);

    let nav = Navigator::new();
    let n = nav.clone();
    nav.register("notes", move |_| list(&n));
    let n = nav.clone();
    nav.register("note", move |id| note(&n, id));
    nav.handle_back(&window);
    let routes: Vec<String> = std::iter::once("notes".to_string())
        .chain(std::env::args().skip(1))
        .collect();
    if let Err(e) = nav.restore(&routes) {
        eprintln!("{e}");
        std::process::exit(2);
    }

    window.set_central_widget(&SafeArea::new(&info, &nav));
    let (w, n) = (window.clone(), nav.clone());
    nav.changed()
        .connect(move |_| w.set_window_title(&n.title()));
    window.show();

    // Un vrai backend mobile envoie cet événement lui-même.
    let id = window.widget_id();
    Timer::single_shot(100, move || {
        let metrics = ScreenMetrics {
            width: 390.0,
            height: 760.0,
            safe_area: Insets::new(44.0, 0.0, 28.0, 0.0),
            ..Default::default()
        };
        Context::current().dispatch(UiEvent::ScreenChanged {
            window: id,
            metrics,
        });
    });
    app.exec();
}
