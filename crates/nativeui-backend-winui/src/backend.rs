//! État du backend, file d'attente avant lancement, arbre natif, minuteurs,
//! répartiteur inter-threads et capture d'écran.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};

use windows_core::{EventRevoker, Interface};

use nativeui_platform::{
    Backend, Capabilities, Color, ColorScheme, Dialog, DialogResponse, Dispatcher, EventSink, FileDialog, Mutation, NativeMaterial,
    Orientation, OsVersion, Platform, SidebarCollapse, TimerToken, UiEvent, WidgetId, WidgetKind,
};
use nativeui_platform::{GlobalShortcutToken, Shortcut, SystemInfo};
use nativeui_platform::{Capability as C, PlatformError, PlatformResult, Prop, Support, Validation};

use crate::bindings::*;
use crate::widgets::{self, Entry};
use crate::window::WinWindow;
use crate::{app, style, xaml};

type FileDone = Box<dyn FnOnce(Vec<PathBuf>)>;

thread_local! {
    /// Fin d'un sélecteur de fichiers, rappelée après sa fermeture.
    static FILE_DONE: RefCell<Option<FileDone>> = const { RefCell::new(None) };
    static CURRENT: RefCell<Weak<WinUiBackend>> = const { RefCell::new(Weak::new()) };
    static APPLICATION: RefCell<Option<Application>> = const { RefCell::new(None) };
}

pub(crate) fn current() -> Option<Rc<WinUiBackend>> {
    CURRENT.with(|c| c.borrow().upgrade())
}

/// Vrai pendant l'application d'une mutation : les événements « de valeur »
/// émis par un changement programmatique sont alors ignorés (pas d'écho).
pub(crate) fn applying() -> bool {
    current().map(|b| b.applying.get() > 0).unwrap_or(false)
}

/// Remonte un événement à la couche métier (différé pendant `apply`).
pub(crate) fn emit(ev: UiEvent) {
    if let Some(b) = current() {
        b.emit(ev);
    }
}

/// Le focus a bougé quelque part : relu au tour suivant, une fois posé.
pub(crate) fn focus_moved() {
    if let Some(b) = current() {
        if !b.focus_asked.replace(true) {
            post(Box::new(|| {
                if let Some(b) = current() {
                    b.focus_asked.set(false);
                    b.report_focus();
                }
            }));
        }
    }
}

/// Exécute `f` plus tard sur le thread UI (file du répartiteur).
pub(crate) fn post(f: Box<dyn FnOnce() + Send + 'static>) {
    if let Some(b) = current() {
        b.dispatcher.invoke(f);
    }
}

/// Rappelle `f` au tour suivant de la boucle.
pub(crate) fn later(f: impl FnOnce() + 'static) {
    thread_local!(static LATER: RefCell<std::collections::VecDeque<Box<dyn FnOnce()>>> = RefCell::default());
    LATER.with(|l| l.borrow_mut().push_back(Box::new(f)));
    post(Box::new(|| {
        let f = LATER.with(|l| l.borrow_mut().pop_front());
        if let Some(f) = f {
            f();
        }
    }));
}

pub(crate) fn window(id: WidgetId) -> Option<Rc<WinWindow>> {
    let b = current()?;
    let entries = b.entries.try_borrow().ok()?;
    entries.get(&id)?.window.clone()
}

/// Accès à l'entrée `id` hors application d'une mutation (gestionnaires
/// d'événements). `None` si l'arbre est déjà emprunté ou l'entrée absente.
pub(crate) fn with_entry<R>(id: WidgetId, f: impl FnOnce(&mut Entry) -> R) -> Option<R> {
    let b = current()?;
    let mut entries = b.entries.try_borrow_mut().ok()?;
    entries.get_mut(&id).map(f)
}

/// Fenêtre qui contient le widget.
pub(crate) fn window_of(id: WidgetId) -> Option<Rc<WinWindow>> {
    let b = current()?;
    let entries = b.entries.try_borrow().ok()?;
    let mut e = entries.get(&id)?;
    while e.window.is_none() {
        e = entries.get(&e.parent?)?;
    }
    e.window.clone()
}

/// Affiche la page `page` d'une pile, sans passer par la couche métier (geste
/// de navigation).
pub(crate) fn show_page(id: WidgetId, page: usize, t: nativeui_platform::StackTransition) -> windows_core::Result<()> {
    let Some(b) = current() else { return Ok(()) };
    if let Some(e) = b.entries.borrow_mut().get_mut(&id) {
        widgets::set_transition(&e.element, t)?;
        e.current_page = page;
    }
    let entries = b.entries.borrow();
    widgets::relayout_from(&entries, Some(id))
}

/// Thème demandé par l'application.
pub(crate) fn scheme() -> ColorScheme {
    current().map(|b| b.scheme.get()).unwrap_or(ColorScheme::System)
}

