//! Outils de test : backend « headless » qui enregistre les mutations, et
//! jeux de capacités représentatifs de chaque OS.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use nativeui_platform::*;

/// Réponse attendue par un dialogue.
pub type DialogDone = Box<dyn FnOnce(DialogResponse)>;
/// Réponse attendue par un sélecteur de fichiers.
pub type FileDialogDone = Box<dyn FnOnce(Vec<PathBuf>)>;

/// Réponse attendue par une demande d'autorisation.
pub type PermissionDone = Box<dyn FnOnce(PermissionStatus)>;

/// Réponse attendue par une impression.
pub type PrintDone = Box<dyn FnOnce(PlatformResult<bool>)>;

/// Document confié à l'impression.
pub struct PrintJob {
    /// Titre du document.
    pub title: String,
    /// Contenu du PDF au moment de la demande.
    pub pdf: Vec<u8>,
    /// À appeler avec la réponse du système.
    pub done: PrintDone,
}

/// Raccourci global réservé.
pub struct GlobalShortcutEntry {
    /// Combinaison demandée.
    pub shortcut: Shortcut,
    /// Description montrée à l'utilisateur.
    pub description: String,
    pressed: Rc<dyn Fn()>,
}

/// Backend sans affichage : enregistre tout ce qu'il reçoit.
pub struct RecordingBackend {
    /// Capacités annoncées.
    pub caps: Capabilities,
    /// Mutations reçues.
    pub log: RefCell<Vec<Mutation>>,
    sink: RefCell<Option<EventSink>>,
    next_timer: Cell<u64>,
    /// Presse-papiers simulé.
    pub clipboard: RefCell<Option<String>>,
    /// Dialogues ouverts, en attente d'une réponse ([`RecordingBackend::answer_dialog`]).
    pub dialogs: RefCell<Vec<(Dialog, DialogDone)>>,
    /// Sélecteurs de fichiers ouverts ([`RecordingBackend::answer_file_dialog`]).
    pub file_dialogs: RefCell<Vec<(FileDialog, FileDialogDone)>>,
    /// Chemins mis à la corbeille (supprimés pour de bon par ce backend).
    pub trashed: RefCell<Vec<PathBuf>>,
    /// Closures postées par le `Dispatcher` (voir [`RecordingBackend::run_pending`]).
    posted: Arc<QueueDispatcher>,
    /// Adresses ouvertes par `Backend::open_uri` (rien n'est lancé).
    pub opened_uris: RefCell<Vec<String>>,
    /// Annonces aux lecteurs d'écran (`Backend::announce`).
    pub announcements: RefCell<Vec<(Option<WidgetId>, String, Politeness)>>,
    /// Dernière demande de clavier virtuel.
    pub soft_keyboard: Cell<Option<(WidgetId, bool)>>,
    /// Dernier verrouillage d'orientation.
    pub orientation_lock: Cell<Option<(WidgetId, OrientationLock)>>,
    /// Autorisations demandées, en attente de réponse.
    pub permissions: RefCell<Vec<(Permission, PermissionDone)>>,
    /// Impressions demandées, en attente de réponse.
    pub prints: RefCell<Vec<PrintJob>>,
    /// Contenus partagés.
    pub shared: RefCell<Vec<ShareContent>>,
    /// Raccourcis globaux actifs, par jeton.
    pub global_shortcuts: RefCell<std::collections::BTreeMap<u64, GlobalShortcutEntry>>,
    /// Schéma demandé par l'application.
    pub scheme: Cell<ColorScheme>,
    /// Accent demandé par l'application.
    pub accent: Cell<Option<Color>>,
    /// Minuteurs démarrés et pas encore arrêtés.
    timers: RefCell<Vec<(TimerToken, Box<dyn FnMut() -> bool>)>>,
}

impl RecordingBackend {
    /// Backend qui annonce ces capacités.
    pub fn new(caps: Capabilities) -> Rc<Self> {
        Rc::new(Self { caps, log: RefCell::new(Vec::new()), sink: RefCell::new(None), next_timer: Cell::new(1), clipboard: RefCell::new(None), dialogs: RefCell::new(Vec::new()), file_dialogs: RefCell::new(Vec::new()), trashed: RefCell::new(Vec::new()), announcements: RefCell::new(Vec::new()), opened_uris: RefCell::new(Vec::new()), soft_keyboard: Cell::new(None), orientation_lock: Cell::new(None), permissions: RefCell::new(Vec::new()), posted: Arc::new(QueueDispatcher::default()), scheme: Cell::new(ColorScheme::System),
            accent: Cell::new(None),
            timers: RefCell::new(Vec::new()), prints: RefCell::default(), shared: RefCell::default(), global_shortcuts: RefCell::default() })
    }

