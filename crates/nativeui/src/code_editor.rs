//! Éditeur de code : relie le moteur [`nativeui_editor`] à une surface
//! native. Tout ce qui concerne le texte est dans le moteur ; ce fichier ne
//! fait que traduire les événements, le presse-papiers et le dessin.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;

use nativeui_core::Signal;
use nativeui_editor::{
    Annotation, Command, Diagnostic, EditorEngine, EditorTheme, Highlighter, KeyProfile, Position,
};
use nativeui_platform::{
    AccessibleRole, CanvasAppearance, CanvasFont, CursorShape, DrawOp, KeyEvent, Platform,
    PointerPhase, Prop, UiEvent, WidgetId, WidgetKind,
};

use crate::widget::{ctx, impl_widget};

type KeyFilter = Rc<dyn Fn(&KeyEvent) -> bool>;

/// Éditeur de code dessiné : lignes virtualisées, plusieurs curseurs,
/// annulation, coloration, diagnostics, annotations, numéros de ligne et
/// composition IME.
///
/// Le composant est indépendant de [`Canvas`](crate::Canvas), qui reste une
/// surface de dessin générique. Il est le même sur tous les OS ; seules les
/// conventions clavier changent (Ctrl ou ⌘/⌥).
///
/// ```ignore
/// use nativeui::editor::{SimpleHighlighter, EditorOptions};
/// let editor = CodeEditorView::new();
/// editor.set_highlighter(SimpleHighlighter::rust());
/// editor.set_text("fn main() {}\n");
/// editor.text_changed().connect(|_| println!("modifié"));
/// // Le moteur complet, pour le reste :
/// editor.update(|e| e.go_to(Position::new(0, 3)));
/// ```
#[derive(Clone)]
pub struct CodeEditorView {
    id: WidgetId,
    state: Rc<EditorState>,
}

struct EditorState {
    id: WidgetId,
    engine: RefCell<EditorEngine>,
    profile: KeyProfile,
    /// Thème choisi par l'application ; sinon, celui du système.
    custom_theme: Cell<bool>,
    appearance: Cell<CanvasAppearance>,
    last_ops: RefCell<Arc<Vec<DrawOp>>>,
    last_caret: Cell<(f64, f64, f64, f64)>,
    /// Un dessin est déjà prévu pour finir la coloration.
    repaint_pending: Cell<bool>,
    key_filter: RefCell<Option<KeyFilter>>,
    text_changed: Signal<()>,
    selection_changed: Signal<()>,
    modified_changed: Signal<bool>,
    focus_changed: Signal<bool>,
    find_requested: Signal<()>,
    context_menu: Signal<(f32, f32)>,
    popup: crate::system::PopupActions,
}

impl EditorState {
    /// Modifie le moteur, redessine, puis prévient l'application : les
    /// signaux partent une fois le moteur libéré, un abonné peut l'utiliser.
    fn update<R>(self: &Rc<Self>, f: impl FnOnce(&mut EditorEngine) -> R) -> R {
        let mut e = self.engine.borrow_mut();
        let (revision, modified) = (e.revision(), e.is_modified());
        let selections = e.selections().to_vec();
        let out = f(&mut e);
        let text = e.revision() != revision;
        let selection = e.selections() != selections;
        let now_modified = e.is_modified();
        drop(e);
        self.repaint();
        if text {
            self.text_changed.emit(&());
        }
        if selection {
            self.selection_changed.emit(&());
        }
        if now_modified != modified {
            self.modified_changed.emit(&now_modified);
        }
        out
    }

    fn repaint(self: &Rc<Self>) {
        let (frame, caret) = {
            let mut e = self.engine.borrow_mut();
            (e.render(), e.caret_rect())
        };
        if **self.last_ops.borrow() != frame.ops {
            let ops = Arc::new(frame.ops);
            *self.last_ops.borrow_mut() = ops.clone();
            ctx().set(self.id, Prop::DrawOps(ops));
        }
        if self.last_caret.replace(caret) != caret {
            let (x, y, w, h) = caret;
            ctx().set(
                self.id,
                Prop::CaretRect(x as f32, y as f32, w as f32, h as f32),
            );
        }
        if frame.pending && !self.repaint_pending.replace(true) {
            let weak = Rc::downgrade(self);
            crate::Timer::single_shot(1, move || {
                if let Some(s) = weak.upgrade() {
                    s.repaint_pending.set(false);
                    s.repaint();
                }
            });
        }
    }

    fn apply_system_theme(&self) {
        if !self.custom_theme.get() {
            let a = self.appearance.get();
            let theme = if a.dark {
                EditorTheme::dark(a.accent)
            } else {
                EditorTheme::light(a.accent)
            };
            self.engine.borrow_mut().set_theme(theme);
        }
    }

