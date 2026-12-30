//! Un contrôle du système que NativeUI n'a pas, placé comme un widget
//! NativeUI. Voir `docs/architecture/extensions-natives.md`.
//!
//! ```sh
//! cargo run -p nativeui --example vue_native
//! ```

use nativeui::native::NativeView;
use nativeui::prelude::*;

/// Niveau de charge : `GtkLevelBar` sous Linux.
#[cfg(target_os = "linux")]
fn level(value: f64) -> PlatformResult<NativeView> {
    use nativeui::native::gtk::{self, gtk::LevelBar};
    let bar = LevelBar::for_interval(0.0, 5.0);
    bar.set_mode(gtk::gtk::LevelBarMode::Discrete);
    bar.set_value(value);
    gtk::embed(&bar)
}

/// Niveau de charge : `NSLevelIndicator` sous macOS.
#[cfg(target_os = "macos")]
fn level(value: f64) -> PlatformResult<NativeView> {
    use nativeui::native::appkit::{self, objc2::MainThreadMarker, objc2_app_kit::NSLevelIndicator};
    let bar = NSLevelIndicator::new(MainThreadMarker::new().expect("thread de l'interface"));
    bar.setMaxValue(5.0);
    bar.setDoubleValue(value);
    appkit::embed(&bar)
}

/// Ailleurs : rien de natif dans cet exemple.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn level(_value: f64) -> PlatformResult<NativeView> {
    Err("pas de niveau natif dans cet exemple".into())
}

fn main() {
    let app = Application::new("ax.ibr.nativeui.vue-native");
    let window = MainWindow::new();
    window.set_window_title("Vue native");
    window.resize(360, 160);

    let page = VBoxLayout::with_spacing(12);
    page.set_padding(24);
    page.add_widget(&Label::new("Charge de la batterie"));
    match level(3.0) {
        Ok(bar) => page.add_widget(&bar),
        // Pas de vue native : un contrôle commun fait l'affaire, et on le dit.
        Err(e) => {
            eprintln!("{e}");
            let bar = ProgressBar::new();
            bar.set_value(0.6);
            page.add_widget(&bar);
        }
    }
    window.set_central_widget(&page);
    window.show();
    if let Ok(path) = std::env::var("NATIVEUI_CAPTURE") {
        let (w, a) = (window.clone(), app.clone());
        Timer::single_shot(800, move || {
            w.grab(std::path::Path::new(&path)).expect("capture");
            a.quit();
        });
    }
    app.exec();
}
