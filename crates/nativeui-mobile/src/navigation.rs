//! Navigation par pile d'écrans.
//!
//! Un écran est désigné par une **route** (`"note/42"`) et construit par la
//! fabrique enregistrée sous son nom. La pile tient donc dans une liste de
//! chaînes : c'est ce qu'il faut enregistrer quand le système suspend
//! l'application, car il peut l'arrêter sans autre préavis.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use nativeui::{MainWindow, Signal, StackTransition, StackedWidget, Timer, Widget, WidgetId};
use nativeui_core::Context;
use nativeui_platform::{LifecycleEvent, Platform, UiEvent};

type Callback = Rc<dyn Fn()>;
type BackGuard = Rc<dyn Fn() -> bool>;
type Factory = Rc<dyn Fn(&str) -> Screen>;

/// Écran : un contenu, un titre et ce qu'il fait quand il apparaît ou
/// disparaît.
#[derive(Clone)]
pub struct Screen {
    title: String,
    content: WidgetId,
    on_appear: Option<Callback>,
    on_disappear: Option<Callback>,
    on_back: Option<BackGuard>,
}

impl Screen {
    /// Écran et son titre.
    pub fn new(title: impl Into<String>, content: &impl Widget) -> Self {
        Self {
            title: title.into(),
            content: content.widget_id(),
            on_appear: None,
            on_disappear: None,
            on_back: None,
        }
    }

    /// L'écran devient visible : ouvert, découvert par un retour, ou
    /// application reprise.
    pub fn on_appear(mut self, f: impl Fn() + 'static) -> Self {
        self.on_appear = Some(Rc::new(f));
        self
    }

    /// L'écran n'est plus visible : recouvert, fermé, ou application
    /// suspendue. Arrêter ici capteurs, lecture et minuteurs.
    pub fn on_disappear(mut self, f: impl Fn() + 'static) -> Self {
        self.on_disappear = Some(Rc::new(f));
        self
    }

    /// Intercepte le retour ; renvoyer vrai pour rester sur l'écran
    /// (fermer un panneau, confirmer l'abandon d'une saisie).
    pub fn on_back(mut self, f: impl Fn() -> bool + 'static) -> Self {
        self.on_back = Some(Rc::new(f));
        self
    }
}

/// Aucune fabrique n'est enregistrée pour cette route.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnknownRoute(pub String);

impl fmt::Display for UnknownRoute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "route inconnue : {:?}", self.0)
    }
}

impl std::error::Error for UnknownRoute {}

#[derive(Clone)]
struct Entry {
    route: String,
    screen: Screen,
}

struct NavState {
    stack: StackedWidget,
    entries: RefCell<Vec<Entry>>,
    routes: RefCell<HashMap<String, Factory>>,
    /// Écran qui a reçu « apparaît » sans « disparaît » depuis.
    visible: RefCell<Option<Screen>>,
    suspended: Cell<bool>,
    changed: Signal<usize>,
    exit_requested: Signal<()>,
}

/// Durée laissée à la transition avant de détruire l'écran quitté.
const TRANSITION_MS: u64 = 400;

impl NavState {
    fn build(&self, route: &str) -> Result<Entry, UnknownRoute> {
        let (name, argument) = route.split_once('/').unwrap_or((route, ""));
        let factory = self
            .routes
            .borrow()
            .get(name)
            .cloned()
            .ok_or_else(|| UnknownRoute(route.into()))?;
        Ok(Entry {
            route: route.into(),
            screen: factory(argument),
        })
    }

    fn add(&self, e: Entry) {
        Context::current().append(self.stack.widget_id(), e.screen.content);
        self.entries.borrow_mut().push(e);
    }

    /// Montre le haut de la pile et prévient les écrans concernés.
    fn show_top(&self, transition: StackTransition) {
        let Some(top) = self.entries.borrow().last().map(|e| e.screen.content) else {
            return;
        };
        // Un écran quitté peut encore être là, le temps de sa transition :
        // l'indice vient des enfants réels.
        let index = Context::current()
            .children(self.stack.widget_id())
            .iter()
            .position(|c| *c == top);
        self.stack.set_transition(transition);
        self.stack.set_current_index(index.unwrap_or(0));
        self.update_visible();
        let depth = self.entries.borrow().len();
        self.changed.emit(&depth);
    }