    fn key(self: &Rc<Self>, k: &KeyEvent) {
        let filter = self.key_filter.borrow().clone();
        if filter.is_some_and(|f| f(k)) {
            return;
        }
        if let Some(c) = Command::from_key(*k, self.profile) {
            self.execute(c);
        }
    }

    fn execute(self: &Rc<Self>, c: Command) {
        match c {
            Command::Copy => set_clipboard(self.engine.borrow().copy().text()),
            Command::Cut => {
                let copied = self.update(EditorEngine::cut);
                set_clipboard(copied.text());
            }
            Command::Paste => {
                let weak: Weak<Self> = Rc::downgrade(self);
                let r = crate::clipboard::request_text(move |t| {
                    if let (Some(s), Some(t)) = (weak.upgrade(), t) {
                        s.update(|e| e.paste(&t));
                    }
                });
                report(r);
            }
            Command::Find => self.find_requested.emit(&()),
            c => {
                self.update(|e| e.execute(c));
            }
        }
    }
}

fn set_clipboard(text: String) {
    if !text.is_empty() {
        report(crate::clipboard::set_text(&text));
    }
}

/// Un presse-papiers indisponible ne doit ni arrêter l'édition, ni passer
/// inaperçu.
fn report(r: nativeui_platform::PlatformResult<()>) {
    if let Err(e) = r {
        eprintln!("NativeUI : CodeEditorView, presse-papiers : {e}");
    }
}

