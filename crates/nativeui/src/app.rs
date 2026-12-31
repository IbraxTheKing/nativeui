use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use nativeui_core::{Context, Signal};
use nativeui_platform::{Appearance, Backend, Capabilities, Color, ColorScheme, FileDialog, FileDialogMode, FileFilter, LifecycleEvent, PlatformResult, UiEvent};

use crate::widget::Widget;

thread_local! {
    /// Application en service, pour [`Application::instance`].
    static INSTANCE: RefCell<Option<Application>> = const { RefCell::new(None) };
}

/// Équivalent de `QApplication` : doit être créée avant tout widget.
#[derive(Clone)]
pub struct Application {
    ctx: Context,
    app_id: Rc<str>,
    appearance_changed: Signal<Appearance>,
    lifecycle: Signal<LifecycleEvent>,
}

impl Application {
    /// Crée l'application avec le backend natif de l'OS courant.
    ///
    /// # Panics
    /// Si l'interface du système est indisponible (aucun affichage, par
    /// exemple) ; [`Application::try_new`] rend l'erreur.
    pub fn new(app_id: &str) -> Self {
        match Self::try_new(app_id) {
            Ok(app) => app,
            Err(e) => panic!("NativeUI : {e}"),
        }
    }

    /// Comme [`Application::new`], mais rend l'erreur du système au lieu de
    /// paniquer.
    pub fn try_new(app_id: &str) -> PlatformResult<Self> {
        #[cfg(feature = "devtools")]
        let backend = nativeui_devtools::wrap(default_backend)?;
        #[cfg(not(feature = "devtools"))]
        let backend = default_backend()?;
        Ok(Self::with_backend(app_id, backend))
    }

    /// Crée l'application avec un backend fourni (tests, backend tiers).
    pub fn with_backend(app_id: &str, backend: Rc<dyn Backend>) -> Self {
        let ctx = Context::install(backend);
        let appearance_changed = Signal::new();
        let s = appearance_changed.clone();
        ctx.on_app_event(Rc::new(move |e| {
            if let UiEvent::Appearance(a) = e {
                s.emit(a)
            }
        }));
        let lifecycle = Signal::new();
        let l = lifecycle.clone();
        ctx.on_app_event(Rc::new(move |e| {
            if let UiEvent::Lifecycle(ev) = e {
                l.emit(ev)
            }
        }));
        let app = Self { ctx, app_id: app_id.into(), appearance_changed, lifecycle };
        let previous = INSTANCE.with(|i| i.replace(Some(app.clone())));
        drop(previous);
        app
    }

    /// Étapes du cycle de vie de l'application (démarrage, arrêt, et sur
    /// mobile suspension/reprise). Fenêtre active : `MainWindow::active_changed`.
    /// Garanties : `docs/architecture/cycle-de-vie-et-threads.md`.
    pub fn lifecycle(&self) -> &Signal<LifecycleEvent> {
        &self.lifecycle
    }

    /// Application courante (comme `qApp`) : la même que celle rendue par
    /// [`Application::new`], signaux et identifiant compris.
    pub fn instance() -> Option<Self> {
        INSTANCE.with(|i| i.borrow().clone())
    }

    /// Thème affiché, accent et réglages d'accessibilité du système.
    pub fn appearance(&self) -> Appearance {
        self.ctx.appearance()
    }

    /// Émis quand le thème, l'accent ou les réglages du système changent.
    pub fn appearance_changed(&self) -> &Signal<Appearance> {
        &self.appearance_changed
    }