    /// Simule l'appui sur un raccourci global. `false` : personne ne l'a réservé.
    pub fn press_global_shortcut(&self, shortcut: &Shortcut) -> bool {
        let f = self.global_shortcuts.borrow().values().find(|e| e.shortcut == *shortcut).map(|e| e.pressed.clone());
        f.map(|f| f()).is_some()
    }

    /// Simule une action utilisateur.
    pub fn fire(&self, event: UiEvent) {
        let sink = self.sink.borrow().clone();
        if let Some(s) = sink {
            s(event);
        }
    }

    /// Titre du plus ancien dialogue ouvert.
    pub fn dialog_title(&self) -> Option<String> {
        self.dialogs.borrow().first().map(|(d, _)| d.title.clone())
    }

    /// Répond au plus ancien dialogue ouvert. Renvoie `false` s'il n'y en a pas.
    pub fn answer_dialog(&self, button: Option<usize>, text: &str) -> bool {
        let first = { let mut d = self.dialogs.borrow_mut(); (!d.is_empty()).then(|| d.remove(0)) };
        match first {
            Some((_, done)) => {
                done(DialogResponse { button, text: text.into() });
                true
            }
            None => false,
        }
    }

    /// Répond au plus ancien sélecteur de fichiers.
    pub fn answer_file_dialog(&self, paths: Vec<PathBuf>) -> bool {
        let first = { let mut d = self.file_dialogs.borrow_mut(); (!d.is_empty()).then(|| d.remove(0)) };
        match first {
            Some((_, done)) => {
                done(paths);
                true
            }
            None => false,
        }
    }

    /// Mutations reçues depuis le dernier appel.
    pub fn take_log(&self) -> Vec<Mutation> {
        std::mem::take(&mut *self.log.borrow_mut())
    }

    /// Exécute les closures postées par le `Dispatcher` (y compris celles
    /// postées pendant l'exécution) ; renvoie leur nombre.
    pub fn run_pending(&self) -> usize {
        let mut n = 0;
        loop {
            let batch = std::mem::take(&mut *self.posted.0.lock().unwrap_or_else(|e| e.into_inner()));
            if batch.is_empty() {
                return n;
            }
            n += batch.len();
            for f in batch {
                f();
            }
        }
    }

    /// Exécute seulement les closures déjà postées (un tour de boucle) ;
    /// celles qu'elles postent attendent le tour suivant.
    pub fn run_posted_once(&self) -> usize {
        let batch = std::mem::take(&mut *self.posted.0.lock().unwrap_or_else(|e| e.into_inner()));
        let n = batch.len();
        for f in batch {
            f();
        }
        n
    }