/// Menu contextuel du widget `id` au point `(x, y)` (négatif : sous lui).
pub(crate) fn canvas_context(id: WidgetId, x: f32, y: f32) {
    let found = with_entry(id, |e| e.context.clone().map(|m| (m, e.element.clone()))).flatten();
    if let Some((menu, el)) = found {
        if let Err(err) = crate::system::popup_menu(&el, id, &menu, x, y) {
            eprintln!("NativeUI (WinUI) : menu contextuel : {err}");
        }
    }
}

/// Menu déroulant d'un bouton (ouvert sous lui).
pub(crate) fn open_button_menu(id: WidgetId) {
    let found = with_entry(id, |e| e.button_menu.clone().map(|m| (m, e.element.clone()))).flatten();
    if let Some((menu, el)) = found {
        if let Err(err) = crate::system::popup_menu(&el, id, &menu, -1.0, -1.0) {
            eprintln!("NativeUI (WinUI) : menu du bouton : {err}");
        }
    }
}

/// Titre de la première fenêtre (nom de l'app pour les notifications).
pub(crate) fn app_title() -> String {
    let Some(b) = current() else { return String::new() };
    let Ok(entries) = b.entries.try_borrow() else { return String::new() };
    entries.values().find_map(|e| e.window.as_ref().map(|w| w.app_title())).unwrap_or_default()
}

pub(crate) fn store_application(app: Application) {
    APPLICATION.with(|a| *a.borrow_mut() = Some(app));
}

pub(crate) fn on_launched() {
    if let Some(b) = current() {
        b.launch();
    }
}

enum Queued {
    Apply(Mutation),
    Scheme(ColorScheme),
}

struct TimerSlot {
    interval_ms: u64,
    callback: Option<Box<dyn FnMut() -> bool>>,
    timer: Option<DispatcherQueueTimer>,
    _tick: Option<EventRevoker>,
}

pub struct WinUiBackend {
    pub(crate) entries: RefCell<HashMap<WidgetId, Entry>>,
    sink: RefCell<Option<EventSink>>,
    applying: Cell<u32>,
    /// Dernier focus signalé, par fenêtre, et lecture déjà demandée.
    focus: RefCell<HashMap<WidgetId, WidgetId>>,
    focus_asked: Cell<bool>,
    launched: Cell<bool>,
    queued: RefCell<Vec<Queued>>,
    quit_requested: Cell<bool>,
    scheme: Cell<ColorScheme>,
    timers: RefCell<HashMap<u64, TimerSlot>>,
    next_timer: Cell<u64>,
    dispatcher: Arc<WinUiDispatcher>,
    caps: Capabilities,
}

impl WinUiBackend {
    /// Initialise le Windows App Runtime. À appeler sur le thread principal.
    pub fn new() -> Result<Rc<Self>, String> {
        app::bootstrap()?;
        let os = os_version();
        let win11 = os.build >= 22000;
        let caps = Capabilities {
            platform: Platform::Windows,
            os_version: os,
            toolkit: format!("WinUI 3 (Windows App SDK {})", app::RUNTIME_LABEL),
            window_materials: if win11 {
                vec![
                    NativeMaterial::Mica,
                    NativeMaterial::MicaAlt,
                    NativeMaterial::Acrylic,
                ]
            } else {
                vec![NativeMaterial::Acrylic]
            },
            surface_materials: if win11 {
                vec![NativeMaterial::Acrylic, NativeMaterial::MicaAlt]
            } else {
                vec![NativeMaterial::Acrylic]
            },
            sidebar_collapse: SidebarCollapse::Compact,
            features: Default::default(),
            // Lancé et utilisé par Ibrahim sous Windows (orbit, EuropaIDE).
            validation: Validation::Conformance,
        }
        .with_supported(&[
            C::Widgets,
            C::Windows,
            C::MessageDialogs,
            C::FileDialogs,
            C::ClipboardWrite,
            C::ClipboardRead,
            C::OpenUri,
            C::SystemAppearance,
            C::Timers,
            C::Canvas,
            C::SystemNotifications,
            C::Trash,
            C::RevealInFileManager,
            C::WindowCapture,
            C::WidgetBounds,
            C::NativeAnimations,
            C::SwipeNavigation,
            C::AdaptiveSidebar,
            C::ContextMenus,
            C::FileDrop,
            C::RichText,
            C::WindowFocusEvents,
            C::GlobalShortcuts,
            C::FileDrag,
            C::AccessibilityInspection,
            C::FocusEvents,
            C::ViewportEvents,
            C::IncrementalLists,
            C::AccessibilityAnnouncements,
            C::NativeHandles,
        ])
        .with(C::Accessibility, Support::partial("états coché, déplié, sélectionné et occupé d'une vue dessinée lus en texte (ItemStatus), sans motif d'automatisation"))
        .with(C::Printing, Support::partial("remis à l'application PDF par défaut, qui imprime sans dialogue"))
        .with(C::Share, Support::partial("absente de certaines éditions, dont Windows Server : `share` rend alors une erreur"))
        .with(C::CanvasIme, Support::partial("texte final seulement : composition (CoreTextEditContext) non reliée"));
        let me = Rc::new(Self {
            entries: RefCell::new(HashMap::new()),
            sink: RefCell::new(None),
            applying: Cell::new(0),
            focus: RefCell::default(),
            focus_asked: Cell::new(false),
            launched: Cell::new(false),
            queued: RefCell::new(Vec::new()),
            quit_requested: Cell::new(false),
            scheme: Cell::new(ColorScheme::System),
            timers: RefCell::new(HashMap::new()),
            next_timer: Cell::new(1),
            dispatcher: Arc::new(WinUiDispatcher::default()),
            caps,
        });
        CURRENT.with(|c| *c.borrow_mut() = Rc::downgrade(&me));
        Ok(me)
    }

