//! Événements : une seule forme de rappel pour tous.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CString};
use std::path::PathBuf;

use crate::canvas::{key_name, pixels, pointer_data, pointer_kind};
use nativeui::{Date, LifecycleEvent, Signal, WidgetExt};

use crate::registry::{self, Choice, Object, Task};
use crate::status::{err, invalid, pointer, status, NuiStatus, Res, NUI_ERROR_NULL_ARGUMENT};
use crate::text::{c_path, c_text};
use crate::types::*;

/// Sorte d'un événement. Entre parenthèses : qui l'émet, puis le champ de
/// `NuiEvent` rempli.
pub type NuiEventType = i32;
/// Clic, ou activation au clavier (bouton ; texte, icône, image, pastille,
/// carte et dispositions deviennent alors cliquables).
pub const NUI_EVENT_CLICKED: NuiEventType = 1;
/// L'utilisateur a modifié le texte (champ et zone de texte ; `text`).
pub const NUI_EVENT_TEXT_CHANGED: NuiEventType = 2;
/// Touche Entrée (champ de saisie).
pub const NUI_EVENT_ACTIVATED: NuiEventType = 3;
/// Coché ou non, déplié ou non (case, interrupteur, section ; `checked`).
pub const NUI_EVENT_TOGGLED: NuiEventType = 4;
/// Nouvelle valeur (curseur, champ numérique ; `value`).
pub const NUI_EVENT_VALUE_CHANGED: NuiEventType = 5;
/// Autre élément choisi (choix, liste, onglets ; `index`).
pub const NUI_EVENT_SELECTION_CHANGED: NuiEventType = 6;
/// Autre date (date ; `year`, `month`, `day`, à 0 si elle est effacée).
pub const NUI_EVENT_DATE_CHANGED: NuiEventType = 7;
/// Commande choisie (fenêtre : barre d'outils et menus ; bandeau ; dialogue ;
/// widget qui porte un menu ; `text` : identifiant de la commande).
pub const NUI_EVENT_ACTION: NuiEventType = 8;
/// L'utilisateur veut fermer la fenêtre ; voir `nui_window_set_confirm_close`.
pub const NUI_EVENT_CLOSE_REQUESTED: NuiEventType = 9;
/// Refermé par l'utilisateur (dialogue, bulle, bandeau).
pub const NUI_EVENT_CLOSED: NuiEventType = 10;
/// Nouvelle taille (fenêtre, surface ; `width`, `height`).
pub const NUI_EVENT_RESIZED: NuiEventType = 11;
/// La fenêtre devient ou cesse d'être active (`checked`).
pub const NUI_EVENT_ACTIVE_CHANGED: NuiEventType = 12;
/// Autre page affichée (fenêtre ; `text` : identifiant de la page).
pub const NUI_EVENT_PAGE_CHANGED: NuiEventType = 13;
/// Texte du champ de recherche (fenêtre ; `text`).
pub const NUI_EVENT_SEARCH_CHANGED: NuiEventType = 14;
/// Fichiers déposés (fenêtre ; `paths`, `path_count`).
pub const NUI_EVENT_FILES_DROPPED: NuiEventType = 15;
/// L'utilisateur veut fermer un onglet (`index`) ; à l'application de le
/// retirer.
pub const NUI_EVENT_TAB_CLOSE_REQUESTED: NuiEventType = 16;
/// Poignée déplacée (volets ; `index` : taille du volet gardé, en pixels).
pub const NUI_EVENT_SPLIT_MOVED: NuiEventType = 17;
/// Le focus clavier entre dans le widget ou en sort (`checked`).
pub const NUI_EVENT_FOCUS_CHANGED: NuiEventType = 18;
/// L'objet n'existe plus (tout objet sauf une connexion). `source` ne sert
/// plus qu'à le reconnaître : toute fonction répond déjà
/// `NUI_ERROR_INVALID_HANDLE`.
pub const NUI_EVENT_DESTROYED: NuiEventType = 19;
/// Battement (minuteur).
pub const NUI_EVENT_TIMEOUT: NuiEventType = 20;
/// Bouton enfoncé, ou doigt posé (surface ; `x`, `y`, `button`, `clicks`).
pub const NUI_EVENT_POINTER_DOWN: NuiEventType = 21;
/// Déplacement, bouton enfoncé ou non (surface ; `x`, `y`, `button`).
pub const NUI_EVENT_POINTER_MOVED: NuiEventType = 22;
/// Bouton relâché (surface ; `x`, `y`, `button`).
pub const NUI_EVENT_POINTER_UP: NuiEventType = 23;
/// Le pointeur entre dans la surface (`x`, `y`).
pub const NUI_EVENT_POINTER_ENTERED: NuiEventType = 24;
/// Le pointeur en sort (`x`, `y`).
pub const NUI_EVENT_POINTER_LEFT: NuiEventType = 25;
/// Geste interrompu : ne pas attendre `NUI_EVENT_POINTER_UP` (surface).
pub const NUI_EVENT_POINTER_CANCELLED: NuiEventType = 26;
/// Molette ou défilement (surface ; `x`, `y` : déplacement, en pixels).
pub const NUI_EVENT_SCROLLED: NuiEventType = 27;
/// Touche qui n'écrit rien, ou raccourci (surface ; `text` : « Left »,
/// « Primary+C », comme dans un menu).
pub const NUI_EVENT_KEY_PRESSED: NuiEventType = 28;
/// Texte tapé, déjà composé (surface ; `text`).
pub const NUI_EVENT_TEXT_INPUT: NuiEventType = 29;

