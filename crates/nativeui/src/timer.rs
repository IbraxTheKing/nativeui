use std::cell::Cell;
use std::rc::Rc;

use nativeui_core::Signal;
use nativeui_platform::TimerToken;

use crate::widget::ctx;

/// Minuteur sur le thread UI (`QTimer`).
#[derive(Clone)]
pub struct Timer {
    interval_ms: Rc<Cell<u64>>,
    token: Rc<Cell<Option<TimerToken>>>,
    timeout: Signal<()>,
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

impl Timer {
    /// Minuteur arrêté, sans délai.
    pub fn new() -> Self {
        Self {
            interval_ms: Rc::new(Cell::new(1000)),
            token: Rc::new(Cell::new(None)),
            timeout: Signal::new(),
        }
    }

    /// Minuteur arrêté, qui battra toutes les `ms` millisecondes.
    pub fn with_interval(ms: u64) -> Self {
        let t = Self::new();
        t.set_interval(ms);
        t
    }

    /// Change le délai, en millisecondes.
    pub fn set_interval(&self, ms: u64) {
        self.interval_ms.set(ms);
        if self.is_active() {
            self.start();
        }
    }

    /// Émis à chaque battement.
    pub fn timeout(&self) -> &Signal<()> {
        &self.timeout
    }

    /// Démarre, ou repart de zéro.
    pub fn start(&self) {
        self.stop();
        let sig = self.timeout.clone();
        let token = ctx().start_timer(
            self.interval_ms.get(),
            Box::new(move || {
                sig.emit(&());
                true
            }),
        );
        self.token.set(Some(token));
    }

    /// Arrête.
    pub fn stop(&self) {
        if let Some(t) = self.token.take() {
            ctx().stop_timer(t);
        }
    }

    /// Le minuteur tourne-t-il ?
    pub fn is_active(&self) -> bool {
        let t = self.token.take();
        self.token.set(t);
        t.is_some()
    }

    /// Exécute `f` une seule fois après `ms` millisecondes.
    pub fn single_shot(ms: u64, f: impl FnOnce() + 'static) {
        let mut f = Some(f);
        ctx().start_timer(
            ms,
            Box::new(move || {
                if let Some(f) = f.take() {
                    f();
                }
                false
            }),
        );
    }
}