    fn emit(&self, ev: UiEvent) {
        if self.applying.get() > 0 {
            self.dispatcher.invoke(Box::new(move || emit(ev)));
            return;
        }
        let sink = self.sink.borrow().clone();
        if let Some(s) = sink {
            s(ev);
        }
    }

    fn report_focus(&self) {
        let mut changes = Vec::new();
        {
            let entries = self.entries.borrow();
            for (id, e) in entries.iter() {
                let Some(w) = &e.window else { continue };
                let focused = xaml::ui(w.root()).and_then(|r| r.XamlRoot()).and_then(|r| FocusManager::GetFocusedElementWithRoot(&r)).ok();
                let widget = focused.and_then(|f| owner_of(&entries, f)).filter(|o| o != id);
                let mut last = self.focus.borrow_mut();
                let old = match widget {
                    Some(o) => last.insert(*id, o),
                    None => last.remove(id),
                };
                if old != widget {
                    changes.push(UiEvent::KeyboardFocus { window: *id, widget });
                }
            }
        }
        for c in changes {
            self.emit(c);
        }
    }

    /// `OnLaunched` : ressources, répartiteur, puis rejeu de la file.
    fn launch(&self) {
        if self.launched.get() {
            return;
        }
        if let Err(e) = install_resources() {
            eprintln!("NativeUI (WinUI) : ressources XAML : {e}");
        }
        if let Ok(q) = DispatcherQueue::GetForCurrentThread() {
            self.dispatcher.attach(q);
        }
        self.launched.set(true);
        let queued = std::mem::take(&mut *self.queued.borrow_mut());
        for q in queued {
            match q {
                Queued::Apply(m) => self.apply(m),
                Queued::Scheme(s) => self.set_color_scheme(s),
            }
        }
        let keys: Vec<u64> = self.timers.borrow().keys().copied().collect();
        for k in keys {
            self.arm_timer(k);
        }
        if self.quit_requested.get() {
            self.quit();
        }
    }

    // ── Arbre ────────────────────────────────────────────────────────────

    fn apply_inner(&self, m: Mutation) -> windows_core::Result<()> {
        match m {
            Mutation::Create { id, kind } => {
                let entry = if kind == WidgetKind::Window {
                    let w = WinWindow::new(id)?;
                    w.set_color_scheme(self.scheme.get())?;
                    Entry::window(w)?
                } else {
                    widgets::create(kind, id)?
                };
                self.entries.borrow_mut().insert(id, entry);
            }
            Mutation::Set { id, prop } if crate::accessibility::handles(&prop) => {
                let found = {
                    let entries = self.entries.borrow();
                    let label = match &prop {
                        Prop::AccessibleLabelledBy(Some(l)) => entries.get(l).map(|l| l.element.clone()),
                        _ => None,
                    };
                    entries.get(&id).map(|e| (e.element.clone(), label))
                };
                if let Some((el, label)) = found {
                    let french = self.locale().starts_with("fr");
                    crate::accessibility::apply(&el, &prop, label.as_ref(), french)?;
                }
            }
            Mutation::Set { id, prop } => {
                let window = self
                    .entries
                    .borrow()
                    .get(&id)
                    .and_then(|e| e.window.clone());
                if let Some(w) = window {
                    // Les méthodes de fenêtre peuvent déclencher des
                    // événements synchrones : aucun emprunt de l'arbre ici.
                    widgets::set_window_prop(&w, prop)?;
                } else {
                    let effect = {
                        let mut entries = self.entries.borrow_mut();
                        let Some(e) = entries.get_mut(&id) else {
                            return Ok(());
                        };
                        widgets::set_prop(e, id, prop)?
                    };
                    let entries = self.entries.borrow();
                    match effect {
                        widgets::Effect::None => {}
                        widgets::Effect::RelayoutSelf => {
                            widgets::relayout_from(&entries, Some(id))?
                        }
                        widgets::Effect::RelayoutParent => {
                            let parent = entries.get(&id).and_then(|e| e.parent);
                            widgets::relayout_from(&entries, parent)?;
                        }
                        widgets::Effect::ResizeSplit => {
                            let parent = entries.get(&id).and_then(|e| e.parent);
                            if let Some(p) = parent.filter(|p| entries.get(p).is_some_and(|e| e.split.is_some())) {
                                widgets::layout(&entries, p)?;
                            }
                        }
                    }
                }
            }
            Mutation::Insert {
                parent,
                child,
                index,
            } => self.insert(parent, child, index)?,
            Mutation::Remove { parent, child } => self.remove(parent, child)?,
            Mutation::Destroy { id } => {
                if let Some(e) = self.entries.borrow().get(&id) {
                    if e.extra.is_some() {
                        crate::extra::hide(e)?;
                    }
                }
                crate::swipe::forget(id);
                let removed = self.entries.borrow_mut().remove(&id);
                if let Some(Entry {
                    window: Some(w), ..
                }) = removed
                {
                    w.close()?;
                }
            }
            Mutation::Present { window } if self.is_popup(window) => {
                let entries = self.entries.borrow();
                let Some(e) = entries.get(&window) else { return Ok(()) };
                let owner = crate::extra::owner(e);
                let anchor = owner.and_then(|o| entries.get(&o)).map(|o| o.element.clone());
                let root = owner.and_then(|o| self.xaml_root(&entries, o)).or_else(|| {
                    entries.values().find_map(|x| x.window.as_ref().and_then(|w| xaml::ui(w.root()).ok()?.XamlRoot().ok()))
                });
                crate::extra::present(e, root, anchor)?;
            }
            Mutation::Close { window } if self.is_popup(window) => {
                if let Some(e) = self.entries.borrow().get(&window) {
                    crate::extra::hide(e)?;
                }
            }
            Mutation::Present { window } => {
                if let Some(w) = self
                    .entries
                    .borrow()
                    .get(&window)
                    .and_then(|e| e.window.clone())
                {
                    w.present()?;
                }
            }
            Mutation::Close { window } => {
                if let Some(w) = self
                    .entries
                    .borrow()
                    .get(&window)
                    .and_then(|e| e.window.clone())
                {
                    w.hide()?;
                }
            }
        }
        Ok(())
    }

