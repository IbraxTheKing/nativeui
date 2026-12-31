//! Backend sans fenêtre : garde l'arbre que Core lui décrit, styles compris.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::discriminant;
use std::rc::Rc;
use std::sync::Arc;

use nativeui_platform::*;

/// Widget tel que le système le recevrait.
#[derive(Clone, Debug, Default)]
pub struct Widget {
    pub children: Vec<WidgetId>,
    /// Dernière valeur de chaque propriété.
    pub props: Vec<Prop>,
}

/// Valeur d'une propriété d'un widget : `prop!(w, Text)`.
macro_rules! prop {
    ($w:expr, $p:ident) => {
        $w.props.iter().find_map(|p| match p {
            nativeui_platform::Prop::$p(v) => Some(v.clone()),
            _ => None,
        })
    };
}
pub(super) use prop;

/// Arbre décrit par Core.
#[derive(Default)]
pub struct Tree {
    pub nodes: HashMap<WidgetId, (WidgetKind, Widget)>,
}

impl Tree {
    pub fn kind(&self, id: WidgetId) -> WidgetKind {
        self.nodes[&id].0
    }

    pub fn widget(&self, id: WidgetId) -> &Widget {
        &self.nodes[&id].1
    }
}

/// Backend de l'aperçu.
pub struct SimBackend {
    caps: Capabilities,
    appearance: Appearance,
    pub tree: RefCell<Tree>,
    timers: Cell<u64>,
}

impl SimBackend {
    pub fn new(caps: Capabilities, appearance: Appearance) -> Rc<Self> {
        Rc::new(Self { caps, appearance, tree: RefCell::default(), timers: Cell::new(0) })
    }
}

/// Aucun autre thread ne travaille pour l'aperçu.
struct NoThreads;

impl Dispatcher for NoThreads {
    fn invoke(&self, _: Box<dyn FnOnce() + Send + 'static>) {}
}

impl Backend for SimBackend {
    fn capabilities(&self) -> Capabilities {
        self.caps.clone()
    }
    fn set_event_sink(&self, _: EventSink) {}
    fn apply(&self, m: Mutation) {
        let nodes = &mut self.tree.borrow_mut().nodes;
        match m {
            Mutation::Create { id, kind } => {
                nodes.insert(id, (kind, Widget::default()));
            }
            Mutation::Set { id, prop } => {
                if let Some((_, w)) = nodes.get_mut(&id) {
                    // Les classes natives s'ajoutent, le reste se remplace.
                    if !matches!(prop, Prop::StyleClass(_)) {
                        w.props.retain(|p| discriminant(p) != discriminant(&prop));
                    }
                    w.props.push(prop);
                }
            }
            Mutation::Insert { parent, child, index } => {
                if let Some((_, w)) = nodes.get_mut(&parent) {
                    w.children.insert(index.min(w.children.len()), child);
                }
            }
            Mutation::Remove { parent, child } => {
                if let Some((_, w)) = nodes.get_mut(&parent) {
                    w.children.retain(|c| *c != child);
                }
            }
            Mutation::Destroy { id } => {
                nodes.remove(&id);
            }
            Mutation::Present { .. } | Mutation::Close { .. } => {}
        }
    }
    fn set_color_scheme(&self, _: ColorScheme) {}
    fn set_accent_color(&self, _: Option<Color>) {}
    fn run(&self) {}
    fn quit(&self) {}
    fn start_timer(&self, _: u64, _: Box<dyn FnMut() -> bool>) -> TimerToken {
        self.timers.set(self.timers.get() + 1);
        TimerToken(self.timers.get())
    }
    fn stop_timer(&self, _: TimerToken) {}
    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        Arc::new(NoThreads)
    }
    fn appearance(&self) -> Appearance {
        self.appearance
    }
}