/// La boucle d'événements tourne (application).
pub const NUI_EVENT_STARTED: NuiEventType = 40;
/// Passage en arrière-plan, sur mobile (application).
pub const NUI_EVENT_SUSPENDED: NuiEventType = 41;
/// Retour au premier plan (application).
pub const NUI_EVENT_RESUMED: NuiEventType = 42;
/// La boucle est arrêtée, les widgets existent encore (application).
pub const NUI_EVENT_CLOSING: NuiEventType = 43;
/// Thème, accent ou réglage du système (application, surface ; `checked` : sombre).
pub const NUI_EVENT_APPEARANCE_CHANGED: NuiEventType = 44;

/// Fonction confiée à `nui_application_post`. Reçu par ce rappel seulement.
pub const NUI_EVENT_POSTED: NuiEventType = 60;
/// Réponse à un dialogue (`index` : bouton, `NUI_NO_INDEX` s'il est refermé
/// sans choix ; `text` : texte saisi). Reçu par ce rappel seulement.
pub const NUI_EVENT_RESPONSE: NuiEventType = 61;
/// Réponse à un sélecteur de fichiers (`paths`, `path_count` : 0 si
/// l'utilisateur renonce). Reçu par ce rappel seulement.
pub const NUI_EVENT_FILES_CHOSEN: NuiEventType = 62;
/// Contenu du presse-papiers (`text`, NULL s'il n'y a pas de texte). Reçu par
/// ce rappel seulement.
pub const NUI_EVENT_CLIPBOARD_TEXT: NuiEventType = 63;

/// Ce que reçoit un rappel. L'événement et tout ce qu'il désigne ne sont
/// valables que pendant l'appel : copier ce qui doit durer.
///
/// Des champs peuvent être ajoutés à la fin ; `struct_size` dit lesquels
/// existent. Un champ que l'événement ne remplit pas vaut 0, NULL ou, pour
/// `index`, `NUI_NO_INDEX`.
#[repr(C)]
pub struct NuiEvent {
    /// Taille de cette structure dans la bibliothèque, en octets.
    pub struct_size: u32,
    /// Sorte de l'événement.
    pub kind: NuiEventType,
    /// Objet qui l'émet ; l'application pour une réponse ou un appel différé.
    pub source: *mut NuiObject,
    /// Texte, en UTF-8.
    pub text: *const c_char,
    /// Position, ou nombre entier.
    pub index: i64,
    /// Nombre.
    pub value: f64,
    /// Oui ou non.
    pub checked: NuiBool,
    /// Largeur, en pixels logiques.
    pub width: i32,
    /// Hauteur, en pixels logiques.
    pub height: i32,
    /// Année.
    pub year: i32,
    /// Mois, de 1 à 12.
    pub month: i32,
    /// Jour, de 1 à 31.
    pub day: i32,
    /// Chemins de fichiers.
    pub paths: *const *const c_char,
    /// Nombre de chemins.
    pub path_count: usize,
    /// Abscisse dans la surface, ou défilement, en pixels logiques.
    pub x: f64,
    /// Ordonnée dans la surface, ou défilement, en pixels logiques.
    pub y: f64,
    /// Bouton de la souris.
    pub button: NuiPointerButton,
    /// Nombre de clics : 2 pour un double-clic.
    pub clicks: i32,
}