    fn insert(&self, parent: WidgetId, child: WidgetId, index: usize) -> windows_core::Result<()> {
        let mut entries = self.entries.borrow_mut();
        let (Some(p), Some(c)) = (entries.get(&parent), entries.get(&child)) else {
            return Ok(());
        };
        let (pkind, porient) = (p.kind, p.orientation);
        let element = c.element.clone();

        // Espaceurs et séparateurs s'orientent selon leur parent.
        if matches!(pkind, WidgetKind::Box(_) | WidgetKind::Card) {
            let horizontal = porient == Orientation::Horizontal;
            let c = entries.get_mut(&child).unwrap();
            match c.kind {
                WidgetKind::Spacer => {
                    if horizontal {
                        c.hints.hexpand.get_or_insert(true);
                    } else {
                        c.hints.vexpand.get_or_insert(true);
                    }
                }
                WidgetKind::Separator => widgets::orient_separator(&c.element, horizontal)?,
                _ => {}
            }
        }

        let p = entries.get(&parent).unwrap();
        if pkind == WidgetKind::TabView {
            let item = crate::workbench::insert_tab(&p.element, &element, index)?;
            let p = entries.get_mut(&parent).unwrap();
            let i = index.min(p.tab_items.len());
            p.tab_items.insert(i, item);
        } else if let Some(slot) = crate::extra::slot(p) {
            slot.set(Some(&element))?;
        } else if let Some(w) = &p.window {
            w.set_content(Some(&element))?;
        } else if let Some(s) = &p.scroll {
            s.cast::<IContentControl>()?.SetContent(&element)?;
        } else if let Some(host) = &p.host {
            xaml::append(host, &element)?;
        }
        entries.get_mut(&child).unwrap().parent = Some(parent);
        let p = entries.get_mut(&parent).unwrap();
        let i = index.min(p.children.len());
        p.children.retain(|x| *x != child);
        p.children.insert(i.min(p.children.len()), child);
        widgets::relayout_from(&entries, Some(parent))
    }

    fn remove(&self, parent: WidgetId, child: WidgetId) -> windows_core::Result<()> {
        let mut entries = self.entries.borrow_mut();
        let (Some(p), Some(c)) = (entries.get(&parent), entries.get(&child)) else {
            return Ok(());
        };
        if p.kind == WidgetKind::TabView {
            let pos = p.children.iter().position(|x| *x == child);
            if let Some(pos) = pos {
                if let Some(item) = p.tab_items.get(pos).cloned() {
                    crate::workbench::remove_tab(&p.element, &item)?;
                }
                entries.get_mut(&parent).unwrap().tab_items.remove(pos);
            }
        } else if let Some(slot) = crate::extra::slot(p) {
            slot.set(None)?;
        } else if let Some(w) = &p.window {
            w.set_content(None)?;
        } else if let Some(s) = &p.scroll {
            s.cast::<IContentControl>()?
                .SetContent(None::<&windows_core::IInspectable>)?;
        } else if let Some(host) = &p.host {
            xaml::detach(host, &c.element)?;
        }
        entries
            .get_mut(&parent)
            .unwrap()
            .children
            .retain(|x| *x != child);
        if let Some(c) = entries.get_mut(&child) {
            c.parent = None;
        }
        widgets::relayout_from(&entries, Some(parent))
    }

