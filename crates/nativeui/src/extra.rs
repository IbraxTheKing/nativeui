//! Widgets ajoutés : dessin, curseur, champ numérique, case à cocher,
//! date, section repliable, arborescence, disposition fluide,
//! superposition, bandeau, indicateur d'activité, dialogue et popover.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui_core::{Property, Signal};
use nativeui_platform::{
    ButtonRole, ContentButton, Menu, Prop, Tone, TreeItem, UiEvent, WidgetId, WidgetKind,
};

use crate::widget::{ctx, impl_widget, link, set_only_child, Widget};

// ── Slider & NumberField ────────────────────────────────────────────────

macro_rules! value_widget {
    ($name:ident, $kind:expr, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone)]
        pub struct $name {
            id: WidgetId,
            value: Property<f64>,
            changed: Signal<f64>,
        }

        impl $name {
            /// Champ entre `min` et `max`, au pas `step`.
            pub fn new(min: f64, max: f64, step: f64) -> Self {
                let c = ctx();
                let id = c.create($kind);
                let value = Property::new(min);
                let changed = Signal::new();
                let (v, s) = (value.clone(), changed.clone());
                c.on_event(
                    id,
                    Rc::new(move |e| {
                        if let UiEvent::ValueChanged(_, x) = e {
                            v.set(*x);
                            s.emit(x);
                        }
                    }),
                );
                c.set(id, Prop::Range { min, max, step });
                c.set(id, Prop::Value(min));
                Self { id, value, changed }
            }
            /// Change les bornes et le pas.
            pub fn set_range(&self, min: f64, max: f64, step: f64) {
                ctx().set(self.id, Prop::Range { min, max, step });
            }
            /// Change la valeur.
            pub fn set_value(&self, v: f64) {
                self.value.set(v);
                ctx().set(self.id, Prop::Value(v));
            }
            /// Valeur courante.
            pub fn value(&self) -> f64 {
                self.value.get()
            }
            /// Émis quand l'utilisateur change la valeur.
            pub fn value_changed(&self) -> &Signal<f64> {
                &self.changed
            }
            /// Liaison dans les deux sens avec une propriété.
            pub fn bind_value(&self, p: &Property<f64>) {
                let (g, s) = (self.clone(), self.clone());
                link(self.id, p, move || g.value(), move |v| s.set_value(v), self.value_changed());
            }
        }
    };
}

value_widget!(Slider, WidgetKind::Slider, "Curseur (`Slider` WinUI, `GtkScale`, `NSSlider`).");
value_widget!(
    NumberField,
    WidgetKind::NumberField,
    "Champ numérique à flèches (`NumberBox` WinUI, `GtkSpinButton`, `NSTextField` + `NSStepper`)."
);

impl NumberField {
    /// Décimales affichées.
    pub fn set_digits(&self, d: u32) {
        ctx().set(self.id, Prop::Digits(d));
    }
}

// ── CheckBox ────────────────────────────────────────────────────────────

/// Case à cocher (`CheckBox`, `GtkCheckButton`, `NSButton` checkbox).
#[derive(Clone)]
pub struct CheckBox {
    id: WidgetId,
    checked: Property<bool>,
    toggled: Signal<bool>,
}

impl CheckBox {
    /// Case et son texte.
    pub fn new(text: &str, checked: bool) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::CheckBox);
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
        c.set(id, Prop::Text(text.into()));
        c.set(id, Prop::Checked(checked));
        Self { id, checked: prop, toggled }
    }
    /// La case change d'état.
    pub fn toggled(&self) -> &Signal<bool> {
        &self.toggled
    }
    /// La case est-elle cochée ?
    pub fn is_checked(&self) -> bool {
        self.checked.get()
    }
    /// Liaison dans les deux sens avec une propriété.
    pub fn bind_checked(&self, p: &Property<bool>) {
        let (g, s) = (self.clone(), self.clone());
        link(self.id, p, move || g.is_checked(), move |v| s.set_checked(v), self.toggled());
    }
    /// Coche ou décoche.
    pub fn set_checked(&self, v: bool) {
        self.checked.set(v);
        ctx().set(self.id, Prop::Checked(v));
    }
    /// Change le texte.
    pub fn set_text(&self, t: &str) {
        ctx().set(self.id, Prop::Text(t.into()));
    }
}

// ── DatePicker ──────────────────────────────────────────────────────────

/// Date (année, mois 1–12, jour).
pub type Date = (i32, u32, u32);

