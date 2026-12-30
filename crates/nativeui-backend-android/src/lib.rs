//! # nativeui-backend-android — composants natifs du framework Android
//!
//! Deux moitiés :
//!
//! - ce crate, qui implémente le contrat [`Backend`] et traduit chaque
//!   mutation ([`protocol`]) ;
//! - une petite bibliothèque Java (`java/ax/ibr/nativeui`), sans AndroidX, qui
//!   possède les vues : `Button`, `EditText`, `Switch`, `ListView`… et
//!   l'activité unique [`NativeUiActivity`].
//!
//! Le thread UI est le *main looper*. L'application est appelée depuis lui
//! et rend la main ([`Backend::has_external_loop`]).
//! Voir `docs/architecture/android.md`.
//!
//! [`NativeUiActivity`]: https://github.com/IbraxTheKing/nativeui/blob/main/crates/nativeui-backend-android/java/ax/ibr/nativeui/NativeUiActivity.java

mod bridge;
#[cfg(target_os = "android")]
mod logcat;
pub mod protocol;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use jni::objects::{GlobalRef, JObject, JValue};
use jni::{JNIEnv, JavaVM};
use nativeui_platform::{Capability as C, *};
use serde_json::{json, Value};

pub use bridge::start;
pub use jni;

type TimerFn = Rc<RefCell<Box<dyn FnMut() -> bool>>>;
type Reply = Box<dyn FnOnce(Value)>;
type Job = Box<dyn FnOnce() + Send>;

/// Closures postées par d'autres threads.
struct Queue {
    jobs: Mutex<VecDeque<Job>>,
    vm: JavaVM,
    host: GlobalRef,
}

impl Dispatcher for Queue {
    fn invoke(&self, f: Job) {
        let first = {
            let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
            jobs.push_back(f);
            jobs.len() == 1
        };
        // Un seul réveil par lot : `drain` vide toute la file.
        if first {
            let woken = self.vm.attach_current_thread_as_daemon().and_then(|mut env| env.call_method(&self.host, "wake", "()V", &[]).map(|_| ()));
            if let Err(e) = woken {
                eprintln!("NativeUI (Android) : réveil du thread UI impossible : {e}");
            }
        }
    }
}

pub struct AndroidBackend {
    bridge: bridge::Bridge,
    caps: Capabilities,
    sink: RefCell<Option<EventSink>>,
    kinds: RefCell<HashMap<WidgetId, WidgetKind>>,
    timers: RefCell<HashMap<u64, TimerFn>>,
    replies: RefCell<HashMap<u64, Reply>>,
    next_token: Cell<u64>,
    /// Mutations en cours : leurs événements attendent le tour suivant.
    applying: Cell<u32>,
    queue: Arc<Queue>,
}

fn capabilities(sdk: u32, version: &str) -> Capabilities {
    let mut v = version.split('.').map(|p| p.parse().unwrap_or(0));
    let mut next = || v.next().unwrap_or(0);
    let mut caps = Capabilities::new(Platform::Android, OsVersion::new(next(), next(), next()), format!("Android SDK (API {sdk})"))
        .with_supported(&[
            C::Widgets,
            C::Windows,
            C::MessageDialogs,
            C::ClipboardWrite,
            C::ClipboardRead,
            C::OpenUri,
            C::SystemAppearance,
            C::Timers,
            C::Canvas,
            C::SystemNotifications,
            C::WidgetBounds,
            C::WindowCapture,
            C::CanvasIme,
            C::NativeAnimations,
            C::AdaptiveSidebar,
            C::ContextMenus,
            C::RichText,
            C::WindowFocusEvents,
            C::Printing,
            C::FocusEvents,
            C::ViewportEvents,
            C::IncrementalLists,
            C::Accessibility,
            C::AccessibilityAnnouncements,
            C::AccessibilityInspection,
            C::AppSuspendResume,
            C::ScreenMetrics,
            C::Touch,
            C::SoftKeyboard,
            C::OrientationLock,
            C::Permissions,
            C::NativeHandles,
        ])
        .with(C::FileDialogs, Support::partial("ouverture seulement : le fichier choisi est copié dans le cache de l'application ; ni dossier, ni enregistrement"))
        .with(C::Share, Support::partial("texte et adresse ; pour des fichiers, l'application doit déclarer un ContentProvider et passer par une extension native"))
        .with(C::GlobalShortcuts, Support::unsupported("Android ne donne pas le clavier aux applications en arrière-plan"))
        .with(C::FileDrag, Support::unsupported("glisser-déposer de fichiers non implémenté"))
        .with(C::NativeBlur, Support::unsupported("Android réserve le flou de fenêtre à certains appareils"))
        .with(C::Trash, Support::unsupported("Android n'a pas de corbeille pour les chemins de fichiers"))
        .with(C::RevealInFileManager, Support::unsupported("Android n'a pas de gestionnaire de fichiers commun"))
        .with(C::FileDrop, Support::unsupported("glisser-déposer de fichiers non implémenté"));
    caps.validation = Validation::Starts;
    caps
}