    // ── Minuteurs ────────────────────────────────────────────────────────

    fn arm_timer(&self, key: u64) {
        let interval = match self.timers.borrow().get(&key) {
            Some(slot) if slot.timer.is_none() => slot.interval_ms,
            _ => return,
        };
        let made = (|| -> windows_core::Result<(DispatcherQueueTimer, EventRevoker)> {
            let q = DispatcherQueue::GetForCurrentThread()?;
            let t = q.cast::<IDispatcherQueue>()?.CreateTimer()?;
            let it = t.cast::<IDispatcherQueueTimer>()?;
            it.SetInterval(windows_time::TimeSpan {
                duration: interval.max(1) as i64 * 10_000,
            })?;
            it.SetIsRepeating(true)?;
            let tick = it.Tick(move |_, _| timer_tick(key))?;
            it.Start()?;
            Ok((t, tick))
        })();
        match made {
            Ok((t, tick)) => {
                if let Some(slot) = self.timers.borrow_mut().get_mut(&key) {
                    slot.timer = Some(t);
                    slot._tick = Some(tick);
                }
            }
            Err(e) => eprintln!("NativeUI (WinUI) : minuteur : {e}"),
        }
    }
}

fn timer_tick(key: u64) {
    let Some(b) = current() else { return };
    let cb = b
        .timers
        .borrow_mut()
        .get_mut(&key)
        .and_then(|s| s.callback.take());
    let Some(mut cb) = cb else { return };
    let keep = cb();
    let mut timers = b.timers.borrow_mut();
    if keep {
        if let Some(slot) = timers.get_mut(&key) {
            slot.callback = Some(cb);
        }
    } else if let Some(slot) = timers.remove(&key) {
        if let Some(t) = slot.timer {
            let _ = t.cast::<IDispatcherQueueTimer>().and_then(|t| t.Stop());
        }
    }
}

fn install_resources() -> windows_core::Result<()> {
    let app = APPLICATION
        .with(|a| a.borrow().clone())
        .map(Ok)
        .unwrap_or_else(Application::Current)?;
    let merged = app
        .cast::<IApplication>()?
        .Resources()?
        .cast::<IResourceDictionary>()?
        .MergedDictionaries()?;
    let merged: windows_collections::IVector<ResourceDictionary> = merged.cast()?;
    merged.Append(&XamlControlsResources::new()?.cast::<ResourceDictionary>()?)?;
    let base = XamlReader::Load(&style::base_dictionary())?;
    merged.Append(&base.cast::<ResourceDictionary>()?)?;
    // Les styles de boutons dépendent de clés WinUI : un échec n'est pas fatal.
    match XamlReader::Load(&style::button_dictionary()).and_then(|d| d.cast::<ResourceDictionary>())
    {
        Ok(d) => merged.Append(&d)?,
        Err(e) => eprintln!("NativeUI (WinUI) : styles de boutons ignorés : {e}"),
    }
    if let Some(xaml) = crate::look::dictionary() {
        match XamlReader::Load(&xaml).and_then(|d| d.cast::<ResourceDictionary>()) {
            Ok(d) => merged.Append(&d)?,
            Err(e) => eprintln!("NativeUI (WinUI) : apparence commune ignorée : {e}"),
        }
    }
    Ok(())
}