impl CodeEditorView {
    /// Éditeur vide.
    pub fn new() -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Canvas);
        let profile = if c.capabilities().platform == Platform::MacOS {
            KeyProfile::Mac
        } else {
            KeyProfile::Pc
        };
        let state = Rc::new(EditorState {
            id,
            engine: RefCell::new(EditorEngine::new("")),
            profile,
            custom_theme: Cell::new(false),
            appearance: Cell::default(),
            last_ops: RefCell::default(),
            last_caret: Cell::default(),
            repaint_pending: Cell::new(false),
            key_filter: RefCell::new(None),
            text_changed: Signal::new(),
            selection_changed: Signal::new(),
            modified_changed: Signal::new(),
            focus_changed: Signal::new(),
            find_requested: Signal::new(),
            context_menu: Signal::new(),
            popup: Default::default(),
        });
        // Le gestionnaire garde l'état en vie autant que le widget natif.
        let s = state.clone();
        c.on_event(
            id,
            Rc::new(move |e| match e {
                UiEvent::CanvasResized(_, w, h) => {
                    s.update(|e| e.set_viewport(*w as f64, *h as f64))
                }
                UiEvent::CanvasMetrics(_, m) => s.update(|e| e.set_metrics(*m)),
                UiEvent::CanvasAppearance(_, a) => {
                    s.appearance.set(*a);
                    s.apply_system_theme();
                    s.repaint();
                }
                UiEvent::Pointer(_, p) => {
                    // Un simple survol ne redessine rien.
                    if p.phase != PointerPhase::Move || s.engine.borrow().is_dragging() {
                        s.update(|e| e.pointer(p));
                    }
                }
                UiEvent::Scroll(_, dx, dy) => s.update(|e| e.scroll_by(*dx as f64, *dy as f64)),
                UiEvent::KeyPressed(_, k) => s.key(k),
                UiEvent::TextInput(_, t) => s.update(|e| e.insert_text(t)),
                UiEvent::TextPreedit(_, p) => s.update(|e| e.set_preedit(p.clone())),
                UiEvent::FocusChanged(_, f) => {
                    s.update(|e| e.set_focused(*f));
                    s.focus_changed.emit(f);
                }
                UiEvent::ContextMenuRequested { x, y, .. } => s.context_menu.emit(&(*x, *y)),
                UiEvent::ActionTriggered(_, aid) => {
                    s.popup.trigger(aid);
                }
                _ => {}
            }),
        );
        c.set(id, Prop::CanvasFont(CanvasFont::default()));
        c.set(id, Prop::Cursor(CursorShape::Text));
        c.set(
            id,
            Prop::CapturedShortcuts(Command::captured_shortcuts(profile)),
        );
        c.set(id, Prop::AccessibleRole(AccessibleRole::Document));
        Self { id, state }
    }

    // ── Document ───────────────────────────────────────────────

    /// Texte complet, avec ses fins de ligne d'origine.
    pub fn text(&self) -> String {
        self.state.engine.borrow().text()
    }

    /// Ouvre un nouveau document : l'historique repart de zéro. Pour une
    /// modification annulable, passer par [`CodeEditorView::update`] et
    /// `EditorEngine::replace`.
    pub fn set_text(&self, text: &str) {
        self.state.update(|e| e.set_text(text));
    }

    /// Le document a-t-il changé depuis [`CodeEditorView::mark_saved`] ?
    pub fn is_modified(&self) -> bool {
        self.state.engine.borrow().is_modified()
    }

    /// À appeler une fois le document enregistré.
    pub fn mark_saved(&self) {
        self.state.update(EditorEngine::mark_saved);
    }

    /// Lit le moteur (sélections, position d'un point…).
    pub fn with<R>(&self, f: impl FnOnce(&EditorEngine) -> R) -> R {
        f(&self.state.engine.borrow())
    }

    /// Modifie le moteur, puis redessine et émet les signaux concernés.
    /// `f` ne doit pas rappeler cette vue : le moteur lui est réservé.
    pub fn update<R>(&self, f: impl FnOnce(&mut EditorEngine) -> R) -> R {
        self.state.update(f)
    }

    /// Exécute une commande, presse-papiers compris (menus, boutons).
    pub fn execute(&self, command: Command) {
        self.state.execute(command);
    }

    /// Place le curseur et centre la ligne.
    pub fn go_to(&self, line: usize, column: usize) {
        self.update(|e| e.go_to(Position::new(line, column)));
    }

    // ── Présentation ───────────────────────────────────────────

    /// Police du texte.
    pub fn set_font(&self, font: CanvasFont) {
        ctx().set(self.id, Prop::CanvasFont(font));
    }

    /// Thème fixe. Sans lui, l'éditeur suit le thème et l'accent du système.
    pub fn set_theme(&self, theme: EditorTheme) {
        self.state.custom_theme.set(true);
        self.update(|e| e.set_theme(theme));
    }

    /// Revient au thème du système.
    pub fn use_system_theme(&self) {
        self.state.custom_theme.set(false);
        self.state.apply_system_theme();
        self.state.repaint();
    }

    /// Coloration du langage.
    pub fn set_highlighter(&self, h: impl Highlighter + 'static) {
        self.update(|e| e.set_highlighter(Some(Box::new(h))));
    }

    /// Interdit les modifications ; la sélection et la copie restent possibles.
    pub fn set_read_only(&self, read_only: bool) {
        self.update(|e| {
            let options = nativeui_editor::EditorOptions {
                read_only,
                ..e.options().clone()
            };
            e.set_options(options);
        });
    }

    /// Coupe à l'écran les lignes plus larges que la vue. Désactivé par
    /// défaut.
    pub fn set_soft_wrap(&self, soft_wrap: bool) {
        self.update(|e| {
            let options = nativeui_editor::EditorOptions {
                soft_wrap,
                ..e.options().clone()
            };
            e.set_options(options);
        });
    }

    /// Problèmes à souligner.
    pub fn set_diagnostics(&self, list: Vec<Diagnostic>) {
        self.update(|e| e.set_diagnostics(list));
    }

    /// Textes affichés en fin de ligne.
    pub fn set_annotations(&self, list: Vec<Annotation>) {
        self.update(|e| e.set_annotations(list));
    }

    // ── Interaction ────────────────────────────────────────────

    /// Donne le focus à l'éditeur.
    pub fn set_focus(&self) {
        ctx().set(self.id, Prop::Focus);
    }

    /// Voit chaque touche avant l'éditeur ; renvoyer vrai pour la garder
    /// (liste de complétion ouverte, mode de saisie particulier…).
    pub fn set_key_filter(&self, f: impl Fn(&KeyEvent) -> bool + 'static) {
        *self.state.key_filter.borrow_mut() = Some(Rc::new(f));
    }

    /// Le texte a changé.
    pub fn text_changed(&self) -> &Signal<()> {
        &self.state.text_changed
    }

    /// Un curseur ou une sélection a bougé.
    pub fn selection_changed(&self) -> &Signal<()> {
        &self.state.selection_changed
    }

    /// Le document devient modifié, ou revient à sa version enregistrée.
    pub fn modified_changed(&self) -> &Signal<bool> {
        &self.state.modified_changed
    }

    /// L'éditeur gagne ou perd le focus.
    pub fn focus_changed(&self) -> &Signal<bool> {
        &self.state.focus_changed
    }

    /// Ctrl+F ou ⌘F : à l'application d'ouvrir son champ de recherche, puis
    /// d'appeler `EditorEngine::set_search`, `find_from_caret`, `find_next`…
    pub fn find_requested(&self) -> &Signal<()> {
        &self.state.find_requested
    }

    /// Clic droit ou touche Menu, au point donné ; répondre par
    /// [`CodeEditorView::popup_menu`].
    pub fn context_menu_requested(&self) -> &Signal<(f32, f32)> {
        &self.state.context_menu
    }

    /// Ouvre un menu au point donné.
    pub fn popup_menu(&self, menu: &crate::Menu, x: f32, y: f32) {
        self.state.popup.popup(self.id, menu, x, y);
    }
}

impl Default for CodeEditorView {
    fn default() -> Self {
        Self::new()
    }
}

impl_widget!(CodeEditorView);
