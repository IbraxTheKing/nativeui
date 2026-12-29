//! Canaux thread de travail → thread UI.
//!
//! ```ignore
//! // Flux ordinaire : chaque valeur est livrée, dans l'ordre.
//! let (tx, rx) = nativeui_core::channel::<f64>();
//! rx.attach(move |cpu| cpu_label.set_text(format!("{cpu:.0} %")));
//! std::thread::spawn(move || loop { tx.send(read_cpu()).ok(); });
//!
//! // Progression : seule la dernière valeur compte.
//! let (tx, rx) = nativeui_core::latest_channel::<u32>();
//!
//! // Diagnostics d'un IDE : capacité bornée (le producteur attend) et
//! // livraison par lots (une mise à jour d'interface par tour de boucle).
//! let (tx, rx) = nativeui_core::bounded_channel::<Diagnostic>(4096);
//! rx.attach_batch(512, move |lot| problems.extend(lot));
//! ```
//!
//! | Canal | Capacité | Quand c'est plein | Livraison |
//! |---|---|---|---|
//! | [`channel`] (*UnboundedChannel*) | illimitée | — | chaque valeur, dans l'ordre |
//! | [`bounded_channel`] (*BoundedChannel*) | `cap` | `send` attend (backpressure), `try_send` renvoie [`TrySendError::Full`] | chaque valeur, dans l'ordre |
//! | [`latest_channel`] (*LatestChannel*) | 1 | la valeur précédente est remplacée | la dernière valeur seulement |
//! | [`batch_channel`] (*BatchChannel*) | illimitée | — | par lots ([`Receiver::attach_batch`]), dans l'ordre |
//!
//! ## Garanties
//!
//! - Le closure attaché s'exécute **toujours sur le thread UI** : il peut
//!   manipuler les widgets.
//! - **Ordre** : les valeurs d'un même `Sender` arrivent dans l'ordre
//!   d'envoi ; entre plusieurs `Sender`, dans l'ordre où elles sont entrées
//!   dans le canal.
//! - **Livraison** : toute valeur acceptée (`send` → `Ok`) est livrée, sauf
//!   avec [`latest_channel`], qui écrase les valeurs non encore lues, et si
//!   le `Receiver` est libéré sans avoir été attaché.
//! - **Un seul réveil en attente par canal** : mille envois avant que le
//!   thread UI ne se libère coûtent un seul passage dans la file du système.
//! - **Thread UI jamais bloqué** : chaque réveil traite au plus
//!   [`MAX_PER_WAKE`] valeurs (ou un lot) puis rend la main ; la suite est
//!   traitée au tour de boucle suivant.
//! - `send` sur un canal borné plein **bloque le thread appelant** : ne
//!   l'appelez jamais depuis le thread UI (utilisez `try_send`).
//! - Quand tous les `Sender` sont libérés et le canal vidé, le closure est
//!   libéré ; `send` renvoie `Err` dès que le `Receiver` n'existe plus.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use nativeui_platform::Dispatcher;

use crate::Context;

/// Nombre maximal de valeurs livrées par réveil du thread UI.
pub const MAX_PER_WAKE: usize = 256;

thread_local! {
    static RECEIVERS: RefCell<HashMap<u64, Rc<dyn Fn() -> Drain>>> = RefCell::new(HashMap::new());
    static NEXT_KEY: Cell<u64> = const { Cell::new(1) };
}

/// Résultat d'un passage du closure attaché.
#[derive(PartialEq, Eq)]
enum Drain {
    /// File vide, des `Sender` existent encore.
    Idle,
    /// Il reste des valeurs : re-planifier un réveil.
    More,
    /// File vide et plus aucun `Sender` : détacher.
    Closed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Unbounded,
    Bounded(usize),
    Latest,
}

struct State<T> {
    items: VecDeque<T>,
    senders: usize,
    receiver_alive: bool,
}

struct Shared<T> {
    mode: Mode,
    state: Mutex<State<T>>,
    not_full: Condvar,
    dispatcher: Arc<dyn Dispatcher>,
    key: u64,
    wake_pending: AtomicBool,
}

