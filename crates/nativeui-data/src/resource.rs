//! Valeur chargée en arrière-plan.

use std::cell::Cell;
use std::rc::Rc;

use nativeui::prelude::*;

/// État d'une [`Resource`].
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Load<T> {
    /// Rien n'a été demandé.
    #[default]
    Idle,
    /// Chargement en cours ; la valeur précédente, s'il y en a une, reste
    /// affichable.
    Loading(Option<T>),
    /// Valeur chargée.
    Ready(T),
    /// Échec, avec l'explication à montrer.
    Failed(String),
}

impl<T> Load<T> {
    /// Dernière valeur connue, même pendant un nouveau chargement.
    pub fn value(&self) -> Option<&T> {
        match self {
            Load::Ready(v) | Load::Loading(Some(v)) => Some(v),
            _ => None,
        }
    }

    /// Un chargement est-il en cours ?
    pub fn is_loading(&self) -> bool {
        matches!(self, Load::Loading(_))
    }
}

/// Valeur chargée sur un autre thread : fichier, requête, calcul long.
///
/// ```no_run
/// use nativeui::prelude::*;
/// use nativeui_data::{Load, Resource};
///
/// let label = Label::new("");
/// let text = Resource::new();
/// text.state().observe({
///     let label = label.clone();
///     move |s: &Load<String>| label.set_text(match s {
///         Load::Ready(t) => t.clone(),
///         Load::Failed(e) => format!("Échec : {e}"),
///         _ => "Chargement…".into(),
///     })
/// });
/// text.load(|| std::fs::read_to_string("notes.txt").map_err(|e| e.to_string()));
/// ```
///
/// Aucun moteur asynchrone n'est nécessaire. Avec le vôtre, appeler `load` avec
/// une fonction qui attend la tâche (`runtime.block_on(…)`).
pub struct Resource<T: Clone + PartialEq + Send + 'static> {
    state: Property<Load<T>>,
    turn: Rc<Cell<u64>>,
}

impl<T: Clone + PartialEq + Send + 'static> Clone for Resource<T> {
    fn clone(&self) -> Self {
        Self { state: self.state.clone(), turn: self.turn.clone() }
    }
}

impl<T: Clone + PartialEq + Send + 'static> Default for Resource<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + PartialEq + Send + 'static> Resource<T> {
    /// Rien de chargé.
    pub fn new() -> Self {
        Self { state: Property::new(Load::Idle), turn: Rc::default() }
    }

    /// État observable.
    pub fn state(&self) -> &Property<Load<T>> {
        &self.state
    }

    /// Lance `work` sur un autre thread. Un chargement plus ancien est
    /// abandonné : sa réponse, même tardive, ne remplacera pas celle-ci. Son
    /// thread finit quand même son travail.
    pub fn load(&self, work: impl FnOnce() -> Result<T, String> + Send + 'static) {
        let turn = self.turn.get() + 1;
        self.turn.set(turn);
        let before = self.state.get().value().cloned();
        self.state.set(Load::Loading(before));
        // Un changement d'état peut avoir relancé ou annulé.
        if self.turn.get() != turn {
            return;
        }
        let (tx, rx) = channel::<Result<T, String>>();
        let me = self.clone();
        rx.attach(move |answer| {
            if me.turn.get() == turn {
                me.state.set(match answer {
                    Ok(v) => Load::Ready(v),
                    Err(e) => Load::Failed(e),
                });
            }
        });
        let run = move || {
            // Une panique devient un échec, pas un chargement sans fin.
            let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|p| {
                let text = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
                Err(text.unwrap_or_else(|| "erreur interne".into()))
            });
            let _ = tx.send(answer);
        };
        if let Err(e) = std::thread::Builder::new().name("nativeui-data".into()).spawn(run) {
            self.state.set(Load::Failed(e.to_string()));
        }
    }

    /// Abandonne le chargement en cours et oublie la valeur.
    pub fn clear(&self) {
        self.turn.set(self.turn.get() + 1);
        self.state.set(Load::Idle);
    }
}
