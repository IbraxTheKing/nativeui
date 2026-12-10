use std::rc::Rc;

use nativeui_core::Context;
use nativeui_platform::{Backend, Capabilities, Color, ColorScheme};

/// Équivalent de `QApplication` : doit être créée avant tout widget.
#[derive(Clone)]
pub struct Application {
    ctx: Context,
    app_id: Rc<str>,
}

impl Application {
    /// Crée l'application avec le backend natif de l'OS courant.
    pub fn new(app_id: &str) -> Self {
        Self::with_backend(app_id, default_backend())
    }

    /// Crée l'application avec un backend fourni (tests, backend tiers).
    pub fn with_backend(app_id: &str, backend: Rc<dyn Backend>) -> Self {
        let ctx = Context::install(backend);
        Self { ctx, app_id: app_id.into() }
    }

    /// Application courante (comme `qApp`).
    pub fn instance() -> Option<Self> {
        Context::try_current().map(|ctx| Self { ctx, app_id: "".into() })
    }

    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    /// Lance la boucle d'événements. Rend la main quand la dernière fenêtre
    /// est fermée ou que [`Application::quit`] est appelée.
    ///
    /// Avec `NATIVEUI_AUTO_SCREENSHOT=chemin.png`, la première fenêtre est
    /// capturée après `NATIVEUI_AUTO_SCREENSHOT_DELAY` ms (3000 par défaut)
    /// puis l'application se ferme — utile en CI et pour la documentation.
    pub fn exec(&self) -> i32 {
        if let Ok(path) = std::env::var("NATIVEUI_AUTO_SCREENSHOT") {
            let delay = std::env::var("NATIVEUI_AUTO_SCREENSHOT_DELAY").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
            let ctx = self.ctx.clone();
            let mut once = Some(path);
            self.ctx.start_timer(
                delay,
                Box::new(move || {
                    if let (Some(path), Some(w)) = (once.take(), ctx.windows().first().copied()) {
                        if let Err(e) = ctx.grab_to_png(w, std::path::Path::new(&path)) {
                            eprintln!("NativeUI : capture impossible : {e}");
                        }
                    }
                    ctx.quit();
                    false
                }),
            );
        }
        self.ctx.run();
        0
    }

    pub fn quit(&self) {
        self.ctx.quit();
    }

    pub fn set_quit_on_last_window_closed(&self, v: bool) {
        self.ctx.set_quit_on_last_window_closed(v);
    }

    /// Clair / sombre / système.
    pub fn set_color_scheme(&self, scheme: ColorScheme) {
        self.ctx.set_color_scheme(scheme);
    }

    /// Couleur d'accent de l'application (`None` = celle du système).
    pub fn set_accent_color(&self, color: Option<Color>) {
        self.ctx.set_accent_color(color);
    }

    /// Plateforme, toolkit et matériaux disponibles.
    pub fn capabilities(&self) -> Capabilities {
        self.ctx.capabilities().clone()
    }
}

#[cfg(target_os = "linux")]
fn default_backend() -> Rc<dyn Backend> {
    match nativeui_backend_gtk::GtkBackend::new() {
        Ok(b) => b,
        Err(e) => panic!("NativeUI : {e}"),
    }
}

#[cfg(target_os = "macos")]
fn default_backend() -> Rc<dyn Backend> {
    match nativeui_backend_appkit::AppKitBackend::new() {
        Ok(b) => b,
        Err(e) => panic!("NativeUI : {e}"),
    }
}

#[cfg(windows)]
fn default_backend() -> Rc<dyn Backend> {
    match nativeui_backend_winui::WinUiBackend::new() {
        Ok(b) => b,
        Err(e) => panic!("NativeUI : {e}"),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn default_backend() -> Rc<dyn Backend> {
    panic!(
        "NativeUI : le backend natif de cette plateforme n'est pas encore disponible \
         (utilisez Application::with_backend)"
    )
}
