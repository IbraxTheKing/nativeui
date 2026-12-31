//! Table des handles, état de l'application, passages entre threads.
//!
//! Un handle est le numéro d'une entrée de la table, jamais une adresse. Les
//! numéros ne resservent pas : un handle périmé est reconnu, il ne désigne
//! jamais un autre objet.
//!
//! Règle de ce module : aucun emprunt de la table ne dure pendant un appel à
//! NativeUI ou au code de l'application, qui peuvent tous deux y revenir.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::ThreadId;

use nativeui::{
    Application, Badge, Canvas, Card, CheckBox, ComboBox, Connection, DatePicker, Dialog, Expander, FlowLayout, GridLayout, HBoxLayout, Icon, ImageView,
    InfoBar, Label, LineEdit, ListWidget, MainWindow, MenuModel, NumberField, Overlay, Popover, ProgressBar, PushButton, ScrollArea, SegmentedControl,
    Separator, Slider, Spinner, Splitter, StackedWidget, Switch, TabWidget, TextEdit, Timer, VBoxLayout, Widget, WidgetExt, WidgetId,
};
use nativeui_core::Context;
use nativeui_platform::Dispatcher;

use crate::canvas::SketchCell;
use crate::event::{Callback, Data, Hub, NUI_EVENT_DESTROYED, NUI_EVENT_POSTED};
use crate::headless::Headless;
use crate::status::{
    err, invalid, Res, NUI_ERROR_ALREADY_INITIALIZED, NUI_ERROR_INVALID_HANDLE, NUI_ERROR_INVALID_STATE, NUI_ERROR_NOT_INITIALIZED,
    NUI_ERROR_NULL_ARGUMENT, NUI_ERROR_WRONG_THREAD, NUI_ERROR_WRONG_TYPE,
};
use crate::types::*;

/// Un widget quelconque, par son identifiant.
#[derive(Clone, Copy)]
pub(crate) struct AnyWidget(pub WidgetId);
impl Widget for AnyWidget {
    fn widget_id(&self) -> WidgetId {
        self.0
    }
}

/// Dispositions réunies sous `NuiLayout`.
#[derive(Clone)]
pub(crate) enum Layout {
    Vertical(VBoxLayout),
    Horizontal(HBoxLayout),
    Flow(FlowLayout),
    Overlay(Overlay),
}
impl Widget for Layout {
    fn widget_id(&self) -> WidgetId {
        match self {
            Layout::Vertical(l) => l.widget_id(),
            Layout::Horizontal(l) => l.widget_id(),
            Layout::Flow(l) => l.widget_id(),
            Layout::Overlay(l) => l.widget_id(),
        }
    }
}

/// Choix réunis sous `NuiChoice`.
#[derive(Clone)]
pub(crate) enum Choice {
    Combo(ComboBox),
    Segmented(SegmentedControl),
}
impl Widget for Choice {
    fn widget_id(&self) -> WidgetId {
        match self {
            Choice::Combo(w) => w.widget_id(),
            Choice::Segmented(w) => w.widget_id(),
        }
    }
}

pub(crate) type MenuCell = Rc<RefCell<MenuModel>>;

/// Type C et type Rust d'un handle.
pub(crate) trait Handle {
    type Target: Clone;
    fn pick(o: &Object) -> Option<Self::Target>;
}

macro_rules! objects {
    ($($variant:ident($rust:ty) = $c:ident),* $(,)?) => {
        /// Ce que désigne un handle.
        #[derive(Clone)]
        pub(crate) enum Object {
            Application(Application),
            Menu(MenuCell),
            Drawing(SketchCell),
            Timer(Timer),
            /// Objet qui émet, et ce qui défait l'abonnement.
            Connection(usize, Rc<Cell<Option<Connection>>>),
            $($variant($rust),)*
        }

        impl Object {
            pub fn name(&self) -> &'static str {
                match self {
                    Object::Application(_) => "NuiApplication",
                    Object::Menu(_) => "NuiMenu",
                    Object::Drawing(_) => "NuiDrawing",
                    Object::Timer(_) => "NuiTimer",
                    Object::Connection(..) => "NuiConnection",
                    $(Object::$variant(_) => stringify!($c),)*
                }
            }

            pub fn widget(&self) -> Option<AnyWidget> {
                match self {
                    $(Object::$variant(w) => Some(AnyWidget(w.widget_id())),)*
                    _ => None,
                }
            }
        }

        $(
            impl Handle for $c {
                type Target = $rust;
                fn pick(o: &Object) -> Option<$rust> {
                    match o {
                        Object::$variant(w) => Some(w.clone()),
                        _ => None,
                    }
                }
            }
        )*
    };
}