/// Densité « Compact » de WinUI 3 (dictionnaire du framework) ; une seule
/// fois, un échec n'est pas fatal (la densité normale reste).
pub(crate) fn install_compact_density() {
    thread_local! { static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    if DONE.with(|d| d.replace(true)) {
        return;
    }
    let r = (|| -> windows_core::Result<()> {
        let app = APPLICATION.with(|a| a.borrow().clone()).map(Ok).unwrap_or_else(Application::Current)?;
        let merged = app.cast::<IApplication>()?.Resources()?.cast::<IResourceDictionary>()?.MergedDictionaries()?;
        let merged: windows_collections::IVector<ResourceDictionary> = merged.cast()?;
        let xaml = r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><ResourceDictionary.MergedDictionaries><ResourceDictionary Source="ms-appx:///Microsoft.UI.Xaml/DensityStyles/Compact.xaml"/></ResourceDictionary.MergedDictionaries><x:Double xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" x:Key="ControlContentThemeFontSize">13</x:Double></ResourceDictionary>"#;
        let d = XamlReader::Load(&xaml.to_string())?;
        merged.Append(&d.cast::<ResourceDictionary>()?)?;
        Ok(())
    })();
    if let Err(e) = r {
        eprintln!("NativeUI (WinUI) : densité compacte ignorée : {e}");
    }
}

/// Version de Windows (`AnalyticsInfo.VersionInfo.DeviceFamilyVersion`).
fn os_version() -> OsVersion {
    let v = AnalyticsInfo::VersionInfo()
        .and_then(|i| i.cast::<IAnalyticsVersionInfo>()?.DeviceFamilyVersion())
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    OsVersion::new(
        (v >> 48) as u32,
        ((v >> 32) & 0xFFFF) as u32,
        ((v >> 16) & 0xFFFF) as u32,
    )
}

impl Backend for WinUiBackend {
    fn native(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn capabilities(&self) -> Capabilities {
        self.caps.clone()
    }

    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
    }

    fn apply(&self, mutation: Mutation) {
        if !self.launched.get() {
            self.queued.borrow_mut().push(Queued::Apply(mutation));
            return;
        }
        self.applying.set(self.applying.get() + 1);
        if let Err(e) = self.apply_inner(mutation) {
            eprintln!("NativeUI (WinUI) : {e}");
        }
        self.applying.set(self.applying.get() - 1);
    }

    fn set_color_scheme(&self, scheme: ColorScheme) {
        self.scheme.set(scheme);
        if !self.launched.get() {
            self.queued.borrow_mut().push(Queued::Scheme(scheme));
            return;
        }
        let windows: Vec<_> = self
            .entries
            .borrow()
            .values()
            .filter_map(|e| e.window.clone())
            .collect();
        for w in windows {
            let _ = w.set_color_scheme(scheme);
        }
        self.emit(UiEvent::Appearance(crate::services::appearance(scheme)));
    }

    /// Windows : la couleur d'accent est un choix de l'utilisateur, jamais
    /// forcée par l'application (même règle que macOS).
    fn set_accent_color(&self, _color: Option<Color>) {}

    fn run(&self) {
        if let Err(e) = app::start() {
            eprintln!("NativeUI (WinUI) : Application.Start : {e}");
        }
    }

    fn quit(&self) {
        if !self.launched.get() {
            self.quit_requested.set(true);
            return;
        }
        let app = APPLICATION
            .with(|a| a.borrow().clone())
            .map(Ok)
            .unwrap_or_else(Application::Current);
        if let Ok(app) = app {
            let _ = app.cast::<IApplication>().and_then(|a| a.Exit());
        }
    }

    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        let key = self.next_timer.get();
        self.next_timer.set(key + 1);
        self.timers.borrow_mut().insert(
            key,
            TimerSlot {
                interval_ms,
                callback: Some(callback),
                timer: None,
                _tick: None,
            },
        );
        if self.launched.get() {
            self.arm_timer(key);
        }
        TimerToken(key)
    }

    fn stop_timer(&self, token: TimerToken) {
        if let Some(slot) = self.timers.borrow_mut().remove(&token.0) {
            if let Some(t) = slot.timer {
                let _ = t.cast::<IDispatcherQueueTimer>().and_then(|t| t.Stop());
            }
        }
    }

    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        self.dispatcher.clone()
    }

    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        crate::canvas::clipboard_set(self.any_hwnd(), text);
        Ok(())
    }

    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        callback(crate::canvas::clipboard_get(self.any_hwnd()));
        Ok(())
    }

    fn show_dialog(&self, parent: Option<WidgetId>, dialog: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        let root = self.parent_window(parent).and_then(|w| xaml::ui(w.root()).ok()?.XamlRoot().ok());
        crate::system::show_dialog(root, dialog, done).map_err(|e| format!("dialogue impossible : {e}").into())
    }

    fn show_file_dialog(&self, parent: Option<WidgetId>, dialog: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        let owner = self.parent_window(parent).and_then(|w| w.hwnd().ok()).unwrap_or_else(|| self.any_hwnd());
        // Boîte modale : la boucle de messages tourne pendant `Show`.
        let paths = crate::system::pick(owner, &dialog);
        FILE_DONE.with(|d| *d.borrow_mut() = Some(done));
        post(Box::new(move || {
            if let Some(done) = FILE_DONE.with(|d| d.borrow_mut().take()) {
                done(paths);
            }
        }));
        Ok(())
    }

    fn accessible_info(&self, id: WidgetId) -> PlatformResult<Option<nativeui_platform::AccessibleInfo>> {
        let el = self.entries.borrow().get(&id).map(|e| e.element.clone());
        el.map(|el| crate::accessibility::info(&el)).transpose().map_err(|e| PlatformError::Failed(e.to_string()))
    }

    fn bounds(&self, id: WidgetId) -> PlatformResult<Option<nativeui_platform::Rect>> {
        let entries = self.entries.borrow();
        let measure = || -> windows_core::Result<Option<nativeui_platform::Rect>> {
            // Un parent replié garde à ses enfants leur dernière taille.
            let mut at = Some(id);
            while let Some(e) = at.and_then(|id| entries.get(&id)) {
                if e.window.is_none() && e.element.cast::<IUIElement>()?.Visibility()? != Visibility::Visible {
                    return Ok(None);
                }
                at = e.parent;
            }
            let Some(e) = entries.get(&id) else { return Ok(None) };
            let el = e.element.cast::<IFrameworkElement>()?;
            // Pas `ActualWidth` : pour un texte, elle ignore la taille minimale.
            let size = e.element.cast::<IUIElement>()?.RenderSize()?;
            let (width, height) = (size.width as f64, size.height as f64);
            if !el.IsLoaded()? || width <= 0.0 || height <= 0.0 {
                return Ok(None);
            }
            // `None` : par rapport à la racine de la fenêtre.
            let to_root = e.element.cast::<IUIElement>()?.TransformToVisual(None::<&UIElement>)?;
            let p = to_root.cast::<IGeneralTransform>()?.TransformPoint(Point { x: 0.0, y: 0.0 })?;
            Ok(Some(nativeui_platform::Rect::new(p.x as f64, p.y as f64, width, height)))
        };
        measure().map_err(|e| format!("position illisible : {e}").into())
    }

    fn move_to_trash(&self, path: &Path) -> PlatformResult<()> {
        Ok(crate::system::move_to_trash(self.any_hwnd(), path)?)
    }

    fn reveal_in_file_manager(&self, path: &Path) -> PlatformResult<()> {
        Ok(crate::system::reveal(path)?)
    }

    fn appearance(&self) -> nativeui_platform::Appearance {
        crate::services::appearance(self.scheme.get())
    }

    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        Ok(crate::services::open_uri(uri)?)
    }

    fn print_pdf(&self, _parent: Option<WidgetId>, _title: &str, pdf: &Path, done: Box<dyn FnOnce(PlatformResult<bool>)>) -> PlatformResult<()> {
        crate::services::print(pdf)?;
        later(move || done(Ok(true)));
        Ok(())
    }

    fn share(&self, parent: Option<WidgetId>, content: &nativeui_platform::ShareContent) -> PlatformResult<()> {
        let window = self.parent_window(parent).ok_or("aucune fenêtre pour porter la feuille de partage")?;
        let hwnd = window.hwnd().map_err(|e| PlatformError::Failed(e.to_string()))?;
        crate::share::share(hwnd, content)
    }

    fn register_global_shortcut(&self, shortcut: &Shortcut, _description: &str, pressed: Rc<dyn Fn()>, ready: Box<dyn FnOnce(PlatformResult<()>)>) -> PlatformResult<GlobalShortcutToken> {
        let token = crate::hotkeys::register(shortcut, self.dispatcher.clone(), pressed)?;
        later(move || ready(Ok(())));
        Ok(token)
    }

    fn unregister_global_shortcut(&self, token: GlobalShortcutToken) {
        crate::hotkeys::unregister(token);
    }

    fn system_info(&self) -> SystemInfo {
        // Windows 11 s'annonce encore en version 10 : seul le numéro de
        // construction le distingue.
        let mut info = SystemInfo::basic(if os_version().build >= 22000 { "Windows 11" } else { "Windows 10" });
        info.device_model = crate::services::device_model();
        info.memory_bytes = crate::services::memory_bytes();
        info.screens = crate::services::screens();
        info
    }

    fn announce(&self, source: Option<WidgetId>, text: &str, politeness: nativeui_platform::Politeness) -> PlatformResult<()> {
        let el = {
            let entries = self.entries.borrow();
            source
                .and_then(|id| entries.get(&id).map(|e| e.element.clone()))
                .or_else(|| entries.values().find(|e| e.kind == WidgetKind::Window).map(|e| e.element.clone()))
        };
        let Some(el) = el else {
            return Err(PlatformError::Failed("aucune fenêtre pour porter l'annonce".into()));
        };
        crate::accessibility::announce(&el, text, politeness).map_err(|e| PlatformError::Failed(format!("annonce : {e}")))
    }

    fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        let name = app_title();
        crate::services::notify(&name, title, body).map_err(|e| format!("notification : {e}").into())
    }

    fn locale(&self) -> String {
        crate::services::locale()
    }

    fn grab_to_png(&self, window: WidgetId, path: &Path) -> PlatformResult<()> {
        let w = self
            .entries
            .borrow()
            .get(&window)
            .and_then(|e| e.window.clone())
            .ok_or("fenêtre inconnue")?;
        let hwnd = w.hwnd().map_err(|e| e.to_string())?;
        // SAFETY: `hwnd` est celui d'une fenêtre ouverte de ce thread.
        let (width, height, rgba) = unsafe { capture(hwnd)? };
        Ok(crate::png::write_rgba(path, width, height, &rgba)?)
    }
}