/// Fonction appelée pour un événement, toujours sur le thread de l'interface,
/// jamais pendant l'appel qui l'a confiée. Aucune exception, aucun `longjmp` ne
/// doit en sortir.
pub type NuiCallback = Option<unsafe extern "C" fn(event: *const NuiEvent, user_data: *mut c_void)>;

/// Libère `user_data`. Appelée une fois et une seule, quand NativeUI ne s'en
/// servira plus : abonnement défait, réponse reçue, objet détruit. Si la
/// fonction qui reçoit `user_data` échoue, l'appel a lieu tout de suite, sur le
/// thread appelant.
pub type NuiDestroy = Option<unsafe extern "C" fn(user_data: *mut c_void)>;

/// Rappel de l'application et ses données.
pub(crate) struct Callback {
    f: NuiCallback,
    data: *mut c_void,
    destroy: NuiDestroy,
}

// SAFETY: les données ne sont lues que par les fonctions de l'application, sur
// le thread de l'interface. Le contrat de `nui_application_post` et de
// `NuiDestroy` dit quand elles changent de thread.
unsafe impl Send for Callback {}

impl Callback {
    /// À construire avant toute vérification : `destroy` sera appelée même si
    /// la suite échoue.
    pub fn new(f: NuiCallback, data: *mut c_void, destroy: NuiDestroy) -> Self {
        Self { f, data, destroy }
    }

    pub fn check(self) -> Res<Self> {
        if self.f.is_none() {
            return err(NUI_ERROR_NULL_ARGUMENT, "fonction de rappel : NULL");
        }
        Ok(self)
    }

    fn call(&self, p: &Payload) {
        if let Some(f) = self.f {
            // SAFETY: `f` et `data` viennent ensemble de l'application ; tout
            // ce que désigne l'événement appartient à `p`.
            unsafe { f(&p.event, self.data) }
        }
    }

    pub fn call_with(&self, source: usize, kind: i32, data: Data) {
        self.call(&Payload::new(source, kind, data));
    }
}

impl Drop for Callback {
    fn drop(&mut self) {
        if let Some(d) = self.destroy.take() {
            // SAFETY: seule libération de `data`, qui n'est plus lu ensuite.
            unsafe { d(self.data) }
        }
    }
}

/// Contenu d'un événement, côté Rust.
#[derive(Default)]
pub(crate) struct Data {
    pub text: Option<String>,
    pub index: Option<i64>,
    pub value: f64,
    pub checked: bool,
    pub size: (i32, i32),
    pub date: Option<Date>,
    pub paths: Vec<PathBuf>,
    pub at: (f64, f64),
    pub button: NuiPointerButton,
    pub clicks: i32,
}

impl Data {
    pub fn text(s: &str) -> Self {
        Self { text: Some(s.into()), ..Self::default() }
    }
    pub fn index(i: Option<usize>) -> Self {
        Self { index: Some(from_index(i)), ..Self::default() }
    }
    pub fn checked(checked: bool) -> Self {
        Self { checked, ..Self::default() }
    }
    pub fn paths(paths: Vec<PathBuf>) -> Self {
        Self { paths, ..Self::default() }
    }
}

/// L'événement C et la mémoire qu'il désigne.
struct Payload {
    event: NuiEvent,
    _text: Option<CString>,
    _paths: Vec<CString>,
    _pointers: Vec<*const c_char>,
}