objects! {
    Window(MainWindow) = NuiWindow,
    Label(Label) = NuiLabel,
    Button(PushButton) = NuiButton,
    LineEdit(LineEdit) = NuiLineEdit,
    TextEdit(TextEdit) = NuiTextEdit,
    CheckBox(CheckBox) = NuiCheckBox,
    Switch(Switch) = NuiSwitch,
    Slider(Slider) = NuiSlider,
    NumberField(NumberField) = NuiNumberField,
    Choice(Choice) = NuiChoice,
    List(ListWidget) = NuiList,
    DatePicker(DatePicker) = NuiDatePicker,
    ProgressBar(ProgressBar) = NuiProgressBar,
    Spinner(Spinner) = NuiSpinner,
    Icon(Icon) = NuiIcon,
    Badge(Badge) = NuiBadge,
    Image(ImageView) = NuiImage,
    InfoBar(InfoBar) = NuiInfoBar,
    Separator(Separator) = NuiSeparator,
    Layout(Layout) = NuiLayout,
    Grid(GridLayout) = NuiGrid,
    Card(Card) = NuiCard,
    ScrollArea(ScrollArea) = NuiScrollArea,
    Expander(Expander) = NuiExpander,
    Stack(StackedWidget) = NuiStack,
    Tabs(TabWidget) = NuiTabs,
    Splitter(Splitter) = NuiSplitter,
    Canvas(Canvas) = NuiCanvas,
    Dialog(Dialog) = NuiDialog,
    Popover(Popover) = NuiPopover,
}

impl Handle for NuiApplication {
    type Target = Application;
    fn pick(o: &Object) -> Option<Application> {
        match o {
            Object::Application(a) => Some(a.clone()),
            _ => None,
        }
    }
}
impl Handle for NuiMenu {
    type Target = MenuCell;
    fn pick(o: &Object) -> Option<MenuCell> {
        match o {
            Object::Menu(m) => Some(m.clone()),
            _ => None,
        }
    }
}
impl Handle for NuiDrawing {
    type Target = SketchCell;
    fn pick(o: &Object) -> Option<SketchCell> {
        match o {
            Object::Drawing(d) => Some(d.clone()),
            _ => None,
        }
    }
}
impl Handle for NuiTimer {
    type Target = Timer;
    fn pick(o: &Object) -> Option<Timer> {
        match o {
            Object::Timer(t) => Some(t.clone()),
            _ => None,
        }
    }
}
impl Handle for NuiConnection {
    type Target = ();
    fn pick(o: &Object) -> Option<()> {
        matches!(o, Object::Connection(..)).then_some(())
    }
}
impl Handle for NuiWidget {
    type Target = AnyWidget;
    fn pick(o: &Object) -> Option<AnyWidget> {
        o.widget()
    }
}
impl Handle for NuiObject {
    type Target = Object;
    fn pick(o: &Object) -> Option<Object> {
        Some(o.clone())
    }
}

#[derive(Clone)]
struct Entry {
    object: Object,
    hub: Rc<Hub>,
    /// Abonnements dont cet objet est la source.
    connections: Vec<usize>,
    /// L'application ne garde plus ce handle : voir [`release`].
    released: bool,
    /// Fenêtre, dialogue ou bulle à l'écran : vit sans parent.
    presented: bool,
}

struct State {
    app: usize,
    objects: HashMap<usize, Entry>,
    widgets: HashMap<WidgetId, usize>,
    /// Rappels en attente d'une réponse du système.
    pending: HashMap<usize, Callback>,
    running: bool,
    /// Le système tient la boucle : elle tourne encore après [`run_loop`].
    external: bool,
    /// La boucle a déjà tourné.
    ran: bool,
    headless: Option<Rc<Headless>>,
}

thread_local! {
    // Jamais libéré à la fin du thread : le code de l'application (une machine
    // virtuelle, un interpréteur) peut avoir disparu avant.
    static STATE: ManuallyDrop<RefCell<Option<State>>> = const { ManuallyDrop::new(RefCell::new(None)) };
}