/// Choix d'une date (`CalendarDatePicker`, bouton + `GtkCalendar`, `NSDatePicker`).
#[derive(Clone)]
pub struct DatePicker {
    id: WidgetId,
    date: Property<Option<Date>>,
    changed: Signal<Option<Date>>,
}

impl DatePicker {
    /// Champ sans date.
    pub fn new() -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::DatePicker);
        let date = Property::new(None);
        let changed = Signal::new();
        let (d, s) = (date.clone(), changed.clone());
        c.on_event(
            id,
            Rc::new(move |e| {
                if let UiEvent::DateChanged(_, v) = e {
                    d.set(*v);
                    s.emit(v);
                }
            }),
        );
        Self { id, date, changed }
    }
    /// Liaison dans les deux sens avec une propriété.
    pub fn bind_date(&self, p: &Property<Option<Date>>) {
        let (g, s) = (self.clone(), self.clone());
        link(self.id, p, move || g.date(), move |v| s.set_date(v), self.date_changed());
    }
    /// Change la date, ou l'efface.
    pub fn set_date(&self, d: Option<Date>) {
        self.date.set(d);
        ctx().set(self.id, Prop::Date(d));
    }
    /// Date choisie.
    pub fn date(&self) -> Option<Date> {
        self.date.get()
    }
    /// La date change.
    pub fn date_changed(&self) -> &Signal<Option<Date>> {
        &self.changed
    }
}

impl Default for DatePicker {
    fn default() -> Self {
        Self::new()
    }
}

// ── Expander ────────────────────────────────────────────────────────────

/// Section repliable à enfant unique (`Expander`, `GtkExpander`, triangle
/// de divulgation AppKit).
#[derive(Clone)]
pub struct Expander {
    id: WidgetId,
    expanded: Property<bool>,
    toggled: Signal<bool>,
}

impl Expander {
    /// Section dépliée.
    pub fn new(title: &str) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Expander);
        let expanded = Property::new(true);
        let toggled = Signal::new();
        let (p, t) = (expanded.clone(), toggled.clone());
        c.on_event(
            id,
            Rc::new(move |e| {
                if let UiEvent::Toggled(_, v) = e {
                    p.set(*v);
                    t.emit(v);
                }
            }),
        );
        c.set(id, Prop::Title(title.into()));
        c.set(id, Prop::Expanded(true));
        Self { id, expanded, toggled }
    }
    /// Change le titre.
    pub fn set_title(&self, t: &str) {
        ctx().set(self.id, Prop::Title(t.into()));
    }
    /// Texte secondaire à droite du titre (compte, moyenne).
    pub fn set_subtitle(&self, t: &str) {
        ctx().set(self.id, Prop::Subtitle(t.into()));
    }
    /// Contenu de la section, à la place du précédent.
    pub fn set_widget(&self, w: &impl Widget) {
        set_only_child(self.id, w);
    }
    /// Liaison dans les deux sens avec une propriété.
    pub fn bind_expanded(&self, p: &Property<bool>) {
        let (g, s) = (self.clone(), self.clone());
        link(self.id, p, move || g.is_expanded(), move |v| s.set_expanded(v), self.toggled());
    }
    /// Déplie ou replie.
    pub fn set_expanded(&self, v: bool) {
        self.expanded.set(v);
        ctx().set(self.id, Prop::Expanded(v));
    }
    /// La section est-elle dépliée ?
    pub fn is_expanded(&self) -> bool {
        self.expanded.get()
    }
    /// La section se déplie ou se replie.
    pub fn toggled(&self) -> &Signal<bool> {
        &self.toggled
    }
}

// ── TreeView ────────────────────────────────────────────────────────────

/// Arborescence native (`TreeView` WinUI, `NSOutlineView`, liste GTK
/// arborescente) avec glisser-déposer des nœuds.
#[derive(Clone)]
pub struct TreeView {
    id: WidgetId,
    current: Rc<Cell<Option<u64>>>,
    selected: Signal<Option<u64>>,
    activated: Signal<u64>,
    moved: Signal<(u64, Option<u64>)>,
    expanded: Signal<(u64, bool)>,
    /// Derniers éléments envoyés : une liste identique n'est pas renvoyée.
    items: Rc<RefCell<Vec<TreeItem>>>,
}

