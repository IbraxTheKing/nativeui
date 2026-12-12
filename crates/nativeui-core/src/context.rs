//! L'arbre de widgets logique et le routage des événements.
//!
//! `Context` est la façade de la couche métier utilisée par l'API publique.
//! Il garantit la cohérence de l'arbre (un parent unique par widget,
//! destruction récursive, libération des liaisons) et traduit chaque
//! opération en [`Mutation`] pour le backend.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use nativeui_platform::{
    Appearance, Backend, Capabilities, Color, ColorScheme, Dispatcher, Mutation, NativeMaterial, Prop, Rect,
    TimerToken, UiEvent, WidgetId, WidgetKind, APP,
};

use crate::material::{Material, MaterialTarget};
use crate::signal::Connection;

pub type EventHandler = Rc<dyn Fn(&UiEvent)>;

struct Node {
    kind: WidgetKind,
    parent: Option<WidgetId>,
    children: Vec<WidgetId>,
    /// Liaisons (Property → widget) libérées à la destruction du widget.
    owned: Vec<Connection>,
}

struct Inner {
    backend: Rc<dyn Backend>,
    caps: Capabilities,
    next_id: Cell<u64>,
    nodes: RefCell<HashMap<WidgetId, Node>>,
    handlers: RefCell<HashMap<WidgetId, EventHandler>>,
    /// Gestionnaires supplémentaires (menu contextuel, clic ajoutés à un widget).
    extra_handlers: RefCell<HashMap<WidgetId, Vec<EventHandler>>>,
    app_handlers: RefCell<Vec<EventHandler>>,
    appearance: Cell<Appearance>,
    windows: RefCell<Vec<WidgetId>>,
    quit_on_last_window_closed: Cell<bool>,
    /// Fenêtres dont la fermeture est décidée par la couche métier.
    guarded: RefCell<Vec<WidgetId>>,
}

#[derive(Clone)]
pub struct Context {
    inner: Rc<Inner>,
}