impl AndroidBackend {
    /// Backend de l'activité en cours de démarrage (voir [`start`]).
    pub fn new() -> Result<Rc<Self>, String> {
        bridge::current().ok_or_else(|| {
            "aucune activité Android : l'application doit être lancée par ax.ibr.nativeui.NativeUiActivity \
             (nativeui_mobile::entry_point!), pas depuis un `main`"
                .into()
        })
    }

    pub(crate) fn with_bridge(bridge: bridge::Bridge) -> Rc<Self> {
        let info = bridge.call("info", Value::Null).unwrap_or_default();
        let caps = capabilities(info[0].as_u64().unwrap_or(0) as u32, info[1].as_str().unwrap_or_default());
        // SAFETY: même machine virtuelle, dont le pointeur vit autant que le
        // processus (`JavaVM` ne possède rien).
        let vm = unsafe { JavaVM::from_raw(bridge.vm.get_java_vm_pointer()) }.expect("pointeur de JVM valide");
        let queue = Arc::new(Queue { jobs: Mutex::default(), vm, host: bridge.host.clone() });
        Rc::new(Self {
            bridge,
            caps,
            sink: RefCell::new(None),
            kinds: RefCell::default(),
            timers: RefCell::default(),
            replies: RefCell::default(),
            next_token: Cell::new(1),
            applying: Cell::new(0),
            queue,
        })
    }

    /// Un événement né d'une mutation (défilement demandé, focus…) est différé :
    /// la couche métier n'en reçoit jamais au milieu de sa propre mutation.
    pub(crate) fn emit(&self, e: UiEvent) {
        if self.applying.get() > 0 {
            self.queue.invoke(Box::new(move || {
                if let Some(b) = bridge::current() {
                    b.emit(e);
                }
            }));
            return;
        }
        let sink = self.sink.borrow().clone();
        if let Some(s) = sink {
            s(e);
        }
    }

    /// L'activité est détruite : plus rien ne doit la retenir.
    pub(crate) fn stop(&self) {
        self.sink.borrow_mut().take();
        self.timers.borrow_mut().clear();
        self.replies.borrow_mut().clear();
    }

    pub(crate) fn fire_timer(&self, token: u64) -> bool {
        let timer = self.timers.borrow().get(&token).cloned();
        let again = timer.is_some_and(|t| (t.borrow_mut())());
        if !again {
            self.timers.borrow_mut().remove(&token);
        }
        // Le minuteur a pu s'arrêter lui-même pendant son appel.
        again && self.timers.borrow().contains_key(&token)
    }

    pub(crate) fn drain(&self) {
        let jobs = std::mem::take(&mut *self.queue.jobs.lock().unwrap_or_else(|e| e.into_inner()));
        jobs.into_iter().for_each(|f| f());
    }

    pub(crate) fn reply(&self, token: u64, v: Value) {
        let f = self.replies.borrow_mut().remove(&token);
        if let Some(f) = f {
            f(v);
        }
    }

    fn token(&self) -> u64 {
        let t = self.next_token.get();
        self.next_token.set(t + 1);
        t
    }

    /// Service sans réponse différée.
    fn service(&self, name: &str, args: Value) -> PlatformResult<Value> {
        self.bridge.call(name, args).map_err(PlatformError::Failed)
    }

    /// `std::env::temp_dir` désigne sinon `/data/local/tmp`, interdit aux
    /// applications.
    fn set_temp_dir(&self) {
        if std::env::var_os("TMPDIR").is_none() {
            if let Ok(Value::String(dir)) = self.service("cacheDir", Value::Null) {
                std::env::set_var("TMPDIR", dir);
            }
        }
    }

    /// Service qui répondra par `Native.reply` ; oublié si l'appel échoue.
    fn service_async(&self, name: &str, args: Value, done: Reply) -> PlatformResult<()> {
        let token = self.token();
        self.replies.borrow_mut().insert(token, done);
        self.service(name, json!([token, args])).map(|_| ()).inspect_err(|_| {
            self.replies.borrow_mut().remove(&token);
        })
    }