    fn update_visible(&self) {
        let top = if self.suspended.get() {
            None
        } else {
            self.entries.borrow().last().map(|e| e.screen.clone())
        };
        let before = self.visible.borrow().clone();
        if before.as_ref().map(|s| s.content) == top.as_ref().map(|s| s.content) {
            return;
        }
        *self.visible.borrow_mut() = top.clone();
        let notify = |s: &Screen, visible, f: &Option<Callback>| {
            Context::current().dispatch(UiEvent::Lifecycle(LifecycleEvent::ViewVisible(
                s.content, visible,
            )));
            if let Some(f) = f {
                f();
            }
        };
        if let Some(s) = &before {
            notify(s, false, &s.on_disappear);
        }
        // Un écran quitté a pu naviguer à son tour : ne pas annoncer un
        // écran déjà recouvert.
        let current = self.visible.borrow().as_ref().map(|s| s.content);
        if let Some(s) = top.filter(|s| current == Some(s.content)) {
            notify(&s, true, &s.on_appear);
        }
    }

    /// Détruit les écrans retirés une fois la transition passée.
    fn discard(removed: Vec<Entry>) {
        if removed.is_empty() {
            return;
        }
        let ids: Vec<WidgetId> = removed.iter().map(|e| e.screen.content).collect();
        Timer::single_shot(TRANSITION_MS, move || {
            if let Some(c) = Context::try_current() {
                ids.iter().for_each(|id| c.destroy(*id));
            }
        });
    }
}

/// Pile d'écrans, à placer dans une fenêtre comme n'importe quel widget.
///
/// ```ignore
/// let nav = Navigator::new();
/// nav.register("notes", { let nav = nav.clone(); move |_| liste(&nav) });
/// nav.register("note", |id| Screen::new("Note", &detail(id)));
/// nav.push("notes")?;
/// nav.push("note/42")?;
/// nav.handle_back(&window); // bouton ou geste Retour du système
/// ```
#[derive(Clone)]
pub struct Navigator {
    state: Rc<NavState>,
}

impl Navigator {
    /// Pile vide.
    pub fn new() -> Self {
        let c = Context::current();
        let state = Rc::new(NavState {
            stack: StackedWidget::new(),
            entries: RefCell::default(),
            routes: RefCell::default(),
            visible: RefCell::new(None),
            suspended: Cell::new(false),
            changed: Signal::new(),
            exit_requested: Signal::new(),
        });
        // L'état vit autant que le widget, et ne survit pas par l'application.
        let s = state.clone();
        c.add_handler(
            state.stack.widget_id(),
            Rc::new(move |_| {
                let _ = &s;
            }),
        );
        let weak = Rc::downgrade(&state);
        c.on_app_event(Rc::new(move |e| {
            let Some(s) = weak.upgrade() else { return };
            match e {
                UiEvent::Lifecycle(LifecycleEvent::ApplicationSuspended) => s.suspended.set(true),
                UiEvent::Lifecycle(LifecycleEvent::ApplicationResumed) => s.suspended.set(false),
                _ => return,
            }
            s.update_visible();
        }));
        Self { state }
    }

    /// Associe un nom de route à la fonction qui construit son écran ; elle
    /// reçoit ce qui suit le premier `/`.
    pub fn register(&self, name: &str, factory: impl Fn(&str) -> Screen + 'static) {
        self.state
            .routes
            .borrow_mut()
            .insert(name.into(), Rc::new(factory));
    }

    /// Ouvre un écran par-dessus l'actuel, qui garde son état.
    pub fn push(&self, route: &str) -> Result<(), UnknownRoute> {
        let e = self.state.build(route)?;
        let first = self.state.entries.borrow().is_empty();
        self.state.add(e);
        self.state.show_top(if first {
            StackTransition::None
        } else {
            StackTransition::SlideForward
        });
        Ok(())
    }

    /// Remplace l'écran actuel (après une connexion : pas de retour possible).
    pub fn replace(&self, route: &str) -> Result<(), UnknownRoute> {
        let e = self.state.build(route)?;
        let old = self.state.entries.borrow_mut().pop();
        self.state.add(e);
        self.state.show_top(StackTransition::Crossfade);
        NavState::discard(old.into_iter().collect());
        Ok(())
    }

    /// Ferme l'écran actuel. Renvoie faux s'il est le dernier : la pile
    /// n'est jamais vidée.
    pub fn pop(&self) -> bool {
        let depth = self.depth();
        depth > 1 && self.pop_to(depth - 1)
    }