impl TreeView {
    /// Arborescence vide.
    pub fn new() -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Tree);
        let me = Self {
            id,
            current: Rc::default(),
            selected: Signal::new(),
            activated: Signal::new(),
            moved: Signal::new(),
            expanded: Signal::new(),
            items: Rc::default(),
        };
        let current = me.current.clone();
        let (s, a, m, x) = (me.selected.clone(), me.activated.clone(), me.moved.clone(), me.expanded.clone());
        c.on_event(
            id,
            Rc::new(move |e| match e {
                UiEvent::TreeSelected(_, i) => {
                    current.set(*i);
                    s.emit(i);
                }
                UiEvent::TreeActivated(_, i) => a.emit(i),
                UiEvent::TreeMoved { item, parent, .. } => m.emit(&(*item, *parent)),
                UiEvent::TreeExpanded { item, expanded, .. } => x.emit(&(*item, *expanded)),
                _ => {}
            }),
        );
        me
    }
    /// Remplace les nœuds. Rien n'est envoyé si la liste est identique ;
    /// sinon les backends ne recréent que les lignes qui changent (capacité
    /// `IncrementalLists`) et gardent l'état déplié choisi par l'utilisateur.
    pub fn set_items(&self, items: Vec<TreeItem>) {
        if *self.items.borrow() == items {
            return;
        }
        *self.items.borrow_mut() = items.clone();
        ctx().set(self.id, Prop::TreeItems(items));
    }
    /// Sélectionne un nœud, ou aucun.
    pub fn set_selected(&self, item: Option<u64>) {
        self.current.set(item);
        ctx().set(self.id, Prop::SelectedItem(item));
    }
    /// Nœud sélectionné.
    pub fn selected(&self) -> Option<u64> {
        self.current.get()
    }
    #[doc(hidden)]
    #[deprecated(since = "1.0.0", note = "remplacé par `set_selected`")]
    pub fn select(&self, item: Option<u64>) {
        self.set_selected(item);
    }
    /// La sélection change.
    pub fn selection_changed(&self) -> &Signal<Option<u64>> {
        &self.selected
    }
    /// Double-clic ou Entrée sur un nœud.
    pub fn item_activated(&self) -> &Signal<u64> {
        &self.activated
    }
    /// (nœud, nouveau parent) après un glisser-déposer.
    pub fn item_moved(&self) -> &Signal<(u64, Option<u64>)> {
        &self.moved
    }
    /// Un nœud se déplie (`true`) ou se replie.
    pub fn item_expanded(&self) -> &Signal<(u64, bool)> {
        &self.expanded
    }
}

impl Default for TreeView {
    fn default() -> Self {
        Self::new()
    }
}

// ── FlowLayout & Overlay ────────────────────────────────────────────────

/// Disposition qui renvoie à la ligne : autant de colonnes que la largeur
/// en permet (`GtkFlowBox`, grille adaptative WinUI).
#[derive(Clone)]
pub struct FlowLayout {
    id: WidgetId,
}

impl FlowLayout {
    /// Disposition vide.
    pub fn new() -> Self {
        Self { id: ctx().create(WidgetKind::Flow) }
    }
    /// Largeur minimale d'une colonne (pixels logiques).
    pub fn set_item_width(&self, px: i32) {
        ctx().set(self.id, Prop::MinSize { width: px, height: -1 });
    }
    /// Espace entre les éléments.
    pub fn set_spacing(&self, px: i32) {
        ctx().set(self.id, Prop::Spacing(px));
    }
    /// Ajoute un widget à la fin.
    pub fn add_widget(&self, w: &impl Widget) {
        ctx().append(self.id, w.widget_id());
    }
    /// Insère un widget.
    pub fn insert_widget(&self, index: usize, w: &impl Widget) {
        ctx().insert(self.id, w.widget_id(), index);
    }
    /// Retire le widget sans le détruire.
    pub fn remove_widget(&self, w: &impl Widget) {
        ctx().remove(self.id, w.widget_id());
    }
    /// Retire et détruit tous les widgets.
    pub fn clear(&self) {
        let c = ctx();
        for child in c.children(self.id) {
            c.destroy(child);
        }
    }
    /// Nombre de widgets.
    pub fn count(&self) -> usize {
        ctx().children(self.id).len()
    }
}

impl Default for FlowLayout {
    fn default() -> Self {
        Self::new()
    }
}

/// Superposition : les enfants s'empilent, le premier au fond.
#[derive(Clone)]
pub struct Overlay {
    id: WidgetId,
}