/// Ce que les autres threads peuvent atteindre.
struct Shared {
    /// Thread de l'interface, tant qu'une application existe.
    thread: Option<ThreadId>,
    dispatcher: Option<Arc<dyn Dispatcher>>,
    queue: VecDeque<Task>,
}
static SHARED: Mutex<Shared> = Mutex::new(Shared { thread: None, dispatcher: None, queue: VecDeque::new() });

pub(crate) enum Task {
    Call(Callback),
    Release(usize),
}

fn shared() -> MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Numéro suivant. De 8 en 8 : jamais NULL, et l'allure d'une adresse alignée.
fn next() -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(8);
    let n = NEXT.fetch_add(8, Ordering::Relaxed);
    // À 32 bits, un numéro qui resservirait désignerait un autre objet.
    assert!(n < usize::MAX / 2, "plus aucun handle disponible");
    n
}

fn with<T>(f: impl FnOnce(&mut State) -> Res<T>) -> Res<T> {
    STATE.with(|s| match s.borrow_mut().as_mut() {
        Some(s) => f(s),
        None if shared().thread.is_some() => err(NUI_ERROR_WRONG_THREAD, "à appeler depuis le thread de l'interface ; voir nui_application_post"),
        None => err(NUI_ERROR_NOT_INITIALIZED, "aucune application ; voir nui_application_create"),
    })
}

/// Vérifie le thread et la présence d'une application.
pub(crate) fn ready() -> Res<()> {
    with(|_| Ok(()))
}

pub(crate) fn is_ui_thread() -> bool {
    ready().is_ok()
}

pub(crate) fn context() -> Res<Context> {
    ready()?;
    Ok(Context::current())
}

// ── Handles ─────────────────────────────────────────────────────────────

fn entry(h: usize) -> Res<Entry> {
    with(|s| match s.objects.get(&h) {
        Some(e) => Ok(e.clone()),
        None => err(NUI_ERROR_INVALID_HANDLE, format!("objet détruit ou inconnu ({h:#x})")),
    })
}

/// L'objet que désigne `p`, s'il existe encore et s'il est de ce type.
pub(crate) fn get<T: Handle>(p: *mut T) -> Res<T::Target> {
    if p.is_null() {
        ready()?;
        return err(NUI_ERROR_NULL_ARGUMENT, format!("{} : NULL", type_name::<T>()));
    }
    let e = entry(p as usize)?;
    match T::pick(&e.object) {
        Some(o) => Ok(o),
        None => err(NUI_ERROR_WRONG_TYPE, format!("attendu : {}, reçu : {}", type_name::<T>(), e.object.name())),
    }
}

/// Comme [`get`], NULL donnant `None`.
pub(crate) fn opt<T: Handle>(p: *mut T) -> Res<Option<T::Target>> {
    if p.is_null() { Ok(None) } else { get(p).map(Some) }
}

fn type_name<T>() -> &'static str {
    std::any::type_name::<T>().rsplit("::").next().unwrap_or_default()
}

pub(crate) fn exists(h: usize) -> bool {
    entry(h).is_ok()
}

pub(crate) fn hub(h: usize) -> Res<Rc<Hub>> {
    entry(h).map(|e| e.hub)
}

fn insert(object: Object) -> Res<(usize, Rc<Hub>)> {
    let h = next();
    let hub = Rc::new(Hub::new(h));
    let e = Entry { object, hub: hub.clone(), connections: Vec::new(), released: false, presented: false };
    with(|s| {
        if let Some(w) = e.object.widget() {
            s.widgets.insert(w.0, h);
        }
        s.objects.insert(h, e);
        Ok(())
    })?;
    Ok((h, hub))
}

/// Donne un handle à un objet qui vient d'être créé.
pub(crate) fn register<T>(object: Object) -> Res<*mut T> {
    let widget = object.widget();
    let (h, _) = insert(object)?;
    if let Some(w) = widget {
        // La destruction d'un parent emporte ses enfants : c'est le Core qui
        // prévient, quel que soit le chemin.
        w.on_destroy(move || forget(h));
    }
    Ok(h as *mut T)
}