impl<T: Send + 'static> Shared<T> {
    /// Planifie un réveil du thread UI s'il n'y en a pas déjà un en attente.
    fn notify(self: &Arc<Self>) {
        if self.wake_pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let me = self.clone();
        self.dispatcher.invoke(Box::new(move || {
            me.wake_pending.store(false, Ordering::Release);
            let drain = RECEIVERS.with(|r| r.borrow().get(&me.key).cloned());
            if let Some(d) = drain {
                match d() {
                    Drain::Idle => {}
                    Drain::More => me.notify(),
                    Drain::Closed => {
                        RECEIVERS.with(|r| r.borrow_mut().remove(&me.key));
                    }
                }
            }
        }));
    }

    /// Retire au plus `max` valeurs.
    fn take(&self, max: usize) -> (Vec<T>, Drain) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let n = st.items.len().min(max);
        let out: Vec<T> = st.items.drain(..n).collect();
        let drain = if !st.items.is_empty() {
            Drain::More
        } else if st.senders == 0 {
            Drain::Closed
        } else {
            Drain::Idle
        };
        drop(st);
        if n > 0 {
            self.not_full.notify_all();
        }
        (out, drain)
    }
}

/// Le `Receiver` n'existe plus : la valeur est rendue.
#[derive(Debug)]
pub struct SendError<T>(pub T);

/// Échec de [`Sender::try_send`].
#[derive(Debug)]
pub enum TrySendError<T> {
    /// Canal borné plein : réessayer plus tard, ou regrouper.
    Full(T),
    /// Le `Receiver` n'existe plus.
    Disconnected(T),
}

/// Extrémité d'envoi d'un canal ; se clone et passe d'un thread à l'autre.
pub struct Sender<T: Send + 'static> {
    shared: Arc<Shared<T>>,
}

impl<T: Send + 'static> Clone for Sender<T> {
    fn clone(&self) -> Self {
        self.shared
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .senders += 1;
        Self {
            shared: self.shared.clone(),
        }
    }
}

impl<T: Send + 'static> Drop for Sender<T> {
    fn drop(&mut self) {
        let last = {
            let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            st.senders -= 1;
            st.senders == 0
        };
        if last {
            // Le receveur se détache au prochain passage.
            self.shared.notify();
        }
    }
}

impl<T: Send + 'static> Sender<T> {
    /// Envoie `value`. Sur un canal borné plein, attend qu'il y ait de la
    /// place (backpressure) : à n'utiliser que hors du thread UI.
    pub fn send(&self, value: T) -> Result<(), SendError<T>> {
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if !st.receiver_alive {
                return Err(SendError(value));
            }
            match self.shared.mode {
                Mode::Bounded(cap) if st.items.len() >= cap => {
                    st = self
                        .shared
                        .not_full
                        .wait(st)
                        .unwrap_or_else(|e| e.into_inner());
                }
                _ => break,
            }
        }
        self.push(st, value);
        Ok(())
    }

    /// Envoie `value` sans jamais attendre.
    pub fn try_send(&self, value: T) -> Result<(), TrySendError<T>> {
        let st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if !st.receiver_alive {
            return Err(TrySendError::Disconnected(value));
        }
        if let Mode::Bounded(cap) = self.shared.mode {
            if st.items.len() >= cap {
                return Err(TrySendError::Full(value));
            }
        }
        self.push(st, value);
        Ok(())
    }

    /// Valeurs en attente de livraison (mesure de saturation).
    pub fn pending(&self) -> usize {
        self.shared
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .items
            .len()
    }

    /// Capacité du canal (`None` : illimitée).
    pub fn capacity(&self) -> Option<usize> {
        match self.shared.mode {
            Mode::Unbounded => None,
            Mode::Bounded(c) => Some(c),
            Mode::Latest => Some(1),
        }
    }

    fn push(&self, mut st: std::sync::MutexGuard<'_, State<T>>, value: T) {
        if self.shared.mode == Mode::Latest {
            st.items.clear();
        }
        st.items.push_back(value);
        drop(st);
        self.shared.notify();
    }
}