impl Overlay {
    /// Superposition vide.
    pub fn new() -> Self {
        Self { id: ctx().create(WidgetKind::Overlay) }
    }
    /// Ajoute un widget au-dessus des autres.
    pub fn add_widget(&self, w: &impl Widget) {
        ctx().append(self.id, w.widget_id());
    }
    /// Retire le widget sans le détruire.
    pub fn remove_widget(&self, w: &impl Widget) {
        ctx().remove(self.id, w.widget_id());
    }
}

impl Default for Overlay {
    fn default() -> Self {
        Self::new()
    }
}

// ── InfoBar & Spinner ───────────────────────────────────────────────────

/// Bandeau d'information (`InfoBar` WinUI, bandeau Adwaita, bandeau AppKit).
#[derive(Clone)]
pub struct InfoBar {
    id: WidgetId,
    action: Signal<String>,
    closed: Signal<()>,
}

impl InfoBar {
    /// Bandeau et son message.
    pub fn new(title: &str, text: &str, tone: Tone) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::InfoBar);
        let action = Signal::new();
        let closed = Signal::new();
        let (a, cl) = (action.clone(), closed.clone());
        c.on_event(
            id,
            Rc::new(move |e| match e {
                UiEvent::DialogResponse(_, r) => a.emit(r),
                UiEvent::CloseRequested(_) => cl.emit(&()),
                _ => {}
            }),
        );
        c.set(id, Prop::Title(title.into()));
        c.set(id, Prop::Text(text.into()));
        c.set(id, Prop::Tone(tone));
        Self { id, action, closed }
    }
    /// Change le titre.
    pub fn set_title(&self, t: &str) {
        ctx().set(self.id, Prop::Title(t.into()));
    }
    /// Change le message.
    pub fn set_text(&self, t: &str) {
        ctx().set(self.id, Prop::Text(t.into()));
    }
    /// Change la gravité.
    pub fn set_tone(&self, t: Tone) {
        ctx().set(self.id, Prop::Tone(t));
    }
    /// Montre ou cache le bouton de fermeture.
    pub fn set_closable(&self, v: bool) {
        ctx().set(self.id, Prop::Closable(v));
    }
    /// Bouton d'action (`action_triggered` reçoit `id`).
    pub fn set_action(&self, id: &str, title: &str) {
        ctx().set(self.id, Prop::InfoAction(Some((id.into(), title.into()))));
    }
    /// Identifiant de l'action choisie.
    pub fn action_triggered(&self) -> &Signal<String> {
        &self.action
    }
    /// L'utilisateur ferme le bandeau.
    pub fn closed(&self) -> &Signal<()> {
        &self.closed
    }
}

/// Indicateur d'activité (`ProgressRing`, `GtkSpinner`, `NSProgressIndicator`).
#[derive(Clone)]
pub struct Spinner {
    id: WidgetId,
}

