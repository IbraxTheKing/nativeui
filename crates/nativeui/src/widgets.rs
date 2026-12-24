//! Widgets de base.

use std::cell::RefCell;
use std::rc::Rc;

use nativeui_core::{Property, Signal};
use nativeui_platform::{ButtonStyle, Capability, KeyboardHint, KeyboardInput, ReturnKey, Prop, StandardIcon, TextStyle, Tone, UiEvent, WidgetId, WidgetKind};

use crate::widget::{bind, ctx, impl_widget};

// ── Label ───────────────────────────────────────────────────────────────

/// Texte (`QLabel`).
#[derive(Clone)]
pub struct Label {
    id: WidgetId,
    text: Rc<RefCell<String>>,
}

impl Label {
    pub fn new(text: &str) -> Self {
        let id = ctx().create(WidgetKind::Label);
        let l = Self { id, text: Rc::new(RefCell::new(String::new())) };
        l.set_text(text);
        l
    }

    /// Raccourci : libellé avec style typographique.
    pub fn styled(text: &str, style: TextStyle) -> Self {
        let l = Self::new(text);
        l.set_text_style(style);
        l
    }

    pub fn set_text(&self, text: impl Into<String>) {
        let t = text.into();
        *self.text.borrow_mut() = t.clone();
        ctx().set(self.id, Prop::Text(t));
    }

    pub fn text(&self) -> String {
        self.text.borrow().clone()
    }

    pub fn set_text_style(&self, s: TextStyle) {
        ctx().set(self.id, Prop::TextStyle(s));
    }

    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }

    pub fn set_word_wrap(&self, v: bool) {
        ctx().set(self.id, Prop::Wrap(v));
    }

    /// Le texte suit la propriété.
    pub fn bind_text(&self, p: &Property<String>) {
        self.bind(p, |s| s.clone());
    }

    /// Le texte suit la propriété via un formateur.
    pub fn bind<T: Clone + PartialEq + 'static>(&self, p: &Property<T>, fmt: impl Fn(&T) -> String + 'static) {
        let cache = self.text.clone();
        bind(self.id, p, move |v| {
            let t = fmt(v);
            *cache.borrow_mut() = t.clone();
            Prop::Text(t)
        });
    }

    pub fn bind_tone<T: Clone + PartialEq + 'static>(&self, p: &Property<T>, f: impl Fn(&T) -> Tone + 'static) {
        bind(self.id, p, move |v| Prop::Tone(f(v)));
    }
}

// ── RichText ────────────────────────────────────────────────────────────

/// Paragraphe de texte riche en lecture seule : gras, italique, code en
/// ligne, liens ; retour à la ligne et sélection (voir aussi
/// [`crate::Markdown`]).
#[derive(Clone)]
pub struct RichText {
    id: WidgetId,
    spans: Rc<RefCell<Vec<nativeui_platform::TextSpan>>>,
}

impl Default for RichText {
    fn default() -> Self {
        Self::new()
    }
}

impl RichText {
    pub fn new() -> Self {
        let id = ctx().create(WidgetKind::RichText);
        Self { id, spans: Rc::new(RefCell::new(Vec::new())) }
    }

    /// Paragraphe écrit en Markdown en ligne (`**gras**`, `` `code` ``…).
    pub fn from_markdown(text: &str) -> Self {
        let t = Self::new();
        t.set_markdown(text);
        t
    }

    pub fn set_spans(&self, spans: Vec<nativeui_platform::TextSpan>) {
        if *self.spans.borrow() == spans {
            return;
        }
        *self.spans.borrow_mut() = spans.clone();
        ctx().set(self.id, Prop::Spans(spans));
    }

    pub fn set_markdown(&self, text: &str) {
        self.set_spans(crate::markdown::inline(text));
    }

    pub fn spans(&self) -> Vec<nativeui_platform::TextSpan> {
        self.spans.borrow().clone()
    }

    /// Texte sans mise en forme.
    pub fn text(&self) -> String {
        nativeui_platform::TextSpan::concat(&self.spans.borrow())
    }

    pub fn set_text_style(&self, s: TextStyle) {
        ctx().set(self.id, Prop::TextStyle(s));
    }

    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }

    pub fn set_selectable(&self, v: bool) {
        ctx().set(self.id, Prop::Selectable(v));
    }
}

impl_widget!(RichText);

// ── Badge ───────────────────────────────────────────────────────────────

/// Pastille d'état colorée.
#[derive(Clone)]
pub struct Badge {
    id: WidgetId,
}