impl Payload {
    fn new(source: usize, kind: i32, d: Data) -> Self {
        let text = d.text.as_deref().map(c_text);
        let paths: Vec<CString> = d.paths.iter().map(|p| c_path(p)).collect();
        let pointers: Vec<*const c_char> = paths.iter().map(|p| p.as_ptr()).collect();
        let (year, month, day) = d.date.unwrap_or_default();
        let event = NuiEvent {
            struct_size: std::mem::size_of::<NuiEvent>() as u32,
            kind,
            source: source as *mut NuiObject,
            text: text.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            index: d.index.unwrap_or(NUI_NO_INDEX),
            value: d.value,
            checked: d.checked.into(),
            width: d.size.0,
            height: d.size.1,
            year,
            month: month as i32,
            day: day as i32,
            paths: if pointers.is_empty() { std::ptr::null() } else { pointers.as_ptr() },
            path_count: pointers.len(),
            x: d.at.0,
            y: d.at.1,
            button: d.button,
            clicks: d.clicks,
        };
        Self { event, _text: text, _paths: paths, _pointers: pointers }
    }
}

/// Abonnés d'un objet, par sorte d'événement.
pub(crate) struct Hub {
    source: usize,
    signals: RefCell<HashMap<i32, Signal<Payload>>>,
}

impl Hub {
    pub fn new(source: usize) -> Self {
        Self { source, signals: RefCell::default() }
    }

    pub fn emit(&self, kind: i32, data: Data) {
        let signal = self.signals.borrow().get(&kind).cloned();
        if let Some(s) = signal.filter(|s| s.slot_count() > 0) {
            s.emit(&Payload::new(self.source, kind, data));
        }
    }

    /// Le signal de cette sorte ; `hook` le relie à l'objet la première fois.
    fn signal(&self, kind: i32, hook: impl FnOnce() -> Res<()>) -> Res<Signal<Payload>> {
        if let Some(s) = self.signals.borrow().get(&kind) {
            return Ok(s.clone());
        }
        hook()?;
        Ok(self.signals.borrow_mut().entry(kind).or_default().clone())
    }
}

/// Relie un signal de NativeUI au concentrateur de l'objet.
macro_rules! link {
    ($hub:ident, $kind:expr, $signal:expr, |$v:pat_param| $data:expr) => {{
        let (hub, kind) = ($hub.clone(), $kind);
        $signal.connect(move |$v| hub.emit(kind, $data));
    }};
}