/// Retire de la table un objet détruit et défait ses abonnements.
fn forget(h: usize) {
    let Ok(e) = with(|s| {
        let e = s.objects.remove(&h);
        if let Some(w) = e.as_ref().and_then(|e| e.object.widget()) {
            s.widgets.remove(&w.0);
        }
        Ok(e)
    }) else {
        return;
    };
    let Some(e) = e else { return };
    e.hub.emit(NUI_EVENT_DESTROYED, Data::default());
    for c in e.connections {
        disconnect(c);
    }
}

fn handle_of(w: WidgetId) -> Option<usize> {
    with(|s| Ok(s.widgets.get(&w).copied())).ok().flatten()
}

// ── Abonnements ─────────────────────────────────────────────────────────

pub(crate) fn add_connection(source: usize, connection: Connection) -> Res<usize> {
    let (h, _) = insert(Object::Connection(source, Rc::new(Cell::new(Some(connection)))))?;
    with(|s| {
        if let Some(e) = s.objects.get_mut(&source) {
            e.connections.push(h);
        }
        Ok(())
    })?;
    Ok(h)
}

fn disconnect(h: usize) {
    let e = with(|s| Ok(s.objects.remove(&h))).ok().flatten();
    if let Some(Object::Connection(source, c)) = e.map(|e| e.object) {
        let _ = with(|s| {
            if let Some(e) = s.objects.get_mut(&source) {
                e.connections.retain(|c| *c != h);
            }
            Ok(())
        });
        if let Some(c) = c.take() {
            c.disconnect();
        }
    }
}

// ── Arbre ───────────────────────────────────────────────────────────────

fn parent_of(w: WidgetId) -> Option<WidgetId> {
    Context::try_current().and_then(|c| c.parent(w))
}

/// Retire un widget de son parent, en gardant le parent cohérent.
pub(crate) fn detach(w: WidgetId) -> Res<()> {
    let Some(p) = parent_of(w) else { return Ok(()) };
    let Some(parent) = handle_of(p) else {
        return err(NUI_ERROR_INVALID_STATE, "la page d'une fenêtre ne se retire pas : fermer la fenêtre");
    };
    match entry(parent)?.object {
        Object::Tabs(t) => {
            if let Some(i) = t.index_of(&AnyWidget(w)) {
                t.remove_tab(i);
            }
        }
        Object::Stack(s) => s.remove_widget(&AnyWidget(w)),
        _ => context()?.remove(p, w),
    }
    Ok(())
}

/// Prépare `child` à entrer dans `parent` : refuse les insertions impossibles
/// et le retire de son parent actuel.
pub(crate) fn adopt(parent: WidgetId, child: AnyWidget) -> Res<()> {
    let c = context()?;
    if c.kind(child.0).is_some_and(|k| k.is_toplevel()) {
        return invalid("une fenêtre, un dialogue ou une bulle ne se place pas dans un widget");
    }
    let mut up = Some(parent);
    while let Some(w) = up {
        if w == child.0 {
            return invalid("un widget ne se place ni dans lui-même ni dans son contenu");
        }
        up = c.parent(w);
    }
    detach(child.0)
}

/// Remplace le contenu d'un widget à un seul enfant.
pub(crate) fn replace_child(parent: WidgetId, child: AnyWidget, set: impl FnOnce(&AnyWidget)) -> Res<()> {
    let old = context()?.children(parent);
    if old.contains(&child.0) {
        return Ok(());
    }
    adopt(parent, child)?;
    set(&child);
    for w in old {
        sweep(w)?;
    }
    Ok(())
}

/// Détruit un widget que plus rien ne tient : ni l'application, ni un parent,
/// ni l'écran.
pub(crate) fn sweep(w: WidgetId) -> Res<()> {
    let Some(h) = handle_of(w) else { return Ok(()) };
    let e = entry(h)?;
    if e.released && !e.presented && parent_of(w).is_none() {
        destroy(h)?;
    }
    Ok(())
}

pub(crate) fn set_presented(w: WidgetId, on: bool) -> Res<()> {
    with(|s| {
        if let Some(e) = s.widgets.get(&w).copied().and_then(|h| s.objects.get_mut(&h)) {
            e.presented = on;
        }
        Ok(())
    })
}