/// Copie la zone client d'une fenêtre (`PrintWindow`, rendu composé inclus).
impl WinUiBackend {
    fn is_popup(&self, id: WidgetId) -> bool {
        matches!(self.entries.borrow().get(&id).map(|e| e.kind), Some(WidgetKind::Dialog | WidgetKind::Popover))
    }

    /// `XamlRoot` de la fenêtre qui contient `id`.
    fn xaml_root(&self, entries: &HashMap<WidgetId, Entry>, mut id: WidgetId) -> Option<XamlRoot> {
        for _ in 0..256 {
            let e = entries.get(&id)?;
            if let Some(w) = &e.window {
                return xaml::ui(w.root()).ok()?.XamlRoot().ok();
            }
            if let Ok(r) = xaml::ui(&e.element).and_then(|u| u.XamlRoot()) {
                return Some(r);
            }
            id = e.parent.or_else(|| crate::extra::owner(e))?;
        }
        None
    }

    /// Fenêtre de `id`, sinon la première fenêtre ouverte.
    fn parent_window(&self, id: Option<WidgetId>) -> Option<Rc<WinWindow>> {
        let entries = self.entries.borrow();
        id.and_then(|id| entries.get(&id))
            .and_then(|e| e.window.clone())
            .or_else(|| entries.values().find_map(|e| e.window.clone()))
    }