thread_local! {
    static CURRENT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

impl Context {
    /// Crée le contexte et l'installe comme contexte courant du thread UI.
    pub fn install(backend: Rc<dyn Backend>) -> Context {
        let caps = backend.capabilities();
        let appearance = backend.appearance();
        let ctx = Context {
            inner: Rc::new(Inner {
                backend: backend.clone(),
                caps,
                next_id: Cell::new(1),
                nodes: RefCell::new(HashMap::new()),
                handlers: RefCell::new(HashMap::new()),
                extra_handlers: RefCell::new(HashMap::new()),
                app_handlers: RefCell::new(Vec::new()),
                appearance: Cell::new(appearance),
                windows: RefCell::new(Vec::new()),
                quit_on_last_window_closed: Cell::new(true),
                guarded: RefCell::new(Vec::new()),
            }),
        };
        let weak = Rc::downgrade(&ctx.inner);
        backend.set_event_sink(Rc::new(move |ev| {
            if let Some(inner) = weak.upgrade() {
                Context { inner }.dispatch(ev);
            }
        }));
        CURRENT.with(|c| *c.borrow_mut() = Some(ctx.clone()));
        ctx
    }

    /// Contexte courant. Panique si aucune `Application` n'a été créée —
    /// exactement comme Qt sans `QApplication`.
    pub fn current() -> Context {
        Self::try_current()
            .expect("NativeUI : créez une Application avant tout widget (Application::new)")
    }

    pub fn try_current() -> Option<Context> {
        CURRENT.with(|c| c.borrow().clone())
    }

    pub fn uninstall() {
        CURRENT.with(|c| *c.borrow_mut() = None);
    }

    pub fn capabilities(&self) -> &Capabilities {
        &self.inner.caps
    }

    pub fn backend(&self) -> &Rc<dyn Backend> {
        &self.inner.backend
    }

    // ── Arbre ────────────────────────────────────────────────────────────

    pub fn create(&self, kind: WidgetKind) -> WidgetId {
        let id = WidgetId(self.inner.next_id.get());
        self.inner.next_id.set(id.0 + 1);
        self.inner
            .nodes
            .borrow_mut()
            .insert(id, Node { kind, parent: None, children: Vec::new(), owned: Vec::new() });
        if kind == WidgetKind::Window {
            self.inner.windows.borrow_mut().push(id);
        }
        self.inner.backend.apply(Mutation::Create { id, kind });
        id
    }

    pub fn exists(&self, id: WidgetId) -> bool {
        self.inner.nodes.borrow().contains_key(&id)
    }

    pub fn kind(&self, id: WidgetId) -> Option<WidgetKind> {
        self.inner.nodes.borrow().get(&id).map(|n| n.kind)
    }

    pub fn parent(&self, id: WidgetId) -> Option<WidgetId> {
        self.inner.nodes.borrow().get(&id).and_then(|n| n.parent)
    }

    pub fn children(&self, id: WidgetId) -> Vec<WidgetId> {
        self.inner.nodes.borrow().get(&id).map(|n| n.children.clone()).unwrap_or_default()
    }

    pub fn set(&self, id: WidgetId, prop: Prop) {
        if self.exists(id) {
            self.inner.backend.apply(Mutation::Set { id, prop });
        }
    }

    /// Applique un matériau après résolution selon les capacités de l'OS.
    /// Renvoie le matériau natif retenu.
    pub fn set_material(&self, id: WidgetId, material: &Material) -> NativeMaterial {
        let target = if self.kind(id) == Some(WidgetKind::Window) {
            MaterialTarget::Window
        } else {
            MaterialTarget::Surface
        };
        let resolved = material.resolve(&self.inner.caps, target);
        self.set(id, Prop::Material(resolved));
        resolved
    }

    /// Insère `child` dans `parent`. Si `child` avait déjà un parent il en
    /// est d'abord retiré (un widget n'a qu'un parent, comme dans Qt).
    pub fn insert(&self, parent: WidgetId, child: WidgetId, index: usize) {
        if parent == child || !self.exists(parent) || !self.exists(child) {
            return;
        }
        if self.is_ancestor(child, parent) {
            panic!("NativeUI : insertion cyclique ({child:?} est un ancêtre de {parent:?})");
        }
        if let Some(old) = self.parent(child) {
            self.remove(old, child);
        }
        let index = {
            let mut nodes = self.inner.nodes.borrow_mut();
            let p = nodes.get_mut(&parent).unwrap();
            // Conteneurs à enfant unique : on remplace l'enfant existant.
            let single = p.kind.is_single_child();
            let previous = if single { p.children.first().copied() } else { None };
            drop(nodes);
            if let Some(prev) = previous {
                self.remove(parent, prev);
            }
            let mut nodes = self.inner.nodes.borrow_mut();
            let p = nodes.get_mut(&parent).unwrap();
            let index = index.min(p.children.len());
            p.children.insert(index, child);
            nodes.get_mut(&child).unwrap().parent = Some(parent);
            index
        };
        self.inner.backend.apply(Mutation::Insert { parent, child, index });
    }

    pub fn append(&self, parent: WidgetId, child: WidgetId) {
        let n = self.children(parent).len();
        self.insert(parent, child, n);
    }

    /// Détache `child` de `parent` sans le détruire.
    pub fn remove(&self, parent: WidgetId, child: WidgetId) {
        let removed = {
            let mut nodes = self.inner.nodes.borrow_mut();
            let Some(p) = nodes.get_mut(&parent) else { return };
            let before = p.children.len();
            p.children.retain(|c| *c != child);
            let removed = p.children.len() != before;
            if removed {
                if let Some(c) = nodes.get_mut(&child) {
                    c.parent = None;
                }
            }
            removed
        };
        if removed {
            self.inner.backend.apply(Mutation::Remove { parent, child });
        }
    }

    /// Détruit un widget et tout son sous-arbre ; ses liaisons sont
    /// déconnectées et ses gestionnaires d'événements oubliés.
    pub fn destroy(&self, id: WidgetId) {
        if !self.exists(id) {
            return;
        }
        if let Some(p) = self.parent(id) {
            self.remove(p, id);
        }
        self.destroy_subtree(id);
    }

    fn destroy_subtree(&self, id: WidgetId) {
        for c in self.children(id) {
            self.destroy_subtree(c);
        }
        let node = self.inner.nodes.borrow_mut().remove(&id);
        self.inner.handlers.borrow_mut().remove(&id);
        self.inner.extra_handlers.borrow_mut().remove(&id);
        self.inner.windows.borrow_mut().retain(|w| *w != id);
        if let Some(node) = node {
            for c in node.owned {
                c.disconnect();
            }
        }
        self.inner.backend.apply(Mutation::Destroy { id });
    }

    fn is_ancestor(&self, maybe_ancestor: WidgetId, of: WidgetId) -> bool {
        let mut cur = self.parent(of);
        while let Some(p) = cur {
            if p == maybe_ancestor {
                return true;
            }
            cur = self.parent(p);
        }
        false
    }

    /// Lie la durée de vie d'une connexion à celle d'un widget.
    pub fn own(&self, id: WidgetId, connection: Connection) {
        let mut nodes = self.inner.nodes.borrow_mut();
        match nodes.get_mut(&id) {
            Some(n) => n.owned.push(connection),
            None => {
                // Widget déjà détruit : on déconnecte tout de suite.
                drop(nodes);
                connection.disconnect();
            }
        }
    }

    // ── Événements ───────────────────────────────────────────────────────

    pub fn on_event(&self, id: WidgetId, handler: EventHandler) {
        self.inner.handlers.borrow_mut().insert(id, handler);
    }

    /// Ajoute un gestionnaire sans remplacer celui du widget (clic ou menu
    /// contextuel ajoutés à un widget quelconque).
    pub fn add_handler(&self, id: WidgetId, handler: EventHandler) {
        self.inner.extra_handlers.borrow_mut().entry(id).or_default().push(handler);
    }

    /// Événements de l'application (apparence du système).
    pub fn on_app_event(&self, handler: EventHandler) {
        self.inner.app_handlers.borrow_mut().push(handler);
    }

    pub fn dispatch(&self, event: UiEvent) {
        let target = event.target();
        if target == APP {
            if let UiEvent::Appearance(a) = &event {
                self.inner.appearance.set(*a);
            }
            let handlers = self.inner.app_handlers.borrow().clone();
            for h in handlers {
                h(&event);
            }
            return;
        }
        let handler = self.inner.handlers.borrow().get(&target).cloned();
        if let Some(h) = handler {
            h(&event);
        }
        let extra = self.inner.extra_handlers.borrow().get(&target).cloned().unwrap_or_default();
        for h in extra {
            h(&event);
        }
        if let UiEvent::CloseRequested(w) = event {
            match self.kind(w) {
                Some(WidgetKind::Window) => {
                    if !self.inner.guarded.borrow().contains(&w) {
                        self.close_window(w);
                    }
                }
                // Dialogues et popovers sont masqués, pas détruits : leur
                // propriétaire décide (les rouvrir, les détruire).
                Some(k) if k.is_toplevel() => self.inner.backend.apply(Mutation::Close { window: w }),
                _ => {}
            }
        }
    }

    // ── Fenêtres & application ───────────────────────────────────────────

    pub fn present(&self, window: WidgetId) {
        self.inner.backend.apply(Mutation::Present { window });
    }

    /// Avec `true`, une demande de fermeture de `window` par l'utilisateur
    /// ne ferme plus la fenêtre : la couche métier décide (documents non
    /// enregistrés…) et appelle [`Context::close_window`].
    pub fn set_close_guard(&self, window: WidgetId, guarded: bool) {
        let mut g = self.inner.guarded.borrow_mut();
        g.retain(|w| *w != window);
        if guarded {
            g.push(window);
        }
    }

    /// Masque un dialogue ou un popover (sans le détruire).
    pub fn hide(&self, toplevel: WidgetId) {
        if self.exists(toplevel) {
            self.inner.backend.apply(Mutation::Close { window: toplevel });
        }
    }

    pub fn close_window(&self, window: WidgetId) {
        self.inner.guarded.borrow_mut().retain(|w| *w != window);
        if !self.exists(window) {
            return;
        }
        if self.kind(window) != Some(WidgetKind::Window) {
            self.inner.backend.apply(Mutation::Close { window });
            self.destroy(window);
            return;
        }
        self.inner.backend.apply(Mutation::Close { window });
        self.destroy(window);
        if self.inner.quit_on_last_window_closed.get() && self.inner.windows.borrow().is_empty() {
            self.quit();
        }
    }

    /// Fenêtres ouvertes, dans l'ordre de création.
    pub fn windows(&self) -> Vec<WidgetId> {
        self.inner.windows.borrow().clone()
    }

    pub fn set_quit_on_last_window_closed(&self, v: bool) {
        self.inner.quit_on_last_window_closed.set(v);
    }

    pub fn set_color_scheme(&self, scheme: ColorScheme) {
        self.inner.backend.set_color_scheme(scheme);
    }

    pub fn set_accent_color(&self, color: Option<Color>) {
        self.inner.backend.set_accent_color(color);
    }

    pub fn run(&self) {
        self.inner.backend.run();
    }

    pub fn quit(&self) {
        self.inner.backend.quit();
    }

    pub fn start_timer(&self, interval_ms: u64, cb: Box<dyn FnMut() -> bool>) -> TimerToken {
        self.inner.backend.start_timer(interval_ms, cb)
    }

    pub fn stop_timer(&self, token: TimerToken) {
        self.inner.backend.stop_timer(token);
    }

    pub fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        self.inner.backend.dispatcher()
    }

    pub fn grab_to_png(&self, window: WidgetId, path: &Path) -> Result<(), String> {
        self.inner.backend.grab_to_png(window, path)
    }

    // ── Services du système (ajouts) ─────────────────────────────────────

    pub fn appearance(&self) -> Appearance {
        self.inner.appearance.get()
    }

    pub fn bounds(&self, id: WidgetId) -> Option<Rect> {
        self.inner.backend.bounds(id)
    }

    pub fn open_uri(&self, uri: &str) -> Result<(), String> {
        self.inner.backend.open_uri(uri)
    }

    pub fn notify(&self, title: &str, body: &str) {
        self.inner.backend.notify(title, body);
    }

    pub fn locale(&self) -> String {
        self.inner.backend.locale()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{presets, RecordingBackend};
    use crate::Property;
    use nativeui_platform::Orientation;

    fn ctx() -> (Context, Rc<RecordingBackend>) {
        let b = RecordingBackend::new(presets::linux_gtk());
        let c = Context::install(b.clone());
        (c, b)
    }

    #[test]
    fn reparenting_removes_from_old_parent() {
        let (c, b) = ctx();
        let a = c.create(WidgetKind::Box(Orientation::Vertical));
        let z = c.create(WidgetKind::Box(Orientation::Vertical));
        let l = c.create(WidgetKind::Label);
        c.append(a, l);
        b.take_log();
        c.append(z, l);
        assert_eq!(c.children(a), vec![]);
        assert_eq!(c.children(z), vec![l]);
        assert_eq!(
            b.take_log(),
            vec![Mutation::Remove { parent: a, child: l }, Mutation::Insert { parent: z, child: l, index: 0 }]
        );
    }

    #[test]
    fn destroy_is_recursive_and_disconnects_bindings() {
        let (c, b) = ctx();
        let root = c.create(WidgetKind::Box(Orientation::Vertical));
        let card = c.create(WidgetKind::Card);
        let l = c.create(WidgetKind::Label);
        c.append(root, card);
        c.append(card, l);
        let p = Property::new(String::from("a"));
        let cc = c.clone();
        c.own(l, p.changed().connect(move |v| cc.set(l, Prop::Text(v.clone()))));
        assert_eq!(p.changed().slot_count(), 1);
        b.take_log();
        c.destroy(card);
        assert_eq!(p.changed().slot_count(), 0);
        assert!(!c.exists(l) && !c.exists(card));
        assert_eq!(
            b.take_log(),
            vec![
                Mutation::Remove { parent: root, child: card },
                Mutation::Destroy { id: l },
                Mutation::Destroy { id: card },
            ]
        );
    }

    #[test]
    fn events_are_routed_to_handlers() {
        let (c, b) = ctx();
        let btn = c.create(WidgetKind::Button);
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        c.on_event(btn, Rc::new(move |e| {
            if let UiEvent::Clicked(_) = e {
                h.set(h.get() + 1)
            }
        }));
        b.fire(UiEvent::Clicked(btn));
        b.fire(UiEvent::Clicked(WidgetId(999)));
        assert_eq!(hits.get(), 1);
    }

    #[test]
    fn single_child_containers_replace() {
        let (c, _b) = ctx();
        let w = c.create(WidgetKind::Window);
        let a = c.create(WidgetKind::Label);
        let z = c.create(WidgetKind::Label);
        c.append(w, a);
        c.append(w, z);
        assert_eq!(c.children(w), vec![z]);
        assert_eq!(c.parent(a), None);
    }
}