/// Le système a masqué un dialogue ou une bulle. À détruire au tour suivant
/// s'il n'est plus gardé : l'événement est encore en cours.
pub(crate) fn hidden(w: WidgetId) {
    let _ = set_presented(w, false);
    let released = handle_of(w).filter(|h| entry(*h).is_ok_and(|e| e.released));
    if let Some(h) = released {
        let _ = post(Task::Release(h));
    }
}

// ── Destruction ─────────────────────────────────────────────────────────

pub(crate) fn destroy(h: usize) -> Res<()> {
    let e = entry(h)?;
    match &e.object {
        Object::Application(_) => return shutdown(h),
        Object::Connection(..) => disconnect(h),
        Object::Menu(_) | Object::Drawing(_) => forget(h),
        Object::Timer(t) => {
            t.stop();
            forget(h);
        }
        Object::Window(w) => w.close(),
        Object::Dialog(d) => d.close(),
        Object::Popover(p) => p.close(),
        o => {
            if let Some(w) = o.widget() {
                detach(w.0)?;
                context()?.destroy(w.0);
            }
        }
    }
    Ok(())
}

/// L'application ne garde plus ce handle. L'objet vit tant qu'un parent,
/// l'écran ou un minuteur en marche le tient.
pub(crate) fn release(h: usize) {
    if !is_ui_thread() {
        let _ = post(Task::Release(h));
        return;
    }
    let Ok(e) = with(|s| {
        Ok(s.objects.get_mut(&h).map(|e| {
            e.released = true;
            e.clone()
        }))
    }) else {
        return;
    };
    let _ = match e.map(|e| e.object) {
        Some(Object::Menu(_) | Object::Drawing(_)) => destroy(h),
        Some(Object::Timer(t)) if !t.is_active() => destroy(h),
        Some(o) => o.widget().map_or(Ok(()), |w| sweep(w.0)),
        None => Ok(()),
    };
}

/// Un minuteur arrêté n'est plus tenu que par l'application.
pub(crate) fn timer_stopped(h: usize) -> Res<()> {
    if entry(h)?.released { destroy(h) } else { Ok(()) }
}

// ── Application ─────────────────────────────────────────────────────────

/// Réserve la place de l'application avant de créer le backend.
pub(crate) fn start(create: impl FnOnce() -> Res<(Application, Option<Rc<Headless>>)>) -> Res<*mut NuiApplication> {
    {
        let mut s = shared();
        if s.thread.is_some() {
            return err(NUI_ERROR_ALREADY_INITIALIZED, "une application existe déjà dans ce processus");
        }
        s.thread = Some(std::thread::current().id());
    }
    // Rend la place si la création échoue ou panique.
    struct Place(bool);
    impl Drop for Place {
        fn drop(&mut self) {
            if !self.0 {
                shared().thread = None;
            }
        }
    }
    let mut place = Place(false);
    let (app, headless) = create()?;
    shared().dispatcher = Some(Context::current().dispatcher());
    let state = State { app: 0, objects: HashMap::new(), widgets: HashMap::new(), pending: HashMap::new(), running: false, external: false, ran: false, headless };
    STATE.with(|s| *s.borrow_mut() = Some(state));
    let (h, _) = insert(Object::Application(app))?;
    with(|s| {
        s.app = h;
        Ok(())
    })?;
    place.0 = true;
    Ok(h as *mut NuiApplication)
}

pub(crate) fn application() -> Res<usize> {
    with(|s| Ok(s.app))
}

pub(crate) fn headless() -> Res<Rc<Headless>> {
    with(|s| match &s.headless {
        Some(h) => Ok(h.clone()),
        None => err(NUI_ERROR_INVALID_STATE, "réservé à une application créée par nui_test_application_create"),
    })
}

/// Fait tourner la boucle d'événements.
pub(crate) fn run_loop(app: Application) -> Res<()> {
    with(|s| {
        if s.running {
            return err(NUI_ERROR_INVALID_STATE, "la boucle d'événements tourne déjà");
        }
        // WinUI ne redémarre pas dans un processus : la même règle partout.
        if s.ran && s.headless.is_none() {
            return err(NUI_ERROR_INVALID_STATE, "la boucle d'événements du système ne tourne qu'une fois");
        }
        (s.running, s.ran) = (true, true);
        Ok(())
    })?;
    struct Stop;
    impl Drop for Stop {
        fn drop(&mut self) {
            let _ = with(|s| {
                s.running = s.external;
                Ok(())
            });
        }
    }
    let _stop = Stop;
    let external = context()?.backend().has_external_loop();
    app.exec();
    with(|s| {
        s.external = external;
        Ok(())
    })
}