    /// Fenêtre propriétaire du presse-papiers (n'importe quelle fenêtre de l'app).
    fn any_hwnd(&self) -> HWND {
        self.entries
            .borrow()
            .values()
            .find_map(|e| e.window.as_ref().and_then(|w| w.hwnd().ok()))
            .unwrap_or(std::ptr::null_mut())
    }
}

unsafe fn capture(hwnd: HWND) -> Result<(u32, u32, Vec<u8>), String> {
    const PW_CLIENTONLY: u32 = 1;
    let mut rc = RECT::default();
    // SAFETY: `rc` est un `RECT` valide que l'appel remplit.
    if unsafe { GetClientRect(hwnd, &mut rc) } == windows_core::BOOL(0) {
        return Err("GetClientRect a échoué".into());
    }
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    if w <= 0 || h <= 0 {
        return Err("fenêtre non affichée".into());
    }
    // SAFETY: chaque objet GDI créé ici est rendu ici ; `px` compte `h` lignes
    // de `w` pixels de 32 bits, ce que décrit `info`.
    unsafe {
        let screen = GetDC(hwnd);
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp as HGDIOBJ);
        let printed = PrintWindow(hwnd, mem, PW_CLIENTONLY | PW_RENDERFULLCONTENT as u32);
        SelectObject(mem, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // lignes de haut en bas
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(
            mem,
            bmp,
            0,
            h as u32,
            px.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS as u32,
        );
        let _ = DeleteObject(bmp as HGDIOBJ);
        let _ = DeleteDC(mem);
        ReleaseDC(hwnd, screen);
        if printed == windows_core::BOOL(0) || lines == 0 {
            return Err("PrintWindow / GetDIBits a échoué".into());
        }
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2); // BGRA → RGBA
            p[3] = 255;
        }
        Ok((w as u32, h as u32, px))
    }
}

/// Répartiteur : `DispatcherQueue` du thread UI (agile), avec une file
/// d'attente tant que l'application n'est pas lancée.
#[derive(Default)]
pub(crate) struct WinUiDispatcher {
    state: Mutex<DispatchState>,
}

#[derive(Default)]
struct DispatchState {
    queue: Option<DispatcherQueue>,
    pending: Vec<Box<dyn FnOnce() + Send + 'static>>,
}

impl WinUiDispatcher {
    fn attach(&self, queue: DispatcherQueue) {
        let pending = {
            let mut s = self.state.lock().unwrap();
            s.queue = Some(queue.clone());
            std::mem::take(&mut s.pending)
        };
        for f in pending {
            enqueue(&queue, f);
        }
    }
}

fn enqueue(queue: &DispatcherQueue, f: Box<dyn FnOnce() + Send + 'static>) {
    let cell = Mutex::new(Some(f));
    let handler = DispatcherQueueHandler::new(move || {
        let f = cell.lock().ok().and_then(|mut c| c.take());
        if let Some(f) = f {
            f();
        }
    });
    if let Ok(q) = queue.cast::<IDispatcherQueue>() {
        let _ = q.TryEnqueue(&handler);
    }
}

/// Widget NativeUI le plus proche qui contient `el`, en remontant l'arbre
/// visuel (un contrôle prend le focus dans une partie de son modèle).
fn owner_of(entries: &HashMap<WidgetId, Entry>, el: windows_core::IInspectable) -> Option<WidgetId> {
    let mut cur = el.cast::<DependencyObject>().ok();
    while let Some(d) = cur {
        if let Ok(u) = d.cast::<UIElement>() {
            if let Some((id, _)) = entries.iter().find(|(_, e)| e.element == u) {
                return Some(*id);
            }
        }
        cur = VisualTreeHelper::GetParent(&d).ok();
    }
    None
}

impl Dispatcher for WinUiDispatcher {
    fn invoke(&self, f: Box<dyn FnOnce() + Send + 'static>) {
        let mut s = self.state.lock().unwrap();
        match &s.queue {
            Some(q) => {
                let q = q.clone();
                drop(s);
                enqueue(&q, f);
            }
            None => s.pending.push(f),
        }
    }
}
