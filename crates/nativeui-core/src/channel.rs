//! Canal thread de travail → thread UI.
//!
//! ```ignore
//! let (tx, rx) = nativeui_core::channel::<f64>();
//! rx.attach(move |cpu| cpu_label.set_text(format!("{cpu:.0} %")));
//! std::thread::spawn(move || loop { tx.send(read_cpu()).ok(); });
//! ```
//!
//! `Sender` est `Send + Clone` ; le closure attaché au `Receiver` s'exécute
//! toujours sur le thread UI et peut donc manipuler les widgets.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{mpsc, Arc};

use nativeui_platform::Dispatcher;

use crate::Context;

thread_local! {
    static RECEIVERS: RefCell<HashMap<u64, Rc<dyn Fn()>>> = RefCell::new(HashMap::new());
    static NEXT_KEY: Cell<u64> = const { Cell::new(1) };
}

fn wake(key: u64) {
    let drain = RECEIVERS.with(|r| r.borrow().get(&key).cloned());
    if let Some(d) = drain {
        d();
    }
}

#[derive(Debug)]
pub struct SendError<T>(pub T);

pub struct Sender<T: Send + 'static> {
    tx: mpsc::Sender<T>,
    dispatcher: Arc<dyn Dispatcher>,
    key: u64,
}

impl<T: Send + 'static> Clone for Sender<T> {
    fn clone(&self) -> Self {
        Self { tx: self.tx.clone(), dispatcher: self.dispatcher.clone(), key: self.key }
    }
}

impl<T: Send + 'static> Sender<T> {
    pub fn send(&self, value: T) -> Result<(), SendError<T>> {
        self.tx.send(value).map_err(|e| SendError(e.0))?;
        let key = self.key;
        self.dispatcher.invoke(Box::new(move || wake(key)));
        Ok(())
    }
}

pub struct Receiver<T: Send + 'static> {
    rx: mpsc::Receiver<T>,
    key: u64,
}

impl<T: Send + 'static> Receiver<T> {
    /// Branche le traitement côté UI. Le receveur vit jusqu'à la fin du
    /// programme (ou jusqu'à ce que tous les `Sender` soient libérés).
    pub fn attach(self, f: impl Fn(T) + 'static) {
        let key = self.key;
        let rx = self.rx;
        RECEIVERS.with(|r| {
            r.borrow_mut().insert(
                key,
                Rc::new(move || loop {
                    match rx.try_recv() {
                        Ok(v) => f(v),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            RECEIVERS.with(|r| r.borrow_mut().remove(&key));
                            break;
                        }
                    }
                }),
            );
        });
    }
}

/// Crée un canal ; doit être appelé sur le thread UI (après `Application::new`).
pub fn channel<T: Send + 'static>() -> (Sender<T>, Receiver<T>) {
    let dispatcher = Context::current().dispatcher();
    let key = NEXT_KEY.with(|k| {
        let v = k.get();
        k.set(v + 1);
        v
    });
    let (tx, rx) = mpsc::channel();
    (Sender { tx, dispatcher, key }, Receiver { rx, key })
}
