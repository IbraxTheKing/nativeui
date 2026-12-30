//! L'arbre de widgets logique et le routage des événements.
//!
//! `Context` est la façade de la couche métier utilisée par l'API publique.
//! Il garantit la cohérence de l'arbre (un parent unique par widget,
//! destruction récursive, libération des liaisons) et traduit chaque
//! opération en [`Mutation`] pour le backend.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::mem::Discriminant;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use nativeui_platform::{
    Appearance, Backend, Capabilities, Capability, Color, ColorScheme, Dispatcher, LifecycleEvent, Mutation, NativeMaterial, PlatformError, PlatformResult, Politeness, Prop, Rect,
    TimerToken, UiEvent, WidgetId, WidgetKind, APP,
};

use crate::material::{Material, MaterialTarget};
use crate::signal::Connection;
use crate::style::{self, InlineStyle, StyleError, StyleSheet, StyleTree, StyleValue};

/// Abonné aux événements d'un widget.
pub type EventHandler = Rc<dyn Fn(&UiEvent)>;

/// Abonné au focus d'un widget et de son contenu.
pub type FocusHandler = Rc<dyn Fn(bool)>;

struct Node {
    kind: WidgetKind,
    parent: Option<WidgetId>,
    children: Vec<WidgetId>,
    /// Liaisons (Property → widget) libérées à la destruction du widget.
    owned: Vec<Connection>,
    style: NodeStyle,
    /// Région vivante : chaque nouveau texte est annoncé
    /// ([`Context::set_live_region`]).
    live: Option<Politeness>,
}

/// État de style d'un widget (voir `style/`).
#[derive(Default)]
struct NodeStyle {
    /// Nom (`#nom` dans les sélecteurs, `id` dans les vues).
    name: Option<String>,
    classes: Vec<String>,
    inline: Option<Rc<InlineStyle>>,
    /// Propriétés réglées par le code : le style n'y touche plus.
    pinned: Vec<Discriminant<Prop>>,
    /// Propriétés posées par le style au dernier calcul.
    applied: Vec<Prop>,
    /// Propriétés personnalisées `--nom` calculées.
    vars: HashMap<String, Vec<StyleValue>>,
}

/// (widget, propriétés natives, propriétés personnalisées) d'un recalcul.
type StyleUpdate = (WidgetId, Vec<Prop>, HashMap<String, Vec<StyleValue>>);

struct Tree<'a>(&'a HashMap<WidgetId, Node>);

impl StyleTree for Tree<'_> {
    fn kind(&self, id: u64) -> Option<WidgetKind> {
        self.0.get(&WidgetId(id)).map(|n| n.kind)
    }
    fn name(&self, id: u64) -> Option<&str> {
        self.0.get(&WidgetId(id)).and_then(|n| n.style.name.as_deref())
    }
    fn has_class(&self, id: u64, class: &str) -> bool {
        self.0.get(&WidgetId(id)).is_some_and(|n| n.style.classes.iter().any(|c| c == class))
    }
    fn parent(&self, id: u64) -> Option<u64> {
        self.0.get(&WidgetId(id)).and_then(|n| n.parent).map(|p| p.0)
    }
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
    /// Couches de style, dans l'ordre de la cascade : (nom, feuille).
    sheets: RefCell<Vec<(String, Rc<StyleSheet>)>>,
    /// Un style (feuille, style en ligne, nom ou classe) a été posé : sinon
    /// le moteur de style ne coûte rien.
    styling: Cell<bool>,
    style_listeners: RefCell<Vec<Rc<dyn Fn()>>>,
    /// Erreurs de valeur déjà signalées (une fois chacune).
    style_reported: RefCell<HashSet<String>>,
    /// Par fenêtre : du widget qui a le focus clavier jusqu'à la fenêtre.
    focus: RefCell<HashMap<WidgetId, Vec<WidgetId>>>,
    focus_handlers: RefCell<HashMap<WidgetId, Vec<FocusHandler>>>,
}