    // ── Extensions natives (`nativeui::native::android`) ──────────────

    /// Appelle `f` avec l'environnement JNI et l'activité.
    pub fn with_activity<R>(&self, f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> jni::errors::Result<R> {
        self.with_object("activity", "()Landroid/app/Activity;", &[], f).map(|r| r.expect("activité présente"))
    }

    /// Appelle `f` avec la vue native d'un widget ; `None` s'il n'existe pas.
    pub fn with_view<R>(&self, id: WidgetId, f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> jni::errors::Result<Option<R>> {
        self.with_object("view", "(J)Landroid/view/View;", &[JValue::Long(id.0 as i64)], f)
    }

    /// Place dans un `WidgetKind::Native` la vue que `f` crée avec l'activité.
    pub fn embed(&self, id: WidgetId, f: impl for<'e> FnOnce(&mut JNIEnv<'e>, &JObject) -> jni::errors::Result<JObject<'e>>) -> jni::errors::Result<()> {
        self.with_activity(|env, activity| {
            let view = f(env, activity)?;
            env.call_method(&self.bridge.host, "embed", "(JLandroid/view/View;)V", &[JValue::Long(id.0 as i64), JValue::Object(&view)])?;
            Ok(())
        })
    }

    fn with_object<R>(&self, method: &str, sig: &str, args: &[JValue], f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> jni::errors::Result<Option<R>> {
        let mut env = self.bridge.vm.get_env()?;
        env.with_local_frame(16, |env| {
            let o = env.call_method(&self.bridge.host, method, sig, args)?.l()?;
            if o.is_null() { Ok(None) } else { f(env, &o).map(Some) }
        })
    }
}

impl Backend for AndroidBackend {
    fn native(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn capabilities(&self) -> Capabilities {
        self.caps.clone()
    }

    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
    }

    fn apply(&self, m: Mutation) {
        match &m {
            Mutation::Create { id, kind } => {
                self.kinds.borrow_mut().insert(*id, *kind);
            }
            Mutation::Destroy { id } => {
                self.kinds.borrow_mut().remove(id);
            }
            _ => {}
        }
        self.applying.set(self.applying.get() + 1);
        let applied = self.bridge.apply(&protocol::encode(&m));
        self.applying.set(self.applying.get() - 1);
        if !applied {
            if let Mutation::Set { id, prop } = &m {
                if let Some(kind) = self.kinds.borrow().get(id) {
                    report_unsupported_prop(Platform::Android, *kind, prop);
                }
            }
        }
    }

    fn set_color_scheme(&self, scheme: ColorScheme) {
        let _ = self.service("colorScheme", json!(format!("{scheme:?}")));
    }

    fn set_accent_color(&self, color: Option<Color>) {
        let _ = self.service("accentColor", json!(color.map(protocol::color)));
    }

    /// Rien à faire : le système tient la boucle.
    fn run(&self) {}

    fn has_external_loop(&self) -> bool {
        true
    }

    /// Termine l'activité ; `ApplicationClosing` suit sa destruction.
    fn quit(&self) {
        let _ = self.service("quit", Value::Null);
    }

    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        let token = self.token();
        self.timers.borrow_mut().insert(token, Rc::new(RefCell::new(callback)));
        let _ = self.service("startTimer", json!([token, interval_ms]));
        TimerToken(token)
    }

    fn stop_timer(&self, token: TimerToken) {
        if self.timers.borrow_mut().remove(&token.0).is_some() {
            let _ = self.service("stopTimer", json!(token.0));
        }
    }

    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        self.queue.clone()
    }

    fn appearance(&self) -> Appearance {
        let v = self.bridge.call("appearance", Value::Null).unwrap_or_default();
        v.as_array().and_then(|v| protocol::appearance(v)).unwrap_or_default()
    }

