//! Surface dessinée par l'application (éditeur de code, terminal…) et
//! presse-papiers.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use nativeui_core::Signal;
use nativeui_platform::{
    CanvasAppearance, CanvasFont, CanvasMetrics, CursorShape, DrawOp, Drawing, KeyEvent, PointerEvent, Preedit, Prop, Shortcut, UiEvent, WidgetId, WidgetKind,
};

use crate::widget::{ctx, impl_widget};

/// Surface de dessin focalisable : l'application envoie des opérations de
/// dessin ([`DrawOp`]) et reçoit souris, molette, clavier et texte saisi.
///
/// Le rendu est natif : Pango sous GNOME, DirectWrite (XAML) sous Windows,
/// Core Text sous macOS.
///
/// ```ignore
/// let canvas = Canvas::new();
/// canvas.set_font(CanvasFont { family: FontFamily::Monospace, size: 14.0 });
/// canvas.resized().connect(move |_| redraw());
/// canvas.draw(vec![DrawOp::Rect { x: 0.0, y: 0.0, width: 10.0, height: 10.0, color: Color::hex("#ff0000") }]);
/// ```
#[derive(Clone)]
pub struct Canvas {
    id: WidgetId,
    state: Rc<CanvasState>,
}

#[derive(Default)]
struct CanvasState {
    metrics: Cell<CanvasMetrics>,
    appearance: Cell<CanvasAppearance>,
    appearance_changed: Signal<CanvasAppearance>,
    size: Cell<(f32, f32)>,
    focused: Cell<bool>,
    resized: Signal<(f32, f32)>,
    metrics_changed: Signal<CanvasMetrics>,
    pointer: Signal<PointerEvent>,
    scrolled: Signal<(f32, f32)>,
    key_pressed: Signal<KeyEvent>,
    text_input: Signal<String>,
    preedit: RefCell<Preedit>,
    preedit_changed: Signal<Preedit>,
    focus_changed: Signal<bool>,
    context_menu: Signal<(f32, f32)>,
    popup: crate::system::PopupActions,
    last_ops: RefCell<Option<Arc<Vec<DrawOp>>>>,
    /// Dessin recalculé à chaque changement de taille ([`Canvas::on_draw`]).
    painter: RefCell<Option<Rc<dyn Fn(f64, f64) -> Drawing>>>,
    measure: RefCell<Option<Rc<dyn Fn(f64) -> (f64, f64)>>>,
    measured: Cell<Option<(i32, i32)>>,
}