pub(crate) fn is_running() -> Res<bool> {
    with(|s| Ok(s.running))
}

/// Le système a arrêté la boucle qu'il tenait : tout se libère, et une autre
/// application peut commencer dans le même processus.
#[cfg_attr(not(any(target_os = "android", feature = "android-hote")), allow(dead_code))]
pub(crate) fn ended() {
    let app = with(|s| {
        (s.running, s.external) = (false, false);
        Ok(s.app)
    });
    if let Ok(h) = app {
        let _ = shutdown(h);
    }
}

fn shutdown(h: usize) -> Res<()> {
    // Sur mobile, un programme finit comme sur un ordinateur, par « lancer,
    // détruire » : l'application part avec l'activité.
    if with(|s| Ok(s.external))? {
        return Ok(());
    }
    if with(|s| Ok(s.running))? {
        return err(NUI_ERROR_INVALID_STATE, "la boucle d'événements tourne : appeler nui_application_quit d'abord");
    }
    // Plus rien n'entre depuis les autres threads.
    shared().dispatcher = None;
    let c = context()?;
    c.set_quit_on_last_window_closed(false);
    // Un rappel de destruction peut créer des objets : on recommence, sans
    // laisser une application fautive tourner pour toujours.
    for _ in 0..16 {
        let all: Vec<usize> = with(|s| Ok(s.objects.keys().copied().filter(|o| *o != h).collect()))?;
        if all.is_empty() {
            break;
        }
        for o in all {
            let Ok(e) = entry(o) else { continue };
            match e.object.widget() {
                // La racine emporte son contenu, pages comprises.
                Some(w) => {
                    let mut root = w.0;
                    while let Some(p) = c.parent(root) {
                        root = p;
                    }
                    if c.kind(root).is_some_and(|k| k.is_toplevel()) {
                        c.close_window(root);
                    } else {
                        c.destroy(root);
                    }
                }
                None => {
                    let _ = destroy(o);
                }
            }
        }
    }
    forget(h);
    let state = STATE.with(|s| s.borrow_mut().take());
    let tasks = std::mem::take(&mut shared().queue);
    shared().thread = None;
    // Libère les données confiées aux rappels jamais appelés.
    drop((state, tasks));
    Context::uninstall();
    Ok(())
}

// ── Rappels différés ────────────────────────────────────────────────────

/// Confie une tâche au thread de l'interface, depuis n'importe quel thread.
pub(crate) fn post(task: Task) -> Res<()> {
    let dispatcher = {
        let mut s = shared();
        let Some(d) = s.dispatcher.clone() else {
            drop(s);
            // `task` est libérée ici, hors du verrou.
            return err(NUI_ERROR_NOT_INITIALIZED, "aucune application, ou elle se ferme");
        };
        s.queue.push_back(task);
        d
    };
    dispatcher.invoke(Box::new(run_task));
    Ok(())
}

/// Une tâche par passage : l'interface garde la main entre deux.
fn run_task() {
    if !is_ui_thread() {
        return;
    }
    let task = shared().queue.pop_front();
    match task {
        Some(Task::Call(cb)) => {
            if let Ok(app) = application() {
                cb.call_with(app, NUI_EVENT_POSTED, Data::default());
            }
        }
        Some(Task::Release(h)) => release(h),
        None => {}
    }
}

/// Garde un rappel jusqu'à la réponse du système. Celui dont la réponse ne
/// vient jamais est libéré avec l'application.
pub(crate) fn wait(cb: Callback) -> Res<Pending> {
    let id = next();
    with(|s| {
        s.pending.insert(id, cb);
        Ok(())
    })?;
    Ok(Pending(id))
}

pub(crate) struct Pending(usize);
impl Pending {
    fn take(&self) -> Option<Callback> {
        with(|s| Ok(s.pending.remove(&self.0))).ok().flatten()
    }
    pub fn answer(self, event: i32, data: Data) {
        if let (Some(cb), Ok(app)) = (self.take(), application()) {
            cb.call_with(app, event, data);
        }
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        // Demande refusée : le rappel ne servira pas.
        drop(self.take());
    }
}