    /// Copie du texte dans le presse-papiers.
    pub fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        crate::clipboard::set_text(text)
    }

    /// Ouvre une adresse avec l'application par défaut (navigateur…).
    pub fn open_url(&self, url: &str) -> PlatformResult<()> {
        self.ctx.open_uri(url)
    }

    /// Notification du système ([`Capability::SystemNotifications`](nativeui_platform::Capability::SystemNotifications)).
    pub fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        self.ctx.notify(title, body)
    }

    /// Annonce `text` aux lecteurs d'écran (« Fichier enregistré »).
    /// [`Capability::AccessibilityAnnouncements`](nativeui_platform::Capability::AccessibilityAnnouncements)
    pub fn announce(&self, text: &str, politeness: nativeui_platform::Politeness) -> PlatformResult<()> {
        self.ctx.announce(None, text, politeness)
    }

    /// Langue du système (« fr-FR »).
    pub fn locale(&self) -> String {
        self.ctx.locale()
    }

    /// Choisir un fichier à ouvrir (`None` : annulé).
    pub fn pick_file(&self, window: &impl Widget, title: &str, filters: &[FileFilter], done: impl FnOnce(Option<PathBuf>) + 'static) -> PlatformResult<()> {
        let d = FileDialog { mode: FileDialogMode::OpenFile, title: title.into(), filters: filters.to_vec(), ..Default::default() };
        crate::system::show_file_dialog(Some(window as &dyn Widget), d, move |p| done(p.into_iter().next()))
    }

    /// Choisir où enregistrer un fichier (`None` : annulé).
    pub fn save_file(
        &self,
        window: &impl Widget,
        title: &str,
        suggested: &str,
        filters: &[FileFilter],
        done: impl FnOnce(Option<PathBuf>) + 'static,
    ) -> PlatformResult<()> {
        let d = FileDialog {
            mode: FileDialogMode::Save,
            title: title.into(),
            file_name: Some(suggested.into()),
            filters: filters.to_vec(),
            ..Default::default()
        };
        crate::system::show_file_dialog(Some(window as &dyn Widget), d, move |p| done(p.into_iter().next()))
    }

    /// Identifiant donné à [`Application::new`].
    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    /// Lance la boucle d'événements. Rend la main quand la dernière fenêtre
    /// est fermée ou que [`Application::quit`] est appelée. Sur mobile, le
    /// système tient la boucle : `exec` rend la main **tout de suite** et
    /// l'interface continue de vivre. Ce que l'application garde doit donc
    /// appartenir à ses callbacks, et la fin se traite sur
    /// `LifecycleEvent::ApplicationClosing`, pas après `exec`.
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

    /// Ferme l'application : [`Application::exec`] rend la main.
    pub fn quit(&self) {
        self.ctx.quit();
    }

    /// Quitter à la fermeture de la dernière fenêtre ? Oui par défaut.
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

#[cfg(any(target_os = "android", feature = "android-hote"))]
fn default_backend() -> PlatformResult<Rc<dyn Backend>> {
    Ok(nativeui_backend_android::AndroidBackend::new()?)
}

#[cfg(all(target_os = "linux", not(feature = "android-hote")))]
fn default_backend() -> PlatformResult<Rc<dyn Backend>> {
    Ok(nativeui_backend_gtk::GtkBackend::new()?)
}

#[cfg(all(target_os = "macos", not(feature = "android-hote")))]
fn default_backend() -> PlatformResult<Rc<dyn Backend>> {
    Ok(nativeui_backend_appkit::AppKitBackend::new()?)
}

#[cfg(all(target_os = "ios", not(feature = "android-hote")))]
fn default_backend() -> PlatformResult<Rc<dyn Backend>> {
    Ok(nativeui_backend_uikit::UiKitBackend::new()?)
}

#[cfg(all(windows, not(feature = "android-hote")))]
fn default_backend() -> PlatformResult<Rc<dyn Backend>> {
    Ok(nativeui_backend_winui::WinUiBackend::new()?)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows, target_os = "android", target_os = "ios", feature = "android-hote")))]
fn default_backend() -> PlatformResult<Rc<dyn Backend>> {
    Err("le backend natif de cette plateforme n'est pas encore disponible (utilisez Application::with_backend)".into())
}

/// Clair / sombre / système, depuis n'importe quel point de l'application
/// (un thème choisi dans un menu, par exemple).
pub fn set_color_scheme(scheme: ColorScheme) {
    crate::widget::ctx().set_color_scheme(scheme);
}

/// Couleur d'accent de l'application (`None` = celle du système), depuis
/// n'importe quel point de l'application.
pub fn set_accent_color(color: Option<Color>) {
    crate::widget::ctx().set_accent_color(color);
}