impl Spinner {
    /// Indicateur en marche.
    pub fn new() -> Self {
        Self { id: ctx().create(WidgetKind::Spinner) }
    }
    /// Démarre ou arrête l'animation.
    pub fn set_active(&self, v: bool) {
        ctx().set(self.id, Prop::Checked(v));
        ctx().set(self.id, Prop::Visible(v));
    }
    /// Côté, en pixels logiques.
    pub fn set_size(&self, px: i32) {
        ctx().set(self.id, Prop::MinSize { width: px, height: px });
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

// ── Dialog ──────────────────────────────────────────────────────────────

/// Dialogue modal (`ContentDialog`, `AdwDialog`, feuille AppKit).
///
/// Le contenu est un widget quelconque ; les boutons sont placés et colorés
/// par l'OS selon leur rôle. Échap ou le bouton de fermeture émettent
/// `rejected` ; le dialogue reste ouvert après un clic sur un bouton tant
/// que [`Dialog::close`] n'est pas appelé (validation possible).
#[derive(Clone)]
pub struct Dialog {
    id: WidgetId,
    response: Signal<String>,
    rejected: Signal<()>,
    buttons: Rc<RefCell<Vec<ContentButton>>>,
}

impl Dialog {
    /// Dialogue rattaché à la fenêtre de `owner`.
    pub fn new(owner: &impl Widget, title: &str) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Dialog);
        let response = Signal::new();
        let rejected = Signal::new();
        let (r, j) = (response.clone(), rejected.clone());
        c.on_event(
            id,
            Rc::new(move |e| match e {
                UiEvent::DialogResponse(_, b) => r.emit(b),
                UiEvent::CloseRequested(_) => j.emit(&()),
                _ => {}
            }),
        );
        c.set(id, Prop::Owner(owner.widget_id()));
        c.set(id, Prop::Title(title.into()));
        Self { id, response, rejected, buttons: Rc::new(RefCell::new(Vec::new())) }
    }
    /// Change le titre.
    pub fn set_title(&self, t: &str) {
        ctx().set(self.id, Prop::Title(t.into()));
    }
    /// Contenu du dialogue.
    pub fn set_content(&self, w: &impl Widget) {
        ctx().append(self.id, w.widget_id());
    }
    /// Retire (et détruit) le contenu, pour en mettre un autre.
    pub fn clear_content(&self) {
        let c = ctx();
        for child in c.children(self.id) {
            c.destroy(child);
        }
    }
    /// Remplace tous les boutons.
    pub fn set_buttons(&self, buttons: Vec<ContentButton>) {
        *self.buttons.borrow_mut() = buttons;
        self.push_buttons();
    }
    /// Ajoute un bouton.
    pub fn add_button(&self, id: &str, title: &str, role: ButtonRole) {
        self.buttons.borrow_mut().push(ContentButton::new(id, title, role));
        self.push_buttons();
    }
    /// Active ou grise un bouton.
    pub fn set_button_enabled(&self, id: &str, enabled: bool) {
        for b in self.buttons.borrow_mut().iter_mut() {
            if b.id == id {
                b.enabled = enabled;
            }
        }
        self.push_buttons();
    }
    fn push_buttons(&self) {
        ctx().set(self.id, Prop::ContentButtons(self.buttons.borrow().clone()));
    }
    /// Largeur préférée du dialogue.
    pub fn set_width(&self, px: i32) {
        ctx().set(self.id, Prop::MinSize { width: px, height: -1 });
    }
    /// Affiche le dialogue.
    pub fn show(&self) {
        ctx().present(self.id);
    }
    /// Ferme et détruit le dialogue.
    pub fn close(&self) {
        ctx().close_window(self.id);
    }
    /// Identifiant du bouton choisi.
    pub fn response(&self) -> &Signal<String> {
        &self.response
    }
    /// L'utilisateur a fermé le dialogue sans choisir.
    pub fn rejected(&self) -> &Signal<()> {
        &self.rejected
    }
}

// ── Popover ─────────────────────────────────────────────────────────────

/// Bulle ancrée (`Flyout` WinUI, `GtkPopover`, `NSPopover`), fermée par un
/// clic à côté ou Échap (`closed`).
#[derive(Clone)]
pub struct Popover {
    id: WidgetId,
    closed: Signal<()>,
}

impl Popover {
    /// Bulle rattachée à `anchor`.
    pub fn new(anchor: &impl Widget) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Popover);
        let closed = Signal::new();
        let cl = closed.clone();
        c.on_event(
            id,
            Rc::new(move |e| {
                if let UiEvent::CloseRequested(_) = e {
                    cl.emit(&())
                }
            }),
        );
        c.set(id, Prop::Owner(anchor.widget_id()));
        Self { id, closed }
    }
    /// Change le widget auquel la bulle se rattache.
    pub fn set_anchor(&self, anchor: &impl Widget) {
        ctx().set(self.id, Prop::Owner(anchor.widget_id()));
    }
    /// Contenu de la bulle.
    pub fn set_content(&self, w: &impl Widget) {
        ctx().append(self.id, w.widget_id());
    }
    /// Affiche la bulle.
    pub fn show(&self) {
        ctx().present(self.id);
    }
    /// Masque la bulle (réutilisable).
    pub fn hide(&self) {
        ctx().hide(self.id);
    }
    /// Masque et détruit la bulle.
    pub fn close(&self) {
        ctx().close_window(self.id);
    }
    /// La bulle se ferme.
    pub fn closed(&self) -> &Signal<()> {
        &self.closed
    }
}

/// Bouton à menu déroulant : le menu natif s'ouvre au clic.
pub fn set_button_menu(button: &impl Widget, menu: Option<Menu>) {
    ctx().set(button.widget_id(), Prop::ButtonMenu(menu));
}

impl_widget!(
    Slider,
    NumberField,
    CheckBox,
    DatePicker,
    Expander,
    TreeView,
    FlowLayout,
    Overlay,
    InfoBar,
    Spinner,
    Dialog,
    Popover
);