    /// Closures postées et pas encore exécutées.
    pub fn pending_posts(&self) -> usize {
        self.posted.0.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Fait tourner une fois chaque minuteur actif (ceux qui renvoient
    /// `false` sont arrêtés).
    pub fn fire_timers(&self) {
        let mut timers = std::mem::take(&mut *self.timers.borrow_mut());
        timers.retain_mut(|(_, cb)| cb());
        let mut cur = self.timers.borrow_mut();
        timers.append(&mut cur);
        *cur = timers;
    }
}

/// `Dispatcher` de test : met les closures en file.
#[derive(Default)]
struct QueueDispatcher(std::sync::Mutex<Vec<Box<dyn FnOnce() + Send + 'static>>>);
impl Dispatcher for QueueDispatcher {
    fn invoke(&self, f: Box<dyn FnOnce() + Send + 'static>) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push(f);
    }
}

impl Backend for RecordingBackend {
    fn capabilities(&self) -> Capabilities {
        self.caps.clone()
    }
    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
    }
    fn apply(&self, mutation: Mutation) {
        self.log.borrow_mut().push(mutation);
    }
    fn set_color_scheme(&self, scheme: ColorScheme) {
        self.scheme.set(scheme);
    }
    fn set_accent_color(&self, color: Option<Color>) {
        self.accent.set(color);
    }
    fn run(&self) {}
    fn quit(&self) {}
    fn start_timer(&self, _: u64, cb: Box<dyn FnMut() -> bool>) -> TimerToken {
        let id = self.next_timer.get();
        self.next_timer.set(id + 1);
        self.timers.borrow_mut().push((TimerToken(id), cb));
        TimerToken(id)
    }
    fn stop_timer(&self, token: TimerToken) {
        self.timers.borrow_mut().retain(|(t, _)| *t != token);
    }
    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        self.posted.clone()
    }
    fn appearance(&self) -> Appearance {
        Appearance::default()
    }
    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        self.opened_uris.borrow_mut().push(uri.to_string());
        Ok(())
    }
    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        *self.clipboard.borrow_mut() = Some(text.into());
        Ok(())
    }
    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        let text = self.clipboard.borrow().clone();
        callback(text);
        Ok(())
    }
    fn show_dialog(&self, _parent: Option<WidgetId>, dialog: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        self.dialogs.borrow_mut().push((dialog, done));
        Ok(())
    }
    fn show_file_dialog(&self, _parent: Option<WidgetId>, dialog: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        self.file_dialogs.borrow_mut().push((dialog, done));
        Ok(())
    }
    fn announce(&self, source: Option<WidgetId>, text: &str, politeness: Politeness) -> PlatformResult<()> {
        if !self.caps.supports(Capability::AccessibilityAnnouncements) {
            return Err(self.unsupported(Capability::AccessibilityAnnouncements, "Backend::announce"));
        }
        self.announcements.borrow_mut().push((source, text.to_string(), politeness));
        Ok(())
    }

    fn move_to_trash(&self, path: &Path) -> PlatformResult<()> {
        let r = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
        r?;
        self.trashed.borrow_mut().push(path.to_path_buf());
        Ok(())
    }
    fn reveal_in_file_manager(&self, _path: &Path) -> PlatformResult<()> {
        Ok(())
    }
    fn set_soft_keyboard(&self, window: WidgetId, visible: bool) -> PlatformResult<()> {
        self.caps.require(Capability::SoftKeyboard, "Backend::set_soft_keyboard")?;
        self.soft_keyboard.set(Some((window, visible)));
        Ok(())
    }
    fn set_orientation_lock(&self, window: WidgetId, lock: OrientationLock) -> PlatformResult<()> {
        self.caps.require(Capability::OrientationLock, "Backend::set_orientation_lock")?;
        self.orientation_lock.set(Some((window, lock)));
        Ok(())
    }
    fn print_pdf(&self, _parent: Option<WidgetId>, title: &str, pdf: &Path, done: PrintDone) -> PlatformResult<()> {
        self.caps.require(Capability::Printing, "Backend::print_pdf")?;
        self.prints.borrow_mut().push(PrintJob { title: title.into(), pdf: std::fs::read(pdf)?, done });
        Ok(())
    }
    fn share(&self, _parent: Option<WidgetId>, content: &ShareContent) -> PlatformResult<()> {
        self.caps.require(Capability::Share, "Backend::share")?;
        self.shared.borrow_mut().push(content.clone());
        Ok(())
    }
    fn register_global_shortcut(&self, shortcut: &Shortcut, description: &str, pressed: Rc<dyn Fn()>, ready: Box<dyn FnOnce(PlatformResult<()>)>) -> PlatformResult<GlobalShortcutToken> {
        self.caps.require(Capability::GlobalShortcuts, "Backend::register_global_shortcut")?;
        let mut all = self.global_shortcuts.borrow_mut();
        if all.values().any(|e| e.shortcut == *shortcut) {
            return Err("raccourci déjà pris".into());
        }
        let token = self.next_timer.replace(self.next_timer.get() + 1);
        all.insert(token, GlobalShortcutEntry { shortcut: *shortcut, description: description.into(), pressed });
        // Comme un vrai système : la réponse vient à un tour suivant.
        let mut ready = Some(ready);
        drop(all);
        self.start_timer(0, Box::new(move || {
            if let Some(f) = ready.take() {
                f(Ok(()));
            }
            false
        }));
        Ok(GlobalShortcutToken(token))
    }
    fn unregister_global_shortcut(&self, token: GlobalShortcutToken) {
        self.global_shortcuts.borrow_mut().remove(&token.0);
    }
    fn request_permission(&self, permission: Permission, done: Box<dyn FnOnce(PermissionStatus)>) -> PlatformResult<()> {
        self.caps.require(Capability::Permissions, "Backend::request_permission")?;
        self.permissions.borrow_mut().push((permission, done));
        Ok(())
    }
}

/// Capacités de référence par plateforme (utilisées par les tests de la
/// règle de résolution des matériaux).
pub mod presets {
    use nativeui_platform::{
        Capabilities, Capability as C, GlassStyle, NativeMaterial as N, OsVersion, Platform, SidebarCollapse, Support, Validation, VibrancyKind as V,
    };
    use std::collections::BTreeMap;