/// Prépare un objet à émettre `kind`. Erreur s'il ne l'émet jamais.
fn hook(object: &Object, hub: &std::rc::Rc<Hub>, kind: i32) -> Res<()> {
    use Object as O;
    match (kind, object) {
        (NUI_EVENT_DESTROYED, o) if !matches!(o, O::Connection(..)) => {}
        (NUI_EVENT_CLICKED, O::Button(w)) => link!(hub, kind, w.clicked(), |_| Data::default()),
        (NUI_EVENT_CLICKED, O::Label(_) | O::Icon(_) | O::Image(_) | O::Badge(_) | O::Card(_) | O::Layout(_) | O::Grid(_)) => {
            if let Some(w) = object.widget() {
                let hub = hub.clone();
                w.on_click(move || hub.emit(kind, Data::default()));
            }
        }
        (NUI_EVENT_TEXT_CHANGED, O::LineEdit(w)) => link!(hub, kind, w.text_changed(), |t| Data::text(t)),
        (NUI_EVENT_TEXT_CHANGED, O::TextEdit(w)) => link!(hub, kind, w.text_changed(), |t| Data::text(t)),
        (NUI_EVENT_ACTIVATED, O::LineEdit(w)) => link!(hub, kind, w.return_pressed(), |_| Data::default()),
        (NUI_EVENT_TOGGLED, O::CheckBox(w)) => link!(hub, kind, w.toggled(), |v| Data::checked(*v)),
        (NUI_EVENT_TOGGLED, O::Switch(w)) => link!(hub, kind, w.toggled(), |v| Data::checked(*v)),
        (NUI_EVENT_TOGGLED, O::Expander(w)) => link!(hub, kind, w.toggled(), |v| Data::checked(*v)),
        (NUI_EVENT_VALUE_CHANGED, O::Slider(w)) => link!(hub, kind, w.value_changed(), |v| Data { value: *v, ..Data::default() }),
        (NUI_EVENT_VALUE_CHANGED, O::NumberField(w)) => link!(hub, kind, w.value_changed(), |v| Data { value: *v, ..Data::default() }),
        (NUI_EVENT_SELECTION_CHANGED, O::Choice(Choice::Combo(w))) => link!(hub, kind, w.current_index_changed(), |i| Data::index(*i)),
        (NUI_EVENT_SELECTION_CHANGED, O::Choice(Choice::Segmented(w))) => link!(hub, kind, w.current_index_changed(), |i| Data::index(*i)),
        (NUI_EVENT_SELECTION_CHANGED, O::List(w)) => link!(hub, kind, w.current_row_changed(), |i| Data::index(*i)),
        (NUI_EVENT_SELECTION_CHANGED, O::Tabs(w)) => link!(hub, kind, w.current_changed(), |i| Data::index(*i)),
        (NUI_EVENT_TAB_CLOSE_REQUESTED, O::Tabs(w)) => link!(hub, kind, w.close_requested(), |i| Data::index(Some(*i))),
        (NUI_EVENT_DATE_CHANGED, O::DatePicker(w)) => link!(hub, kind, w.date_changed(), |d| Data { date: *d, ..Data::default() }),
        (NUI_EVENT_SPLIT_MOVED, O::Splitter(w)) => link!(hub, kind, w.moved(), |px| Data { index: Some(i64::from(*px)), ..Data::default() }),

        (NUI_EVENT_RESIZED, O::Canvas(w)) => link!(hub, kind, w.resized(), |s| Data { size: pixels(*s), ..Data::default() }),
        (NUI_EVENT_POINTER_DOWN..=NUI_EVENT_POINTER_CANCELLED, O::Canvas(w)) => {
            let hub = hub.clone();
            w.pointer().connect(move |p| {
                if pointer_kind(p.phase) == kind {
                    hub.emit(kind, pointer_data(p));
                }
            });
        }
        (NUI_EVENT_SCROLLED, O::Canvas(w)) => link!(hub, kind, w.scrolled(), |(x, y)| Data { at: ((*x).into(), (*y).into()), ..Data::default() }),
        (NUI_EVENT_KEY_PRESSED, O::Canvas(w)) => link!(hub, kind, w.key_pressed(), |k| Data::text(&key_name(k))),
        (NUI_EVENT_TEXT_INPUT, O::Canvas(w)) => link!(hub, kind, w.text_input(), |t| Data::text(t)),
        (NUI_EVENT_APPEARANCE_CHANGED, O::Canvas(w)) => link!(hub, kind, w.appearance_changed(), |a| Data::checked(a.dark)),

        (NUI_EVENT_CLOSE_REQUESTED, O::Window(w)) => link!(hub, kind, w.close_requested(), |_| Data::default()),
        (NUI_EVENT_RESIZED, O::Window(w)) => link!(hub, kind, w.resized(), |s| Data { size: *s, ..Data::default() }),
        (NUI_EVENT_ACTIVE_CHANGED, O::Window(w)) => link!(hub, kind, w.active_changed(), |v| Data::checked(*v)),
        (NUI_EVENT_PAGE_CHANGED, O::Window(w)) => link!(hub, kind, w.current_page_changed(), |p| Data::text(p)),
        (NUI_EVENT_SEARCH_CHANGED, O::Window(w)) => link!(hub, kind, w.search_changed(), |t| Data::text(t)),
        (NUI_EVENT_FILES_DROPPED, O::Window(w)) => link!(hub, kind, w.files_dropped(), |p| Data::paths(p.clone())),
        // Émis par les commandes elles-mêmes : voir `window::command`.
        (NUI_EVENT_ACTION, O::Window(_)) => {}
        (NUI_EVENT_ACTION, O::InfoBar(w)) => link!(hub, kind, w.action_triggered(), |id| Data::text(id)),
        (NUI_EVENT_ACTION, O::Dialog(w)) => link!(hub, kind, w.response(), |id| Data::text(id)),
        (NUI_EVENT_CLOSED, O::InfoBar(w)) => link!(hub, kind, w.closed(), |_| Data::default()),
        (NUI_EVENT_CLOSED, O::Dialog(w)) => link!(hub, kind, w.rejected(), |_| Data::default()),
        (NUI_EVENT_CLOSED, O::Popover(w)) => link!(hub, kind, w.closed(), |_| Data::default()),
        (_, O::Dialog(_) | O::Popover(_) | O::Window(_)) => return unknown(kind, object),
        (NUI_EVENT_ACTION | NUI_EVENT_FOCUS_CHANGED, o) if o.widget().is_some() => {
            if let Some(w) = o.widget() {
                let hub = hub.clone();
                if kind == NUI_EVENT_ACTION {
                    w.on_menu(move |id| hub.emit(kind, Data::text(id)));
                } else {
                    w.on_focus_changed(move |v| hub.emit(kind, Data::checked(v)));
                }
            }
        }

        (NUI_EVENT_TIMEOUT, O::Timer(t)) => link!(hub, kind, t.timeout(), |_| Data::default()),
        (NUI_EVENT_STARTED | NUI_EVENT_SUSPENDED | NUI_EVENT_RESUMED | NUI_EVENT_CLOSING, O::Application(a)) => {
            let hub = hub.clone();
            a.lifecycle().connect(move |e| {
                let k = match e {
                    LifecycleEvent::ApplicationStarted => NUI_EVENT_STARTED,
                    LifecycleEvent::ApplicationSuspended => NUI_EVENT_SUSPENDED,
                    LifecycleEvent::ApplicationResumed => NUI_EVENT_RESUMED,
                    LifecycleEvent::ApplicationClosing => NUI_EVENT_CLOSING,
                    _ => return,
                };
                if k == kind {
                    hub.emit(k, Data::default());
                }
            });
        }
        (NUI_EVENT_APPEARANCE_CHANGED, O::Application(a)) => link!(hub, kind, a.appearance_changed(), |a| Data::checked(a.dark)),
        _ => return unknown(kind, object),
    }
    Ok(())
}

