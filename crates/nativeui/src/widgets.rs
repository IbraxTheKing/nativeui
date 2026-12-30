//! Widgets de base.

use std::cell::RefCell;
use std::rc::Rc;

use nativeui_core::{Property, Signal};
use nativeui_platform::{ButtonStyle, Capability, KeyboardHint, KeyboardInput, ReturnKey, Prop, StandardIcon, TextStyle, Tone, UiEvent, WidgetId, WidgetKind};

use crate::widget::{bind, ctx, impl_widget, link};

// ── Label ───────────────────────────────────────────────────────────────

/// Texte (`QLabel`).
#[derive(Clone)]
pub struct Label {
    id: WidgetId,
    text: Rc<RefCell<String>>,
}

impl Label {
    /// Texte simple.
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

    /// Change le texte.
    pub fn set_text(&self, text: impl Into<String>) {
        let t = text.into();
        *self.text.borrow_mut() = t.clone();
        ctx().set(self.id, Prop::Text(t));
    }

    /// Texte affiché.
    pub fn text(&self) -> String {
        self.text.borrow().clone()
    }

    /// Style de la rampe typographique du système.
    pub fn set_text_style(&self, s: TextStyle) {
        ctx().set(self.id, Prop::TextStyle(s));
    }

    /// Couleur, selon le sens du texte.
    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }

    /// Autorise le texte à passer à la ligne.
    pub fn set_word_wrap(&self, v: bool) {
        ctx().set(self.id, Prop::Wrap(v));
    }

    /// Une ligne, coupée par « … » quand la place manque. Le texte ne demande
    /// alors aucune largeur : il prend celle de
    /// `set_fixed_width`, ou la place
    /// restante avec `set_hexpand(true)`. Pour des colonnes alignées quel que
    /// soit leur contenu.
    pub fn set_elided(&self, v: bool) {
        ctx().set(self.id, Prop::Elided(v));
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

    /// La couleur suit une propriété.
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
    /// Paragraphe vide.
    pub fn new() -> Self {
        let id = ctx().create(WidgetKind::RichText);
        Self { id, spans: Rc::new(RefCell::new(Vec::new())) }
    }

    #[cfg(feature = "markdown")]
    /// Paragraphe écrit en Markdown en ligne (`**gras**`, `` `code` ``…).
    pub fn from_markdown(text: &str) -> Self {
        let t = Self::new();
        t.set_markdown(text);
        t
    }

    /// Remplace le contenu.
    pub fn set_spans(&self, spans: Vec<nativeui_platform::TextSpan>) {
        if *self.spans.borrow() == spans {
            return;
        }
        *self.spans.borrow_mut() = spans.clone();
        ctx().set(self.id, Prop::Spans(spans));
    }

    #[cfg(feature = "markdown")]
    /// Remplace le contenu par du Markdown en ligne (gras, italique, code, liens).
    pub fn set_markdown(&self, text: &str) {
        self.set_spans(crate::markdown::inline(text));
    }

    /// Contenu.
    pub fn spans(&self) -> Vec<nativeui_platform::TextSpan> {
        self.spans.borrow().clone()
    }

    /// Texte sans mise en forme.
    pub fn text(&self) -> String {
        nativeui_platform::TextSpan::concat(&self.spans.borrow())
    }

    /// Style de la rampe typographique du système.
    pub fn set_text_style(&self, s: TextStyle) {
        ctx().set(self.id, Prop::TextStyle(s));
    }

    /// Couleur, selon le sens du texte.
    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }

    /// Permet de sélectionner et de copier le texte.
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
    /// Pastille.
    pub fn new(text: &str, tone: Tone) -> Self {
        let id = ctx().create(WidgetKind::Badge);
        let b = Self { id };
        b.set_text(text);
        b.set_tone(tone);
        b
    }
    /// Change le texte.
    pub fn set_text(&self, text: impl Into<String>) {
        ctx().set(self.id, Prop::Text(text.into()));
    }
    /// Change la couleur.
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
    /// Bouton à texte.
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

    /// Bouton à icône ; un texte vide ne laisse que l'icône.
    pub fn with_icon(icon: StandardIcon, text: &str) -> Self {
        let b = Self::new(text);
        b.set_icon(icon);
        b
    }

    /// Clic, ou activation au clavier.
    pub fn clicked(&self) -> &Signal<()> {
        &self.clicked
    }

    /// Change le texte.
    pub fn set_text(&self, text: impl Into<String>) {
        ctx().set(self.id, Prop::Text(text.into()));
    }

    /// Change l'icône.
    pub fn set_icon(&self, icon: StandardIcon) {
        ctx().set(self.id, Prop::Icon(icon));
    }

    /// Change l'apparence.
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

    /// L'état enfoncé suit une propriété.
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
    /// Champ vide.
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

    /// Texte montré quand le champ est vide.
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

    /// Remplace le texte.
    pub fn set_text(&self, t: impl Into<String>) {
        let t = t.into();
        self.text.set(t.clone());
        ctx().set(self.id, Prop::Text(t));
    }

    /// Texte saisi.
    pub fn text(&self) -> String {
        self.text.get()
    }

    /// Liaison dans les deux sens avec une propriété.
    pub fn bind_text(&self, p: &Property<String>) {
        let (g, s) = (self.clone(), self.clone());
        link(self.id, p, move || g.text(), move |v| s.set_text(v), self.text_changed());
    }

    /// Propriété observable du texte saisi (pratique pour filtrer une liste).
    pub fn text_property(&self) -> Property<String> {
        self.text.clone()
    }

    /// Le texte change.
    pub fn text_changed(&self) -> &Signal<String> {
        &self.text_changed
    }

    /// Touche Entrée.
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
    /// Interrupteur et son état de départ.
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

    /// L'interrupteur change d'état.
    pub fn toggled(&self) -> &Signal<bool> {
        &self.toggled
    }

    /// L'interrupteur est-il allumé ?
    pub fn is_checked(&self) -> bool {
        self.checked.get()
    }

    /// Allume ou éteint.
    pub fn set_checked(&self, v: bool) {
        self.checked.set(v);
        ctx().set(self.id, Prop::Checked(v));
    }

    /// Liaison dans les deux sens avec une propriété.
    pub fn bind_checked(&self, p: &Property<bool>) {
        let (g, s) = (self.clone(), self.clone());
        link(self.id, p, move || g.is_checked(), move |v| s.set_checked(v), self.toggled());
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
    /// Barre vide, de 0 à 100 ; voir [`ProgressBar::set_range`].
    pub fn new() -> Self {
        Self { id: ctx().create(WidgetKind::ProgressBar), range: Rc::new(RefCell::new((0.0, 100.0))) }
    }

    /// Change les bornes, pour les valeurs réglées ensuite.
    pub fn set_range(&self, min: f64, max: f64) {
        *self.range.borrow_mut() = (min, max);
    }

    /// Change la valeur.
    pub fn set_value(&self, v: f64) {
        ctx().set(self.id, Prop::Value(normalize(*self.range.borrow(), v)));
    }

    /// Change la couleur.
    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }

    /// La valeur suit une propriété.
    pub fn bind_value(&self, p: &Property<f64>) {
        let range = self.range.clone();
        bind(self.id, p, move |v| Prop::Value(normalize(*range.borrow(), *v)));
    }

    /// La couleur dépend de la valeur.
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
    /// Icône à la taille ordinaire.
    pub fn new(icon: StandardIcon) -> Self {
        let id = ctx().create(WidgetKind::Icon);
        ctx().set(id, Prop::Icon(icon));
        Self { id }
    }

    /// Icône de côté `px`.
    pub fn sized(icon: StandardIcon, px: i32) -> Self {
        let i = Self::new(icon);
        i.set_size(px);
        i
    }

    /// Change l'icône.
    pub fn set_icon(&self, icon: StandardIcon) {
        ctx().set(self.id, Prop::Icon(icon));
    }

    /// Change le côté.
    pub fn set_size(&self, px: i32) {
        ctx().set(self.id, Prop::IconSize(px));
    }

    /// Change la couleur.
    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }

    /// L'icône suit une propriété.
    pub fn bind<T: Clone + PartialEq + 'static>(&self, p: &Property<T>, f: impl Fn(&T) -> StandardIcon + 'static) {
        bind(self.id, p, move |v| Prop::Icon(f(v)));
    }

    /// La couleur suit une propriété.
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
    /// Trait de séparation.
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