/// Arbre de widgets, styles, abonnés et backend de l'application. Se clone sans copier l'arbre ; ne quitte pas le thread de l'interface.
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
                sheets: RefCell::new(Vec::new()),
                styling: Cell::new(false),
                style_listeners: RefCell::new(Vec::new()),
                style_reported: RefCell::new(HashSet::new()),
                focus: RefCell::default(),
                focus_handlers: RefCell::default(),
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

    /// Contexte en service, `None` avant la création de l'application.
    pub fn try_current() -> Option<Context> {
        CURRENT.with(|c| c.borrow().clone())
    }

    /// Oublie le contexte en service (tests).
    pub fn uninstall() {
        CURRENT.with(|c| *c.borrow_mut() = None);
    }

    /// Ce que fournit le backend.
    pub fn capabilities(&self) -> &Capabilities {
        &self.inner.caps
    }

    /// Backend en service.
    pub fn backend(&self) -> &Rc<dyn Backend> {
        &self.inner.backend
    }

    // ── Arbre ────────────────────────────────────────────────────────────

    /// Crée un widget, sans parent.
    pub fn create(&self, kind: WidgetKind) -> WidgetId {
        let id = WidgetId(self.inner.next_id.get());
        self.inner.next_id.set(id.0 + 1);
        self.inner
            .nodes
            .borrow_mut()
            .insert(id, Node { kind, parent: None, children: Vec::new(), owned: Vec::new(), style: NodeStyle::default(), live: None });
        if kind == WidgetKind::Window {
            self.inner.windows.borrow_mut().push(id);
        }
        self.inner.backend.apply(Mutation::Create { id, kind });
        self.restyle(id);
        id
    }

    /// Le widget existe-t-il encore ?
    pub fn exists(&self, id: WidgetId) -> bool {
        self.inner.nodes.borrow().contains_key(&id)
    }

    /// Type du widget.
    pub fn kind(&self, id: WidgetId) -> Option<WidgetKind> {
        self.inner.nodes.borrow().get(&id).map(|n| n.kind)
    }

    /// Parent du widget.
    pub fn parent(&self, id: WidgetId) -> Option<WidgetId> {
        self.inner.nodes.borrow().get(&id).and_then(|n| n.parent)
    }

    /// Enfants, dans l'ordre.
    pub fn children(&self, id: WidgetId) -> Vec<WidgetId> {
        self.inner.nodes.borrow().get(&id).map(|n| n.children.clone()).unwrap_or_default()
    }

    /// Règle une propriété native. Réglée ainsi (par le code), elle n'est
    /// plus touchée par les feuilles de style.
    pub fn set(&self, id: WidgetId, prop: Prop) {
        let mut announce = None;
        let exists = {
            let mut nodes = self.inner.nodes.borrow_mut();
            match nodes.get_mut(&id) {
                Some(n) => {
                    if !matches!(prop, Prop::DrawOps(_) | Prop::Focus | Prop::Focusable(_) | Prop::PopupMenu { .. } | Prop::StyleClass(_)) {
                        let d = std::mem::discriminant(&prop);
                        if !n.style.pinned.contains(&d) {
                            n.style.pinned.push(d);
                        }
                    }
                    if let (Some(p), Prop::Text(t)) = (n.live, &prop) {
                        if !t.is_empty() {
                            announce = Some((t.clone(), p));
                        }
                    }
                    true
                }
                None => false,
            }
        };
        if exists {
            self.inner.backend.apply(Mutation::Set { id, prop });
        }
        if let Some((text, p)) = announce {
            if let Err(e) = self.announce(Some(id), &text, p) {
                nativeui_platform::report_unsupported_capability(self.inner.caps.platform, Capability::AccessibilityAnnouncements, match e {
                    PlatformError::Unsupported(_) => "région vivante (Context::set_live_region)",
                    PlatformError::Failed(_) => "région vivante : annonce échouée",
                    _ => "région vivante",
                });
            }
        }
    }

    /// Fait du widget une **région vivante** : chaque `Prop::Text` non vide
    /// qu'il reçoit ensuite est annoncé aux lecteurs d'écran (« aria-live »).
    /// `None` arrête les annonces.
    pub fn set_live_region(&self, id: WidgetId, politeness: Option<Politeness>) {
        if let Some(n) = self.inner.nodes.borrow_mut().get_mut(&id) {
            n.live = politeness;
        }
    }

    /// Annonce `text` aux lecteurs d'écran.
    /// [`Capability::AccessibilityAnnouncements`]
    pub fn announce(&self, source: Option<WidgetId>, text: &str, politeness: Politeness) -> PlatformResult<()> {
        self.inner.backend.announce(source, text, politeness)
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
        self.restyle(child);
    }

    /// Ajoute un enfant à la fin.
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
        // Une connexion libérée plus bas a pu détruire ce widget entre-temps.
        let Some(node) = self.inner.nodes.borrow_mut().remove(&id) else { return };
        let handler = self.inner.handlers.borrow_mut().remove(&id);
        let extra = self.inner.extra_handlers.borrow_mut().remove(&id);
        let focus = self.inner.focus_handlers.borrow_mut().remove(&id);
        self.inner.focus.borrow_mut().remove(&id);
        self.inner.windows.borrow_mut().retain(|w| *w != id);
        self.inner.guarded.borrow_mut().retain(|w| *w != id);
        for c in node.owned {
            c.disconnect();
        }
        self.inner.backend.apply(Mutation::Destroy { id });
        // Hors de tout emprunt : ce que possèdent ces closures peut à son
        // tour toucher à l'arbre.
        drop((handler, extra, focus));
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

    /// Lie la durée de vie d'une connexion à celle d'un widget : elle est
    /// défaite à sa destruction, juste avant celle de l'objet natif, après
    /// celle de ses enfants.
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

    // ── Styles (.nuis) ───────────────────────────────────────────────────

    /// Nom du widget (`#nom` des sélecteurs).
    pub fn set_style_name(&self, id: WidgetId, name: Option<&str>) {
        if let Some(n) = self.inner.nodes.borrow_mut().get_mut(&id) {
            n.style.name = name.map(Into::into);
        } else {
            return;
        }
        self.inner.styling.set(true);
        self.restyle(id);
    }

    /// Nom de style du widget (`#nom`).
    pub fn style_name(&self, id: WidgetId) -> Option<String> {
        self.inner.nodes.borrow().get(&id).and_then(|n| n.style.name.clone())
    }

    /// Ajoute (`on`) ou retire une classe de style (`.classe`).
    pub fn set_style_class(&self, id: WidgetId, class: &str, on: bool) {
        let changed = match self.inner.nodes.borrow_mut().get_mut(&id) {
            Some(n) => {
                let has = n.style.classes.iter().any(|c| c == class);
                if on && !has {
                    n.style.classes.push(class.into());
                } else if !on && has {
                    n.style.classes.retain(|c| c != class);
                }
                has != on
            }
            None => false,
        };
        if changed {
            self.inner.styling.set(true);
            self.restyle(id);
        }
    }

    /// Classes de style du widget (`.classe`).
    pub fn style_classes(&self, id: WidgetId) -> Vec<String> {
        self.inner.nodes.borrow().get(&id).map(|n| n.style.classes.clone()).unwrap_or_default()
    }

    /// Style en ligne du widget (après toutes les feuilles).
    pub fn set_inline_style(&self, id: WidgetId, style: Option<InlineStyle>) {
        if let Some(n) = self.inner.nodes.borrow_mut().get_mut(&id) {
            n.style.inline = style.map(Rc::new);
        } else {
            return;
        }
        self.inner.styling.set(true);
        self.restyle(id);
    }

    /// Rend au style les propriétés réglées jusqu'ici par le code (après la
    /// construction d'un widget par une vue, dont les valeurs par défaut ne
    /// doivent pas masquer la feuille de style).
    pub fn unpin(&self, id: WidgetId) {
        if let Some(n) = self.inner.nodes.borrow_mut().get_mut(&id) {
            n.style.pinned.clear();
        }
        self.restyle(id);
    }

    /// Ajoute ou remplace la couche de style `layer` (les couches
    /// s'appliquent dans l'ordre où elles ont été ajoutées).
    pub fn set_style_sheet(&self, layer: &str, sheet: StyleSheet) {
        {
            let mut sheets = self.inner.sheets.borrow_mut();
            match sheets.iter_mut().find(|(l, _)| l == layer) {
                Some(slot) => slot.1 = Rc::new(sheet),
                None => {
                    // Le thème de l'utilisateur garde le dernier mot.
                    let themed = sheets.last().is_some_and(|(l, _)| l == style::THEME_LAYER);
                    let at = sheets.len() - usize::from(themed);
                    sheets.insert(at, (layer.into(), Rc::new(sheet)));
                }
            }
        }
        self.inner.styling.set(true);
        self.inner.style_reported.borrow_mut().clear();
        self.restyle_all();
    }

    /// Retire une feuille de style.
    pub fn remove_style_sheet(&self, layer: &str) {
        self.inner.sheets.borrow_mut().retain(|(l, _)| l != layer);
        self.restyle_all();
    }

    /// Noms des feuilles de style, dans l'ordre de la cascade.
    pub fn style_layers(&self) -> Vec<String> {
        self.inner.sheets.borrow().iter().map(|(l, _)| l.clone()).collect()
    }

    /// Charge un fichier `.nuis` dans la couche `layer` et le recharge à
    /// chaque modification (vérifiée toutes les `interval_ms`). Une feuille
    /// en erreur est signalée sur la sortie d'erreur et l'ancienne reste.
    pub fn watch_style_sheet(&self, layer: &str, path: impl Into<PathBuf>, interval_ms: u64) -> Result<(), StyleError> {
        let path = path.into();
        let mut sheet = StyleSheet::load(&path)?;
        // Chaque surveillance a son numéro : elle s'arrête avec sa feuille.
        let watch = style::next_watch();
        sheet.watch = Some(watch);
        self.set_style_sheet(layer, sheet);
        let stamp = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let mut last = stamp(&path);
        let weak = Rc::downgrade(&self.inner);
        let layer = layer.to_string();
        self.start_timer(
            interval_ms,
            Box::new(move || {
                let Some(inner) = weak.upgrade() else { return false };
                // Une autre feuille a pris la couche, ou elle a été retirée.
                if !inner.sheets.borrow().iter().any(|(l, s)| *l == layer && s.watch == Some(watch)) {
                    return false;
                }
                let now = stamp(&path);
                if now != last {
                    last = now;
                    match StyleSheet::load(&path) {
                        Ok(mut s) => {
                            s.watch = Some(watch);
                            eprintln!("nuis : {} rechargé", path.display());
                            Context { inner }.set_style_sheet(&layer, s);
                        }
                        Err(e) => eprintln!("nuis : {e}"),
                    }
                }
                true
            }),
        );
        Ok(())
    }

    /// Appelé après chaque recalcul global des styles (feuille rechargée,
    /// thème clair/sombre changé) : pour relire les `--propriétés`.
    pub fn on_style_changed(&self, f: Rc<dyn Fn()>) {
        self.inner.style_listeners.borrow_mut().push(f);
    }

    /// Propriété personnalisée `--nom` du widget ou, à défaut, de son plus
    /// proche ancêtre qui la définit (couleurs d'une vue dessinée…).
    pub fn style_var(&self, id: WidgetId, name: &str) -> Option<Vec<StyleValue>> {
        let nodes = self.inner.nodes.borrow();
        let mut cur = Some(id);
        while let Some(i) = cur {
            let n = nodes.get(&i)?;
            if let Some(v) = n.style.vars.get(name) {
                return Some(v.clone());
            }
            cur = n.parent;
        }
        None
    }

    fn restyle_all(&self) {
        if !self.inner.styling.get() {
            return;
        }
        let roots: Vec<WidgetId> = self.inner.nodes.borrow().iter().filter(|(_, n)| n.parent.is_none()).map(|(id, _)| *id).collect();
        for r in roots {
            self.restyle(r);
        }
        let listeners = self.inner.style_listeners.borrow().clone();
        for l in listeners {
            l();
        }
    }

    /// Recalcule le style d'un widget et de ses descendants et envoie au
    /// backend les propriétés qui changent.
    fn restyle(&self, root: WidgetId) {
        if !self.inner.styling.get() {
            return;
        }
        let env = style::Env { platform: self.inner.caps.platform, appearance: self.inner.appearance.get() };
        let mut updates: Vec<StyleUpdate> = Vec::new();
        let mut errors = Vec::new();
        {
            let nodes = self.inner.nodes.borrow();
            let sheets = self.inner.sheets.borrow();
            let vars = style::variables(&sheets, &env);
            let tree = Tree(&nodes);
            let mut stack = vec![root];
            while let Some(id) = stack.pop() {
                let Some(n) = nodes.get(&id) else { continue };
                stack.extend(n.children.iter().copied());
                let decls = style::cascade(&sheets, n.style.inline.as_deref(), &tree, id.0, &env);
                if decls.is_empty() && n.style.applied.is_empty() && n.style.vars.is_empty() {
                    continue;
                }
                let mut ev = style::Eval::new(&vars, &env);
                let c = style::compute_props(&decls, &mut ev, n.kind, &self.inner.caps);
                for (l, col, m) in c.errors {
                    let file = decls.iter().find(|d| d.line == l && d.col == col).and_then(|_| {
                        sheets.iter().find_map(|(_, s)| s.rules.iter().any(|r| r.decls.iter().any(|d| d.line == l && d.col == col)).then(|| s.file.clone()).flatten())
                    });
                    errors.push(match file {
                        Some(f) => format!("{}:{l}:{col}: {m}", f.display()),
                        None => format!("{l}:{col}: {m}"),
                    });
                }
                updates.push((id, c.props, c.vars));
            }
        }
        for e in errors {
            if self.inner.style_reported.borrow_mut().insert(e.clone()) {
                eprintln!("nuis : {e}");
            }
        }
        for (id, props, vars) in updates {
            let mut send = Vec::new();
            {
                let mut nodes = self.inner.nodes.borrow_mut();
                let Some(n) = nodes.get_mut(&id) else { continue };
                let st = &mut n.style;
                let props: Vec<Prop> = props.into_iter().filter(|p| !st.pinned.contains(&std::mem::discriminant(p))).collect();
                for old in &st.applied {
                    let d = std::mem::discriminant(old);
                    if !props.iter().any(|p| std::mem::discriminant(p) == d) && !st.pinned.contains(&d) {
                        if let Some(reset) = style::neutral(old) {
                            send.push(reset);
                        }
                    }
                }
                for p in &props {
                    if !st.applied.contains(p) {
                        send.push(p.clone());
                    }
                }
                st.applied = props;
                st.vars = vars;
            }
            for prop in send {
                self.inner.backend.apply(Mutation::Set { id, prop });
            }
        }
    }

    // ── Événements ───────────────────────────────────────────────────────

    /// Abonné principal d'un widget ; remplace le précédent.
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

    /// Transmet un événement du backend aux abonnés.
    pub fn dispatch(&self, event: UiEvent) {
        let target = event.target();
        if target == APP {
            if let UiEvent::Appearance(a) = &event {
                let before = self.inner.appearance.replace(*a);
                if before != *a {
                    self.restyle_all();
                }
            }
            let handlers = self.inner.app_handlers.borrow().clone();
            for h in handlers {
                h(&event);
            }
            return;
        }
        if let UiEvent::KeyboardFocus { window, widget } = &event {
            self.focus_moved(*window, *widget);
        }
        let handler = self.inner.handlers.borrow().get(&target).cloned();
        if let Some(h) = handler {
            h(&event);
        }
        let extra = self.inner.extra_handlers.borrow().get(&target).cloned().unwrap_or_default();
        for h in extra {
            // Détruit par un gestionnaire précédent : les suivants se taisent.
            if !self.exists(target) {
                break;
            }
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

    // ── Focus clavier ────────────────────────────────────────────────────

    /// Prévient `handler` quand le focus clavier entre dans le widget ou son
    /// contenu (`true`) et quand il en sort (`false`). Passer d'un enfant à
    /// l'autre ne prévient pas leur parent.
    pub fn on_focus(&self, id: WidgetId, handler: FocusHandler) {
        if self.exists(id) {
            self.inner.focus_handlers.borrow_mut().entry(id).or_default().push(handler);
        }
    }

    /// Widget qui a le focus clavier dans `window`.
    pub fn focused_widget(&self, window: WidgetId) -> Option<WidgetId> {
        self.inner.focus.borrow().get(&window).and_then(|p| p.first().copied()).filter(|id| self.exists(*id))
    }

    /// Le focus clavier de sa fenêtre est-il dans ce widget ?
    pub fn has_focus(&self, id: WidgetId) -> bool {
        self.exists(id) && self.inner.focus.borrow().values().any(|p| p.contains(&id))
    }

    fn focus_moved(&self, window: WidgetId, widget: Option<WidgetId>) {
        if !self.exists(window) {
            return;
        }
        let mut path: Vec<WidgetId> = Vec::new();
        let mut cur = widget.filter(|w| self.exists(*w));
        while let Some(w) = cur {
            path.push(w);
            cur = self.parent(w);
        }
        let old = self.inner.focus.borrow_mut().insert(window, path.clone()).unwrap_or_default();
        let left = old.iter().filter(|w| !path.contains(w)).map(|w| (*w, false));
        let entered = path.iter().rev().filter(|w| !old.contains(w)).map(|w| (*w, true));
        for (w, on) in left.chain(entered).collect::<Vec<_>>() {
            let handlers = self.inner.focus_handlers.borrow().get(&w).cloned().unwrap_or_default();
            for h in handlers {
                // Un gestionnaire précédent a pu détruire le widget.
                if self.exists(w) {
                    h(on);
                }
            }
        }
    }

    // ── Fenêtres & application ───────────────────────────────────────────

    /// Affiche une fenêtre.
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

    /// Ferme une fenêtre.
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

    /// Quitter à la fermeture de la dernière fenêtre ?
    pub fn set_quit_on_last_window_closed(&self, v: bool) {
        self.inner.quit_on_last_window_closed.set(v);
    }

    /// Impose un thème, ou suit celui du système.
    pub fn set_color_scheme(&self, scheme: ColorScheme) {
        self.inner.backend.set_color_scheme(scheme);
    }

    /// Impose une couleur d'accent, ou suit celle du système.
    pub fn set_accent_color(&self, color: Option<Color>) {
        self.inner.backend.set_accent_color(color);
    }

    /// Lance la boucle d'événements et encadre-la par
    /// `LifecycleEvent::ApplicationStarted` (premier tour de boucle) et
    /// `LifecycleEvent::ApplicationClosing` (boucle arrêtée, widgets encore
    /// présents).
    pub fn run(&self) {
        let weak = Rc::downgrade(&self.inner);
        self.inner.backend.start_timer(
            0,
            Box::new(move || {
                if let Some(inner) = weak.upgrade() {
                    Context { inner }.dispatch(UiEvent::Lifecycle(LifecycleEvent::ApplicationStarted));
                }
                false
            }),
        );
        self.inner.backend.run();
        if !self.inner.backend.has_external_loop() {
            self.dispatch(UiEvent::Lifecycle(LifecycleEvent::ApplicationClosing));
        }
    }

    /// Ferme l'application.
    pub fn quit(&self) {
        self.inner.backend.quit();
    }

    /// Démarre un minuteur ; il s'arrête quand la fonction renvoie `false`.
    pub fn start_timer(&self, interval_ms: u64, cb: Box<dyn FnMut() -> bool>) -> TimerToken {
        self.inner.backend.start_timer(interval_ms, cb)
    }

    /// Arrête un minuteur.
    pub fn stop_timer(&self, token: TimerToken) {
        self.inner.backend.stop_timer(token);
    }

    /// Moyen d'exécuter du code sur le thread de l'interface depuis un autre.
    pub fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        self.inner.backend.dispatcher()
    }

    /// Enregistre l'image d'une fenêtre.
    pub fn grab_to_png(&self, window: WidgetId, path: &Path) -> PlatformResult<()> {
        self.inner.backend.grab_to_png(window, path)
    }

    // ── Services du système (ajouts) ─────────────────────────────────────

    /// Thème, accent et réglages d'affichage du système.
    pub fn appearance(&self) -> Appearance {
        self.inner.appearance.get()
    }

    /// Ce que le système expose de ce widget aux lecteurs d'écran, pour les tests
    /// ([`Capability::AccessibilityInspection`](nativeui_platform::Capability::AccessibilityInspection)).
    pub fn accessible_info(&self, id: WidgetId) -> PlatformResult<Option<nativeui_platform::AccessibleInfo>> {
        self.inner.backend.accessible_info(id)
    }

    /// Rectangle du widget dans sa fenêtre.
    /// `Ok(None)` : widget non affiché ; `Err` : le backend ne sait pas
    /// mesurer ses widgets ([`Capability::WidgetBounds`](nativeui_platform::Capability::WidgetBounds)).
    pub fn bounds(&self, id: WidgetId) -> PlatformResult<Option<Rect>> {
        self.inner.backend.bounds(id)
    }

    /// Ouvre une adresse dans l'application prévue par le système.
    pub fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        self.inner.backend.open_uri(uri)
    }

    /// Envoie une notification.
    pub fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        self.inner.backend.notify(title, body)
    }

    /// Langue de l'utilisateur (`fr-FR`).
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