    /// Revient au premier écran.
    pub fn pop_to_root(&self) -> bool {
        self.pop_to(1)
    }

    fn pop_to(&self, depth: usize) -> bool {
        if self.depth() <= depth {
            return false;
        }
        let removed = self.state.entries.borrow_mut().split_off(depth);
        self.state.show_top(StackTransition::SlideBack);
        NavState::discard(removed);
        true
    }

    /// Retour demandé par l'utilisateur : l'écran peut l'intercepter
    /// ([`Screen::on_back`]). Au premier écran, émet
    /// [`exit_requested`](Self::exit_requested) et renvoie faux.
    pub fn back(&self) -> bool {
        let guard = self
            .state
            .entries
            .borrow()
            .last()
            .and_then(|e| e.screen.on_back.clone());
        if guard.is_some_and(|g| g()) || self.pop() {
            return true;
        }
        self.state.exit_requested.emit(&());
        false
    }

    /// Relie le retour du système : bouton ou geste Android, balayage depuis
    /// le bord sous iOS, bouton de la barre de titre sur desktop.
    ///
    /// Au premier écran, le retour quitte l'application sous Android (après
    /// [`exit_requested`](Self::exit_requested)), sauf si l'écran
    /// l'intercepte ; ailleurs, il ne fait rien.
    pub fn handle_back(&self, window: &MainWindow) {
        let nav = Rc::downgrade(&self.state);
        window.back_requested().connect(move |_| {
            if let Some(state) = nav.upgrade() {
                let c = Context::current();
                if !(Navigator { state }).back() && c.capabilities().platform == Platform::Android {
                    c.quit();
                }
            }
        });
        // Bouton Retour de la fenêtre : visible quand il mène quelque part.
        window.set_back_enabled(self.can_go_back());
        let w = window.clone();
        self.changed()
            .connect(move |depth| w.set_back_enabled(*depth > 1));
    }

    /// Nombre d'écrans empilés.
    pub fn depth(&self) -> usize {
        self.state.entries.borrow().len()
    }

    /// Y a-t-il un écran derrière celui-ci ?
    pub fn can_go_back(&self) -> bool {
        self.depth() > 1
    }

    /// Titre de l'écran actuel.
    pub fn title(&self) -> String {
        self.state
            .entries
            .borrow()
            .last()
            .map_or(String::new(), |e| e.screen.title.clone())
    }

    /// Route de l'écran actuel.
    pub fn route(&self) -> Option<String> {
        self.state.entries.borrow().last().map(|e| e.route.clone())
    }

    /// Routes de la pile, à enregistrer sur `ApplicationSuspended`.
    pub fn save(&self) -> Vec<String> {
        self.state
            .entries
            .borrow()
            .iter()
            .map(|e| e.route.clone())
            .collect()
    }

    /// Remplace la pile par des routes enregistrées. Seul le dernier écran
    /// apparaît. Une route inconnue (ancienne version) laisse la pile telle
    /// quelle.
    pub fn restore(&self, routes: &[String]) -> Result<(), UnknownRoute> {
        if let Some(bad) = routes.iter().find(|r| !self.knows(r)) {
            return Err(UnknownRoute(bad.clone()));
        }
        if routes.is_empty() {
            return Ok(());
        }
        let new = routes
            .iter()
            .map(|r| self.state.build(r))
            .collect::<Result<Vec<_>, _>>()?;
        let old = std::mem::take(&mut *self.state.entries.borrow_mut());
        new.into_iter().for_each(|e| self.state.add(e));
        self.state.show_top(StackTransition::None);
        NavState::discard(old);
        Ok(())
    }

    fn knows(&self, route: &str) -> bool {
        self.state
            .routes
            .borrow()
            .contains_key(route.split('/').next().unwrap_or(route))
    }

    /// L'écran actuel a changé ; porte la profondeur (titre, bouton Retour).
    pub fn changed(&self) -> &Signal<usize> {
        &self.state.changed
    }

    /// Retour demandé au premier écran. Android quitte alors l'activité ;
    /// iOS n'a pas d'équivalent.
    pub fn exit_requested(&self) -> &Signal<()> {
        &self.state.exit_requested
    }
}

impl Default for Navigator {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Navigator {
    fn widget_id(&self) -> WidgetId {
        self.state.stack.widget_id()
    }
}