impl Badge {
    pub fn new(text: &str, tone: Tone) -> Self {
        let id = ctx().create(WidgetKind::Badge);
        let b = Self { id };
        b.set_text(text);
        b.set_tone(tone);
        b
    }
    pub fn set_text(&self, text: impl Into<String>) {
        ctx().set(self.id, Prop::Text(text.into()));
    }
    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }
    /// Texte et ton dérivés d'une même propriété (ex. un état de serveur).
    pub fn bind<T: Clone + PartialEq + 'static>(
        &self,
        p: &Property<T>,
        f: impl Fn(&T) -> (String, Tone) + 'static,
    ) {
        let f = Rc::new(f);
        let f2 = f.clone();
        bind(self.id, p, move |v| Prop::Text(f(v).0));
        bind(self.id, p, move |v| Prop::Tone(f2(v).1));
    }
}

// ── PushButton ──────────────────────────────────────────────────────────

/// Bouton (`QPushButton`).
#[derive(Clone)]
pub struct PushButton {
    id: WidgetId,
    clicked: Signal<()>,
}

impl PushButton {
    pub fn new(text: &str) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Button);
        let clicked = Signal::new();
        let s = clicked.clone();
        c.on_event(
            id,
            Rc::new(move |e| {
                if let UiEvent::Clicked(_) = e {
                    s.emit(&())
                }
            }),
        );
        c.set(id, Prop::Text(text.into()));
        Self { id, clicked }
    }

    pub fn with_icon(icon: StandardIcon, text: &str) -> Self {
        let b = Self::new(text);
        b.set_icon(icon);
        b
    }

    pub fn clicked(&self) -> &Signal<()> {
        &self.clicked
    }

    pub fn set_text(&self, text: impl Into<String>) {
        ctx().set(self.id, Prop::Text(text.into()));
    }

    pub fn set_icon(&self, icon: StandardIcon) {
        ctx().set(self.id, Prop::Icon(icon));
    }

    pub fn set_style(&self, s: ButtonStyle) {
        ctx().set(self.id, Prop::ButtonStyle(s));
    }

    /// Bouton petit (barre d'état) : hauteur et marges réduites, texte
    /// plus petit et non gras.
    pub fn set_compact(&self, compact: bool) {
        ctx().set(self.id, Prop::Compact(compact));
    }

    /// État « sélectionné » (navigation latérale, bouton bascule).
    pub fn set_checked(&self, v: bool) {
        ctx().set(self.id, Prop::Checked(v));
    }

    pub fn bind_checked(&self, p: &Property<bool>) {
        bind(self.id, p, |v| Prop::Checked(*v));
    }

    /// Simule un clic (`QAbstractButton::click`).
    pub fn click(&self) {
        self.clicked.emit(&());
    }
}

// ── LineEdit ────────────────────────────────────────────────────────────

/// Champ de saisie (`QLineEdit`).
#[derive(Clone)]
pub struct LineEdit {
    id: WidgetId,
    text: Property<String>,
    text_changed: Signal<String>,
    return_pressed: Signal<()>,
}

impl LineEdit {
    pub fn new() -> Self {
        Self::create(WidgetKind::LineEdit)
    }

    /// Champ de mot de passe (texte masqué, `NSSecureTextField`,
    /// `GtkPasswordEntry`, `PasswordBox`).
    pub fn password() -> Self {
        Self::create(WidgetKind::PasswordField)
    }

    /// Champ de recherche natif (icône loupe, effacement).
    pub fn search() -> Self {
        Self::create(WidgetKind::SearchField)
    }

    fn create(kind: WidgetKind) -> Self {
        let c = ctx();
        let id = c.create(kind);
        let text = Property::new(String::new());
        let text_changed = Signal::new();
        let return_pressed = Signal::new();
        let (t, tc, rp) = (text.clone(), text_changed.clone(), return_pressed.clone());
        c.on_event(
            id,
            Rc::new(move |e| match e {
                UiEvent::TextChanged(_, s) => {
                    t.set(s.clone());
                    tc.emit(s);
                }
                UiEvent::Activated(_) => rp.emit(&()),
                _ => {}
            }),
        );
        Self { id, text, text_changed, return_pressed }
    }

    pub fn set_placeholder_text(&self, t: &str) {
        ctx().set(self.id, Prop::Placeholder(t.into()));
    }

    /// Clavier virtuel proposé pour ce champ et sa touche d'action (qui émet
    /// [`return_pressed`](Self::return_pressed)). Sans effet là où il n'y a
    /// pas de clavier virtuel.
    pub fn set_keyboard(&self, input: KeyboardInput, return_key: ReturnKey) {
        let c = ctx();
        if c.capabilities().supports(Capability::SoftKeyboard) {
            c.set(self.id, Prop::Keyboard(KeyboardHint { input, return_key }));
        }
    }

    pub fn set_text(&self, t: impl Into<String>) {
        let t = t.into();
        self.text.set(t.clone());
        ctx().set(self.id, Prop::Text(t));
    }

    pub fn text(&self) -> String {
        self.text.get()
    }

    /// Propriété observable du texte saisi (pratique pour filtrer une liste).
    pub fn text_property(&self) -> Property<String> {
        self.text.clone()
    }