/// Extrémité de réception, à relier au thread de l'interface par [`Receiver::attach`].
pub struct Receiver<T: Send + 'static> {
    shared: Arc<Shared<T>>,
    attached: bool,
}

impl<T: Send + 'static> Drop for Receiver<T> {
    fn drop(&mut self) {
        if !self.attached {
            self.shared
                .state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .receiver_alive = false;
            self.shared.not_full.notify_all();
        }
    }
}

impl<T: Send + 'static> Receiver<T> {
    /// Branche le traitement côté UI, une valeur à la fois. Le receveur vit
    /// jusqu'à ce que tous les `Sender` soient libérés et le canal vidé.
    pub fn attach(self, f: impl Fn(T) + 'static) {
        let shared = self.shared.clone();
        self.install(Rc::new(move || {
            let (items, drain) = shared.take(MAX_PER_WAKE);
            for v in items {
                f(v);
            }
            drain
        }));
    }

    /// Branche le traitement côté UI **par lots** : `f` reçoit toutes les
    /// valeurs arrivées depuis le dernier passage (au plus `max_batch`),
    /// dans l'ordre. Idéal pour mettre à jour une vue une seule fois par
    /// tour de boucle (diagnostics, résultats de recherche, journal).
    pub fn attach_batch(self, max_batch: usize, f: impl Fn(Vec<T>) + 'static) {
        let shared = self.shared.clone();
        let max = max_batch.max(1);
        self.install(Rc::new(move || {
            let (items, drain) = shared.take(max);
            if !items.is_empty() {
                f(items);
            }
            drain
        }));
    }

    fn install(mut self, drain: Rc<dyn Fn() -> Drain>) {
        self.attached = true;
        let key = self.shared.key;
        RECEIVERS.with(|r| r.borrow_mut().insert(key, drain));
        // Valeurs envoyées avant `attach`.
        self.shared.wake_pending.store(false, Ordering::Release);
        self.shared.notify();
    }
}

fn make<T: Send + 'static>(mode: Mode) -> (Sender<T>, Receiver<T>) {
    if let Mode::Bounded(0) = mode {
        panic!("NativeUI : un canal borné doit avoir une capacité d'au moins 1");
    }
    let dispatcher = Context::current().dispatcher();
    let key = NEXT_KEY.with(|k| {
        let v = k.get();
        k.set(v + 1);
        v
    });
    let shared = Arc::new(Shared {
        mode,
        state: Mutex::new(State {
            items: VecDeque::new(),
            senders: 1,
            receiver_alive: true,
        }),
        not_full: Condvar::new(),
        dispatcher,
        key,
        // Pas de réveil avant `attach` : les valeurs attendent dans la file.
        wake_pending: AtomicBool::new(true),
    });
    (
        Sender {
            shared: shared.clone(),
        },
        Receiver {
            shared,
            attached: false,
        },
    )
}

/// Canal non borné (*UnboundedChannel*) ; à créer sur le thread UI (après
/// `Application::new`).
pub fn channel<T: Send + 'static>() -> (Sender<T>, Receiver<T>) {
    make(Mode::Unbounded)
}

/// Canal borné (*BoundedChannel*) : au plus `capacity` valeurs en attente ;
/// au-delà, `send` attend et `try_send` renvoie [`TrySendError::Full`].
pub fn bounded_channel<T: Send + 'static>(capacity: usize) -> (Sender<T>, Receiver<T>) {
    make(Mode::Bounded(capacity))
}

/// Canal « dernière valeur » (*LatestChannel*) : chaque envoi remplace la
/// valeur non encore lue (progression, position, état courant).
pub fn latest_channel<T: Send + 'static>() -> (Sender<T>, Receiver<T>) {
    make(Mode::Latest)
}

/// Canal par lots (*BatchChannel*) : canal non borné destiné à
/// [`Receiver::attach_batch`].
pub fn batch_channel<T: Send + 'static>() -> (Sender<T>, Receiver<T>) {
    make(Mode::Unbounded)
}