    /// Fonctionnalités que [`RecordingBackend`](super::RecordingBackend) simule.
    pub fn headless_features() -> BTreeMap<C, Support> {
        [C::Widgets, C::Windows, C::OpenUri, C::SystemAppearance, C::MessageDialogs, C::FileDialogs, C::ClipboardWrite, C::ClipboardRead, C::Timers, C::Canvas, C::Trash, C::RevealInFileManager, C::ViewportEvents, C::IncrementalLists, C::Accessibility, C::AccessibilityAnnouncements, C::Printing, C::Share, C::GlobalShortcuts]
            .into_iter()
            .map(|c| (c, Support::Supported))
            .collect()
    }

    fn mobile(platform: Platform, os_version: OsVersion, toolkit: &str) -> Capabilities {
        let mobile = [C::AppSuspendResume, C::ScreenMetrics, C::Touch, C::SoftKeyboard, C::OrientationLock, C::Permissions];
        let mut caps = Capabilities::new(platform, os_version, toolkit).with_supported(&mobile);
        caps.features.extend(headless_features());
        caps
    }

    /// Android tel que le contrat mobile le prévoit (pas encore de backend).
    pub fn android16() -> Capabilities {
        mobile(Platform::Android, OsVersion::new(16, 0, 0), "Android SDK")
    }

    /// iOS tel que le contrat mobile le prévoit (pas encore de backend).
    pub fn ios26() -> Capabilities {
        mobile(Platform::IOS, OsVersion::new(26, 0, 0), "UIKit")
    }

    /// macOS 26, avec Liquid Glass.
    pub fn macos26() -> Capabilities {
        let all = vec![
            N::LiquidGlass(GlassStyle::Regular),
            N::LiquidGlass(GlassStyle::Clear),
            N::Vibrancy(V::Sidebar),
            N::Vibrancy(V::WindowBackground),
            N::Vibrancy(V::HudWindow),
            N::Vibrancy(V::Popover),
            N::Vibrancy(V::Menu),
        ];
        Capabilities {
            platform: Platform::MacOS,
            os_version: OsVersion::new(26, 0, 0),
            toolkit: "AppKit".into(),
            window_materials: all.clone(),
            surface_materials: all,
            sidebar_collapse: SidebarCollapse::Hide,
            features: headless_features(),
            validation: Validation::Conformance,
        }
    }

    /// macOS 15, sans Liquid Glass.
    pub fn macos15() -> Capabilities {
        let all = vec![
            N::Vibrancy(V::Sidebar),
            N::Vibrancy(V::WindowBackground),
            N::Vibrancy(V::HudWindow),
            N::Vibrancy(V::Popover),
            N::Vibrancy(V::Menu),
        ];
        Capabilities {
            platform: Platform::MacOS,
            os_version: OsVersion::new(15, 0, 0),
            toolkit: "AppKit".into(),
            window_materials: all.clone(),
            surface_materials: all,
            sidebar_collapse: SidebarCollapse::Hide,
            features: headless_features(),
            validation: Validation::Conformance,
        }
    }

    /// Windows 11, avec Mica.
    pub fn windows11() -> Capabilities {
        Capabilities {
            platform: Platform::Windows,
            os_version: OsVersion::new(10, 0, 22621),
            toolkit: "WinUI 3".into(),
            window_materials: vec![N::Mica, N::MicaAlt, N::Acrylic],
            surface_materials: vec![N::Acrylic, N::MicaAlt],
            sidebar_collapse: SidebarCollapse::Compact,
            features: headless_features(),
            validation: Validation::Conformance,
        }
    }

    /// Windows 10, sans Mica.
    pub fn windows10() -> Capabilities {
        Capabilities {
            platform: Platform::Windows,
            os_version: OsVersion::new(10, 0, 19045),
            toolkit: "WinUI 3".into(),
            window_materials: vec![N::Acrylic],
            surface_materials: vec![N::Acrylic],
            sidebar_collapse: SidebarCollapse::Compact,
            features: headless_features(),
            validation: Validation::Conformance,
        }
    }

    /// Linux avec GTK 4.
    pub fn linux_gtk() -> Capabilities {
        Capabilities {
            platform: Platform::Linux,
            os_version: OsVersion::default(),
            toolkit: "GTK 4 / libadwaita".into(),
            window_materials: vec![],
            surface_materials: vec![],
            sidebar_collapse: SidebarCollapse::Hide,
            features: headless_features(),
            validation: Validation::Conformance,
        }
    }
}