    pub fn text_changed(&self) -> &Signal<String> {
        &self.text_changed
    }

    pub fn return_pressed(&self) -> &Signal<()> {
        &self.return_pressed
    }
}

impl Default for LineEdit {
    fn default() -> Self {
        Self::new()
    }
}

// ── Switch ──────────────────────────────────────────────────────────────

/// Interrupteur on/off.
#[derive(Clone)]
pub struct Switch {
    id: WidgetId,
    checked: Property<bool>,
    toggled: Signal<bool>,
}

impl Switch {
    pub fn new(checked: bool) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Switch);
        let prop = Property::new(checked);
        let toggled = Signal::new();
        let (p, t) = (prop.clone(), toggled.clone());
        c.on_event(
            id,
            Rc::new(move |e| {
                if let UiEvent::Toggled(_, v) = e {
                    p.set(*v);
                    t.emit(v);
                }
            }),
        );
        c.set(id, Prop::Checked(checked));
        Self { id, checked: prop, toggled }
    }

    pub fn toggled(&self) -> &Signal<bool> {
        &self.toggled
    }

    pub fn is_checked(&self) -> bool {
        self.checked.get()
    }

    pub fn set_checked(&self, v: bool) {
        self.checked.set(v);
        ctx().set(self.id, Prop::Checked(v));
    }

    /// Liaison bidirectionnelle avec une propriété.
    pub fn bind_checked(&self, p: &Property<bool>) {
        bind(self.id, p, |v| Prop::Checked(*v));
        let p = p.clone();
        let conn = self.toggled.connect(move |v| p.set(*v));
        ctx().own(self.id, conn);
    }
}

// ── ProgressBar ─────────────────────────────────────────────────────────

/// Barre de progression (`QProgressBar`), plage par défaut 0–100.
#[derive(Clone)]
pub struct ProgressBar {
    id: WidgetId,
    range: Rc<RefCell<(f64, f64)>>,
}

impl ProgressBar {
    pub fn new() -> Self {
        Self { id: ctx().create(WidgetKind::ProgressBar), range: Rc::new(RefCell::new((0.0, 100.0))) }
    }

    pub fn set_range(&self, min: f64, max: f64) {
        *self.range.borrow_mut() = (min, max);
    }

    pub fn set_value(&self, v: f64) {
        ctx().set(self.id, Prop::Value(normalize(*self.range.borrow(), v)));
    }

    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }

    pub fn bind_value(&self, p: &Property<f64>) {
        let range = self.range.clone();
        bind(self.id, p, move |v| Prop::Value(normalize(*range.borrow(), *v)));
    }

    pub fn bind_tone(&self, p: &Property<f64>, f: impl Fn(f64) -> Tone + 'static) {
        bind(self.id, p, move |v| Prop::Tone(f(*v)));
    }
}

impl Default for ProgressBar {
    fn default() -> Self {
        Self::new()
    }
}

fn normalize((min, max): (f64, f64), v: f64) -> f64 {
    if max <= min {
        0.0
    } else {
        ((v - min) / (max - min)).clamp(0.0, 1.0)
    }
}

// ── Icon ────────────────────────────────────────────────────────────────

/// Icône système (traduite en Adwaita / SF Symbols / Segoe Fluent).
#[derive(Clone)]
pub struct Icon {
    id: WidgetId,
}

impl Icon {
    pub fn new(icon: StandardIcon) -> Self {
        let id = ctx().create(WidgetKind::Icon);
        ctx().set(id, Prop::Icon(icon));
        Self { id }
    }

    pub fn sized(icon: StandardIcon, px: i32) -> Self {
        let i = Self::new(icon);
        i.set_size(px);
        i
    }

    pub fn set_icon(&self, icon: StandardIcon) {
        ctx().set(self.id, Prop::Icon(icon));
    }

    pub fn set_size(&self, px: i32) {
        ctx().set(self.id, Prop::IconSize(px));
    }

    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }

    pub fn bind<T: Clone + PartialEq + 'static>(&self, p: &Property<T>, f: impl Fn(&T) -> StandardIcon + 'static) {
        bind(self.id, p, move |v| Prop::Icon(f(v)));
    }

    pub fn bind_tone<T: Clone + PartialEq + 'static>(&self, p: &Property<T>, f: impl Fn(&T) -> Tone + 'static) {
        bind(self.id, p, move |v| Prop::Tone(f(v)));
    }
}

// ── Separator ───────────────────────────────────────────────────────────

/// Trait de séparation (s'oriente selon son layout parent).
#[derive(Clone)]
pub struct Separator {
    id: WidgetId,
}

impl Separator {
    pub fn new() -> Self {
        Self { id: ctx().create(WidgetKind::Separator) }
    }
}

impl Default for Separator {
    fn default() -> Self {
        Self::new()
    }
}

impl_widget!(Label, Badge, PushButton, LineEdit, Switch, ProgressBar, Icon, Separator);