fn unknown(kind: i32, object: &Object) -> Res<()> {
    invalid(format!("{} n'émet pas l'événement {kind}", object.name()))
}

/// Appelle `callback` à chaque événement `kind` de `object`. Plusieurs
/// abonnements au même événement sont appelés dans l'ordre.
///
/// L'abonnement dure autant que l'objet. Le handle rendu permet de l'arrêter
/// avant (`nui_connection_disconnect`) ; il peut être ignoré. Un changement fait
/// par le programme n'émet rien, sauf la sélection des onglets et la page
/// d'une fenêtre.
///
/// NULL en cas d'erreur, par exemple si l'objet n'émet pas cet événement.
#[no_mangle]
pub unsafe extern "C" fn nui_object_connect(
    object: *mut NuiObject,
    kind: NuiEventType,
    callback: NuiCallback,
    user_data: *mut c_void,
    destroy: NuiDestroy,
) -> *mut NuiConnection {
    let cb = Callback::new(callback, user_data, destroy);
    pointer(|| {
        let o = registry::get(object)?;
        let cb = cb.check()?;
        let hub = registry::hub(object as usize)?;
        let signal = hub.signal(kind, || hook(&o, &hub, kind))?;
        let connection = signal.connect(move |p| cb.call(p));
        Ok(registry::add_connection(object as usize, connection)? as *mut NuiConnection)
    })
}

/// Arrête un abonnement, même pendant son propre rappel. Équivaut à
/// `nui_object_destroy`.
#[no_mangle]
pub unsafe extern "C" fn nui_connection_disconnect(connection: *mut NuiConnection) -> NuiStatus {
    status(|| {
        registry::get(connection)?;
        registry::destroy(connection as usize)
    })
}

/// Fait appeler `callback` par le thread de l'interface, au prochain tour de
/// la boucle. **Seule fonction, avec `nui_object_release`, qui s'appelle depuis
/// n'importe quel thread** pour agir sur l'interface. Les appels gardent leur
/// ordre.
///
/// Un appel encore en attente quand l'application est détruite n'a pas lieu ;
/// ses données sont libérées.
#[no_mangle]
pub unsafe extern "C" fn nui_application_post(callback: NuiCallback, user_data: *mut c_void, destroy: NuiDestroy) -> NuiStatus {
    let cb = Callback::new(callback, user_data, destroy);
    status(|| registry::post(Task::Call(cb.check()?)))
}