    fn grab_to_png(&self, window: WidgetId, path: &Path) -> PlatformResult<()> {
        self.service("grab", json!([window.0, path.to_string_lossy()])).map(|_| ())
    }

    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        self.service("setClipboard", json!(text)).map(|_| ())
    }

    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        let v = self.service("getClipboard", Value::Null)?;
        callback(v.as_str().map(str::to_string));
        Ok(())
    }

    fn show_dialog(&self, _parent: Option<WidgetId>, dialog: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        self.service_async("dialog", protocol::dialog(&dialog), Box::new(move |v| done(protocol::dialog_response(&v))))
    }

    fn show_file_dialog(&self, _parent: Option<WidgetId>, dialog: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        let multiple = match dialog.mode {
            FileDialogMode::OpenFile => false,
            FileDialogMode::OpenFiles => true,
            // Android rend une adresse `content://`, pas un chemin où écrire.
            mode => {
                return Err(Unsupported::new(Platform::Android, C::FileDialogs, format!("FileDialogMode::{mode:?}"))
                    .with_reason("Android ne donne pas de chemin de fichier : écrire dans le stockage de l'application ou passer par une extension native")
                    .into())
            }
        };
        let extensions: Vec<&String> = dialog.filters.iter().flat_map(|f| &f.extensions).collect();
        self.service_async("openFiles", json!([multiple, extensions]), Box::new(move |v| done(protocol::paths(&v))))
    }

    fn accessible_info(&self, id: WidgetId) -> PlatformResult<Option<AccessibleInfo>> {
        let v = self.service("accessible", json!(id.0))?;
        let s = |i: usize| v[i].as_str().unwrap_or_default().to_string();
        Ok(v.is_array().then(|| {
            let mut info = AccessibleInfo::default();
            (info.role, info.name, info.description, info.value) = (s(0), s(1), s(2), s(3));
            info.hidden = v[4].as_bool() == Some(true);
            info
        }))
    }

    fn bounds(&self, id: WidgetId) -> PlatformResult<Option<Rect>> {
        let v = self.service("bounds", json!(id.0))?;
        let n = |i: usize| v[i].as_f64().unwrap_or(0.0);
        Ok(v.is_array().then(|| Rect::new(n(0), n(1), n(2), n(3))))
    }

    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        self.service("openUri", json!(uri)).map(|_| ())
    }

    fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        self.service("notify", json!([title, body])).map(|_| ())
    }

    fn print_pdf(&self, _parent: Option<WidgetId>, title: &str, pdf: &Path, done: Box<dyn FnOnce(PlatformResult<bool>)>) -> PlatformResult<()> {
        self.service_async("print", json!([title, pdf]), Box::new(move |v| {
            done(match v.as_str() {
                Some(e) => Err(PlatformError::Failed(e.into())),
                None => Ok(v.as_bool() == Some(true)),
            })
        }))
    }

    fn share(&self, _parent: Option<WidgetId>, content: &ShareContent) -> PlatformResult<()> {
        if !content.files.is_empty() {
            return Err(Unsupported::new(Platform::Android, C::Share, "ShareContent::files")
                .with_reason("Android demande un ContentProvider déclaré par l'application : passer par une extension native")
                .into());
        }
        let text: Vec<&str> = content.text.iter().chain(&content.url).map(String::as_str).collect();
        self.service("share", json!([content.title, text.join("\n")])).map(|_| ())
    }

    fn system_info(&self) -> SystemInfo {
        let v = self.service("system", Value::Null).unwrap_or_default();
        let n = |i: usize| v[i].as_f64().unwrap_or(0.0);
        let mut info = SystemInfo::basic("Android");
        info.device_model = v[0].as_str().map(str::to_string);
        info.memory_bytes = v[1].as_u64();
        if n(2) > 0.0 {
            info.screens.push(Screen { bounds: Rect::new(0.0, 0.0, n(2), n(3)), scale: n(4), refresh_rate: Some(n(5)).filter(|r| *r > 0.0) });
        }
        info
    }

    fn announce(&self, source: Option<WidgetId>, text: &str, politeness: Politeness) -> PlatformResult<()> {
        self.service("announce", json!([source.map(|s| s.0), text, politeness == Politeness::Assertive])).map(|_| ())
    }

    fn set_soft_keyboard(&self, window: WidgetId, visible: bool) -> PlatformResult<()> {
        self.service("softKeyboard", json!([window.0, visible])).map(|_| ())
    }

    fn set_orientation_lock(&self, _window: WidgetId, lock: OrientationLock) -> PlatformResult<()> {
        self.service("orientationLock", json!(format!("{lock:?}"))).map(|_| ())
    }

    fn request_permission(&self, permission: Permission, done: Box<dyn FnOnce(PermissionStatus)>) -> PlatformResult<()> {
        self.service_async("permission", json!(format!("{permission:?}")), Box::new(move |v| done(protocol::permission_status(&v))))
    }

    fn locale(&self) -> String {
        self.bridge.call("locale", Value::Null).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "en".into())
    }
}