impl Canvas {
    /// Surface vide.
    pub fn new() -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Canvas);
        let state = Rc::new(CanvasState::default());
        let s = state.clone();
        c.on_event(
            id,
            Rc::new(move |e| match e {
                UiEvent::CanvasResized(_, w, h) => {
                    if s.size.get() != (*w, *h) {
                        s.size.set((*w, *h));
                        Canvas::measure(id, &s);
                        s.resized.emit(&(*w, *h));
                        Canvas::repaint(id, &s);
                    }
                }
                UiEvent::CanvasMetrics(_, m) => {
                    if s.metrics.get() != *m {
                        s.metrics.set(*m);
                        s.metrics_changed.emit(m);
                    }
                }
                UiEvent::CanvasAppearance(_, a) => {
                    if s.appearance.get() != *a {
                        s.appearance.set(*a);
                        s.appearance_changed.emit(a);
                    }
                }
                UiEvent::Pointer(_, p) => s.pointer.emit(p),
                UiEvent::Scroll(_, dx, dy) => s.scrolled.emit(&(*dx, *dy)),
                UiEvent::KeyPressed(_, k) => s.key_pressed.emit(k),
                UiEvent::TextInput(_, t) => s.text_input.emit(t),
                UiEvent::TextPreedit(_, p) => {
                    if *s.preedit.borrow() != *p {
                        *s.preedit.borrow_mut() = p.clone();
                        s.preedit_changed.emit(p);
                    }
                }
                UiEvent::FocusChanged(_, f) => {
                    s.focused.set(*f);
                    s.focus_changed.emit(f);
                }
                UiEvent::ContextMenuRequested { x, y, .. } => s.context_menu.emit(&(*x, *y)),
                UiEvent::ActionTriggered(_, aid) => {
                    s.popup.trigger(aid);
                }
                _ => {}
            }),
        );
        Self { id, state }
    }

    /// Clic droit (ou touche Menu) : point visé ; répondre par
    /// [`Canvas::popup_menu`].
    fn measure(id: WidgetId, s: &CanvasState) {
        let f = s.measure.borrow().clone();
        if let Some(f) = f {
            let (w, h) = f(s.size.get().0 as f64);
            let need = (w.ceil().max(0.0) as i32, h.ceil().max(0.0) as i32);
            if s.measured.replace(Some(need)) != Some(need) {
                ctx().set(id, Prop::MinSize { width: need.0, height: need.1 });
            }
        }
    }

    fn repaint(id: WidgetId, s: &CanvasState) {
        let painter = s.painter.borrow().clone();
        if let Some(p) = painter {
            let (w, h) = s.size.get();
            if w > 0.0 && h > 0.0 {
                let ops = Arc::new(p(w as f64, h as f64).into_ops());
                *s.last_ops.borrow_mut() = Some(ops.clone());
                ctx().set(id, Prop::DrawOps(ops));
            }
        }
    }

    /// Dessin vectoriel décrit par `paint(largeur, hauteur)`, recalculé quand
    /// la taille change et à chaque [`Canvas::update`] (graphiques, cadrans).
    pub fn on_draw(&self, paint: impl Fn(f64, f64) -> Drawing + 'static) {
        *self.state.painter.borrow_mut() = Some(Rc::new(paint));
        self.update();
    }

    /// Mesure le contenu : `measure(largeur actuelle)` rend la largeur et la
    /// hauteur dont il a besoin, en pixels logiques. La disposition ne donne
    /// jamais moins. Rappelée quand la taille change et par
    /// [`Canvas::update_measure`] : la hauteur peut donc suivre la largeur
    /// (texte à la ligne, vignettes). La largeur rendue ne doit pas dépendre
    /// de celle reçue. Remplace `set_minimum_size`.
    pub fn on_measure(&self, measure: impl Fn(f64) -> (f64, f64) + 'static) {
        *self.state.measure.borrow_mut() = Some(Rc::new(measure));
        self.state.measured.set(None);
        self.update_measure();
    }

    /// Le contenu a changé de taille : le mesurer à nouveau.
    pub fn update_measure(&self) {
        Canvas::measure(self.id, &self.state);
    }

    /// Redessine avec la fonction de [`Canvas::on_draw`].
    pub fn update(&self) {
        Canvas::repaint(self.id, &self.state);
    }

    /// Remplace le dessin par un dessin vectoriel fixe.
    pub fn set_drawing(&self, d: Drawing) {
        self.draw(d.into_ops());
    }

    /// Clic droit ou touche Menu, au point donné.
    pub fn context_menu_requested(&self) -> &Signal<(f32, f32)> {
        &self.state.context_menu
    }

    /// Ouvre un menu contextuel natif au point `(x, y)`.
    pub fn popup_menu(&self, menu: &crate::Menu, x: f32, y: f32) {
        self.state.popup.popup(self.id, menu, x, y);
    }

    /// Police du texte (une seule par canvas). Les dimensions mesurées
    /// arrivent par [`Canvas::metrics_changed`].
    pub fn set_font(&self, font: CanvasFont) {
        ctx().set(self.id, Prop::CanvasFont(font));
    }

    /// Dernières dimensions connues de la police (zéro tant qu'inconnues).
    pub fn metrics(&self) -> CanvasMetrics {
        self.state.metrics.get()
    }

    /// Thème et accent du système.
    pub fn appearance(&self) -> CanvasAppearance {
        self.state.appearance.get()
    }

    /// Le thème ou l'accent du système change.
    pub fn appearance_changed(&self) -> &Signal<CanvasAppearance> {
        &self.state.appearance_changed
    }

    /// Dernière taille connue, en pixels logiques.
    pub fn size(&self) -> (f32, f32) {
        self.state.size.get()
    }

    /// La surface a-t-elle le focus ?
    pub fn has_focus(&self) -> bool {
        self.state.focused.get()
    }

    /// Remplace le contenu dessiné. Une liste identique à la précédente
    /// n'est pas renvoyée au backend.
    pub fn draw(&self, ops: Vec<DrawOp>) {
        let ops = Arc::new(ops);
        {
            let mut last = self.state.last_ops.borrow_mut();
            if last.as_deref() == Some(&*ops) {
                return;
            }
            *last = Some(ops.clone());
        }
        ctx().set(self.id, Prop::DrawOps(ops));
    }

    /// Dernière liste envoyée (tests, captures).
    pub fn ops(&self) -> Arc<Vec<DrawOp>> {
        self.state.last_ops.borrow().clone().unwrap_or_default()
    }

    /// Forme du pointeur au-dessus de la surface.
    pub fn set_cursor(&self, shape: CursorShape) {
        ctx().set(self.id, Prop::Cursor(shape));
    }

    /// Raccourcis avec Ctrl/⌘ ou Alt gardés par le canvas quand il a le focus
    /// (`"Primary+Z"`, `"Primary+Left"`…) ; les autres vont aux menus.
    ///
    /// Panique si un raccourci est mal écrit (erreur de programmation).
    pub fn capture_shortcuts(&self, shortcuts: &[&str]) {
        let list = shortcuts
            .iter()
            .map(|s| Shortcut::parse(s).unwrap_or_else(|| panic!("raccourci invalide : {s:?}")))
            .collect();
        ctx().set(self.id, Prop::CapturedShortcuts(list));
    }

    /// Position du curseur de texte (fenêtre de la méthode de saisie).
    pub fn set_caret_rect(&self, x: f32, y: f32, width: f32, height: f32) {
        ctx().set(self.id, Prop::CaretRect(x, y, width, height));
    }

    /// Donne le focus clavier au canvas.
    pub fn set_focus(&self) {
        ctx().set(self.id, Prop::Focus);
    }

    /// Nouvelle taille, en pixels logiques.
    pub fn resized(&self) -> &Signal<(f32, f32)> {
        &self.state.resized
    }
    /// Les dimensions de la police changent.
    pub fn metrics_changed(&self) -> &Signal<CanvasMetrics> {
        &self.state.metrics_changed
    }
    /// Événements de la souris.
    pub fn pointer(&self) -> &Signal<PointerEvent> {
        &self.state.pointer
    }
    /// Défilement (`dx`, `dy`) en pixels logiques.
    pub fn scrolled(&self) -> &Signal<(f32, f32)> {
        &self.state.scrolled
    }
    /// Touche qui ne produit pas de texte, ou raccourci retenu.
    pub fn key_pressed(&self) -> &Signal<KeyEvent> {
        &self.state.key_pressed
    }
    /// Texte saisi (déjà composé par la méthode de saisie).
    pub fn text_input(&self) -> &Signal<String> {
        &self.state.text_input
    }

    /// Composition IME en cours, à dessiner au curseur (soulignée) tant
    /// qu'elle n'est pas validée par [`Canvas::text_input`]. Émise avec une
    /// composition vide à la fin. Sur les backends où `CanvasIme` est
    /// partielle, seul le texte final arrive (jamais émis).
    pub fn preedit_changed(&self) -> &Signal<Preedit> {
        &self.state.preedit_changed
    }

    /// Composition IME courante (vide hors composition).
    pub fn preedit(&self) -> Preedit {
        self.state.preedit.borrow().clone()
    }
    /// La surface gagne ou perd le focus.
    pub fn focus_changed(&self) -> &Signal<bool> {
        &self.state.focus_changed
    }
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

impl_widget!(Canvas);

/// Presse-papiers du système (texte).
pub mod clipboard {
    use nativeui_platform::PlatformResult;

    use crate::widget::ctx;

    /// Copie un texte.
    pub fn set_text(text: &str) -> PlatformResult<()> {
        ctx().backend().set_clipboard_text(text)
    }

    /// Lit le texte ; `callback` peut être appelé plus tard (lecture
    /// asynchrone sous GNOME et Windows), jamais si la fonction renvoie `Err`.
    pub fn request_text(callback: impl FnOnce(Option<String>) + 'static) -> PlatformResult<()> {
        ctx().backend().request_clipboard_text(Box::new(callback))
    }
}
