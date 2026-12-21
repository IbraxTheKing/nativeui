//! Widgets ajoutés sous WinUI 3, avec les contrôles Fluent du système :
//!
//! | Widget       | Contrôle WinUI                                          |
//! |--------------|---------------------------------------------------------|
//! | `Slider`     | `Slider` (pas, info-bulle de valeur)                    |
//! | `NumberField`| `NumberBox` (flèches en ligne, molette, expressions)    |
//! | `CheckBox`   | `CheckBox`                                              |
//! | `DatePicker` | `CalendarDatePicker`                                    |
//! | `Expander`   | `Expander` (titre + sous-titre)                         |
//! | `Tree`       | `ListView` à lignes indentées, chevrons, glisser-déposer|
//! | `Flow`       | `Grid` disposée en lignes qui se replient               |
//! | `Overlay`    | `Grid` à une cellule (enfants superposés)               |
//! | `InfoBar`    | `InfoBar` (gravité, bouton d'action, fermeture)         |
//! | `Spinner`    | `ProgressRing`                                          |
//! | `Dialog`     | `ContentDialog` à contenu libre                         |
//! | `Popover`    | `Flyout` ancré                                          |
//!
//! Les contrôles sans fabrique dans `bindings.rs` sont créés par
//! `XamlReader.Load` ; leurs interfaces viennent de `bindings_ext.rs`.
//! Les gestionnaires d'événements (exigés `Send + Sync`) ne capturent que
//! l'identifiant du widget et repassent par `backend::with_entry` pour
//! retrouver l'état.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use windows_collections::IMap;
use windows_core::{EventRevoker, IInspectable, Interface, Result};

use nativeui_platform::{
    ButtonRole, ContentButton, Prop, TextStyle, Tone, TreeItem, UiEvent, WidgetId, WidgetKind,
};

use crate::bindings::*;
use crate::bindings_ext::*;
use crate::widgets::{Effect, Entry};
use crate::{emit, style, xaml};

const NS: &str = "xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\"";

thread_local! {
    /// Changements faits par le backend (rendu d'arbre) : pas d'événement.
    static QUIET: Cell<bool> = const { Cell::new(false) };
    /// Élément d'arbre en cours de glissement : (arbre, élément).
    static DRAGGED: Cell<Option<(WidgetId, u64)>> = const { Cell::new(None) };
}

fn quiet() -> bool {
    crate::applying() || QUIET.with(|q| q.get())
}

fn with_quiet<R>(f: impl FnOnce() -> R) -> R {
    QUIET.with(|q| q.set(true));
    let r = f();
    QUIET.with(|q| q.set(false));
    r
}

/// Charge un élément XAML (`<Tag attributs/>`), espace de noms ajouté.
pub(crate) fn load(tag: &str, attrs: &str) -> Result<UIElement> {
    XamlReader::Load(&format!("<{tag} {NS} {attrs}/>"))?.cast()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn boxed_f64(v: f64) -> Result<IInspectable> {
    statics::<PropertyValueClass, IPropertyValueStaticsExt>()?.CreateDouble(v)
}

pub struct PropertyValueClass;
impl windows_core::RuntimeName for PropertyValueClass {
    const NAME: &'static str = "Windows.Foundation.PropertyValue";
}

// ── État par widget ─────────────────────────────────────────────────────

pub(crate) struct ExpanderState {
    title: TextBlock,
    subtitle: TextBlock,
}

#[derive(Default)]
pub(crate) struct TreeState {
    items: RefCell<Vec<TreeItem>>,
    expanded: RefCell<HashSet<u64>>,
    selected: Cell<Option<u64>>,
    /// Lignes affichées et abonnement de leur chevron, dans l'ordre de la
    /// liste, pour ne recréer que les lignes qui changent.
    shown: RefCell<Vec<TreeRowSig>>,
    revokers: RefCell<Vec<Vec<EventRevoker>>>,
}

/// Ce qu'affiche une ligne d'arborescence : deux lignes de même signature
/// sont identiques.
#[derive(Clone, PartialEq)]
pub(crate) struct TreeRowSig {
    item: TreeItem,
    depth: usize,
    has_children: bool,
    open: bool,
}

pub(crate) struct FlowState {
    item_width: Cell<f64>,
    spacing: Cell<f64>,
    children: RefCell<Vec<UIElement>>,
    hooked: RefCell<Vec<(UIElement, EventRevoker)>>,
}

pub(crate) struct InfoState {
    action: RefCell<Option<String>>,
    revoker: RefCell<Option<EventRevoker>>,
}

pub(crate) struct DialogState {
    /// Identifiants des boutons principal, secondaire et de fermeture.
    ids: RefCell<[Option<String>; 3]>,
    pub(crate) owner: Cell<Option<WidgetId>>,
    hiding: Cell<bool>,
    close_clicked: Cell<bool>,
    /// Dans `Closing` : une fermeture demandée par le métier pendant la
    /// réponse laisse simplement le dialogue se fermer (un `Hide()` à ce
    /// moment est ignoré par WinUI, et il fallait cliquer deux fois).
    in_closing: Cell<bool>,
    open: Cell<bool>,
    width: Cell<i32>,
}

pub(crate) struct PopoverState {
    flyout: FlyoutBase,
    pub(crate) owner: Cell<Option<WidgetId>>,
    hiding: Cell<bool>,
}

pub(crate) enum Extra {
    Value { digits: Cell<u32> },
    Check,
    Date,
    Expander(ExpanderState),
    Tree(Rc<TreeState>),
    Flow(Rc<FlowState>),
    Overlay,
    Info(InfoState),
    Spinner,
    Dialog(DialogState),
    Popover(PopoverState),
}

/// Où va l'enfant unique d'un widget à contenu.
pub(crate) enum Slot {
    Content(IContentControl),
    Flyout(IFlyout),
}

impl Slot {
    pub(crate) fn set(&self, el: Option<&UIElement>) -> Result<()> {
        match (self, el) {
            (Slot::Content(c), Some(e)) => c.SetContent(e),
            (Slot::Content(c), None) => c.SetContent(None::<&IInspectable>),
            (Slot::Flyout(f), Some(e)) => f.SetContent(e),
            (Slot::Flyout(f), None) => f.SetContent(None::<&UIElement>),
        }
    }
}

pub(crate) fn slot(e: &Entry) -> Option<Slot> {
    match e.extra.as_ref()? {
        Extra::Expander(_) | Extra::Dialog(_) => e.element.cast::<IContentControl>().ok().map(Slot::Content),
        Extra::Popover(p) => p.flyout.cast::<IFlyout>().ok().map(Slot::Flyout),
        _ => None,
    }
}

// ── Création ────────────────────────────────────────────────────────────

pub(crate) fn create(kind: WidgetKind, id: WidgetId) -> Result<Entry> {
    let mut e = match kind {
        WidgetKind::Slider => {
            let el = load("Slider", "IsThumbToolTipEnabled=\"True\" VerticalAlignment=\"Center\"")?;
            let rv = el.cast::<IRangeBase>()?.ValueChanged(move |sender, _| {
                if quiet() {
                    return;
                }
                if let Ok(v) = sender.ok().and_then(|s| s.cast::<IRangeBase>()?.Value()) {
                    emit(UiEvent::ValueChanged(id, v));
                }
            })?;
            let mut e = Entry::new(kind, el)?;
            e._revokers.push(rv);
            e.extra = Some(Extra::Value { digits: Cell::new(6) });
            e
        }
        WidgetKind::NumberField => {
            let el = load("NumberBox", "SpinButtonPlacementMode=\"Inline\" VerticalAlignment=\"Center\" AcceptsExpression=\"False\"")?;
            let cb = DependencyPropertyChangedCallback::new(move |obj, _| {
                if quiet() {
                    return;
                }
                if let Ok(v) = obj.ok().and_then(|o| o.cast::<INumberBox>()?.Value()) {
                    if v.is_finite() {
                        emit(UiEvent::ValueChanged(id, v));
                    }
                }
            });
            let dp = statics::<NumberBoxClass, INumberBoxStatics>()?.ValueProperty()?;
            el.cast::<IDependencyObject>()?.RegisterPropertyChangedCallback(&dp, &cb)?;
            let mut e = Entry::new(kind, el)?;
            e.extra = Some(Extra::Value { digits: Cell::new(0) });
            e
        }
        WidgetKind::CheckBox => {
            let el = load("CheckBox", "VerticalAlignment=\"Center\" MinWidth=\"0\"")?;
            let rv = el.cast::<IButtonBase>()?.Click(move |sender, _| {
                if quiet() {
                    return;
                }
                let on = sender
                    .ok()
                    .and_then(|s| s.cast::<IToggleButton>()?.IsChecked()?.Value())
                    .unwrap_or(false);
                emit(UiEvent::Toggled(id, on));
            })?;
            let mut e = Entry::new(kind, el)?;
            e._revokers.push(rv);
            e.extra = Some(Extra::Check);
            e.hints.halign = nativeui_platform::Align::Start;
            e
        }
        WidgetKind::DatePicker => {
            let el = load("CalendarDatePicker", "VerticalAlignment=\"Center\"")?;
            let cb = DependencyPropertyChangedCallback::new(move |obj, _| {
                if quiet() {
                    return;
                }
                let date = obj
                    .ok()
                    .and_then(|o| o.cast::<ICalendarDatePicker>()?.Date()?.Value())
                    .ok()
                    .map(|d| crate::services::ticks_to_date(d.universal_time));
                emit(UiEvent::DateChanged(id, date));
            });
            let dp = statics::<CalendarDatePickerClass, ICalendarDatePickerStatics>()?.DateProperty()?;
            el.cast::<IDependencyObject>()?.RegisterPropertyChangedCallback(&dp, &cb)?;
            let mut e = Entry::new(kind, el)?;
            e.extra = Some(Extra::Date);
            e.hints.halign = nativeui_platform::Align::Start;
            e
        }
        WidgetKind::Expander => {
            let el = load(
                "Expander",
                "HorizontalAlignment=\"Stretch\" HorizontalContentAlignment=\"Stretch\" IsExpanded=\"True\"",
            )?;
            let header = StackPanel::new()?;
            header.cast::<IStackPanel>()?.SetSpacing(2.0)?;
            xaml::fe(&header)?.SetMargin(Thickness { left: 0.0, top: 8.0, right: 0.0, bottom: 8.0 })?;
            let title = TextBlock::new()?;
            xaml::set_style(&title, Some(&style::text_key(TextStyle::Strong, Tone::Neutral)))?;
            let subtitle = TextBlock::new()?;
            xaml::set_style(&subtitle, Some(&style::text_key(TextStyle::Caption, Tone::Dim)))?;
            subtitle.cast::<ITextBlock>()?.SetTextWrapping(TextWrapping::WrapWholeWords)?;
            xaml::ui(&subtitle)?.SetVisibility(Visibility::Collapsed)?;
            xaml::append(&header, &title)?;
            xaml::append(&header, &subtitle)?;
            el.cast::<IExpander>()?.SetHeader(&header.cast::<IInspectable>()?)?;
            let cb = DependencyPropertyChangedCallback::new(move |obj, _| {
                if quiet() {
                    return;
                }
                if let Ok(v) = obj.ok().and_then(|o| o.cast::<IExpander>()?.IsExpanded()) {
                    emit(UiEvent::Toggled(id, v));
                }
            });
            let dp = statics::<ExpanderClass, IExpanderStatics>()?.IsExpandedProperty()?;
            el.cast::<IDependencyObject>()?.RegisterPropertyChangedCallback(&dp, &cb)?;
            let mut e = Entry::new(kind, el)?;
            e.extra = Some(Extra::Expander(ExpanderState { title, subtitle }));
            e
        }
        WidgetKind::Tree => {
            let l = ListView::new()?;
            let lb = l.cast::<IListViewBase>()?;
            lb.SetSelectionMode(ListViewSelectionMode::Single)?;
            let mut rv = Vec::new();
            rv.push(l.cast::<ISelector>()?.SelectionChanged(move |sender, _| {
                if quiet() {
                    return;
                }
                let item = sender
                    .ok()
                    .and_then(|s| s.cast::<ISelector>()?.SelectedItem())
                    .ok()
                    .and_then(|it| tree_id(&it).map(|(i, _, _)| i));
                crate::backend::post(Box::new(move || {
                    crate::backend::with_entry(id, |e| {
                        if let Some(Extra::Tree(t)) = &e.extra {
                            t.selected.set(item);
                        }
                    });
                }));
                emit(UiEvent::TreeSelected(id, item));
            })?);
            rv.push(xaml::ui(&l)?.DoubleTapped(move |sender, _| {
                let item = sender
                    .ok()
                    .and_then(|s| s.cast::<ISelector>()?.SelectedItem())
                    .ok()
                    .and_then(|it| tree_id(&it).map(|(i, _, _)| i));
                if let Some(i) = item {
                    emit(UiEvent::TreeActivated(id, i));
                }
            })?);
            rv.push(xaml::ui(&l)?.KeyDown(move |sender, args| {
                let Ok(a) = args.ok().and_then(|a| a.cast::<IKeyRoutedEventArgs>()) else { return };
                let key = a.Key().unwrap_or(VirtualKey::None);
                let item = sender
                    .ok()
                    .and_then(|s| s.cast::<ISelector>()?.SelectedItem())
                    .ok()
                    .and_then(|it| tree_id(&it).map(|(i, _, _)| i));
                let Some(item) = item else { return };
                match key {
                    VirtualKey::Enter => emit(UiEvent::TreeActivated(id, item)),
                    VirtualKey::Left | VirtualKey::Right => {
                        let open = key == VirtualKey::Right;
                        crate::backend::post(Box::new(move || set_expanded(id, item, Some(open))));
                    }
                    _ => return,
                }
                let _ = a.SetHandled(true);
            })?);
            rv.extend(tree_dnd(&l, id)?);
            let mut e = Entry::new(kind, l)?;
            e._revokers.extend(rv);
            e.extra = Some(Extra::Tree(Rc::new(TreeState::default())));
            e
        }
        WidgetKind::Flow => {
            let g = Grid::new()?;
            let state = Rc::new(FlowState {
                item_width: Cell::new(0.0),
                spacing: Cell::new(6.0),
                children: RefCell::new(Vec::new()),
                hooked: RefCell::new(Vec::new()),
            });
            let rv = xaml::fe(&g)?.SizeChanged(move |_, _| {
                crate::backend::post(Box::new(move || relayout_flow(id)));
            })?;
            let mut e = Entry::new(kind, g.clone())?;
            e.host = Some(g);
            e._revokers.push(rv);
            e.extra = Some(Extra::Flow(state));
            e
        }
        WidgetKind::Overlay => {
            let g = Grid::new()?;
            let mut e = Entry::new(kind, g.clone())?;
            e.host = Some(g);
            e.extra = Some(Extra::Overlay);
            e
        }
        WidgetKind::InfoBar => {
            let el = load("InfoBar", "IsOpen=\"True\" HorizontalAlignment=\"Stretch\"")?;
            let cb = DependencyPropertyChangedCallback::new(move |obj, _| {
                if quiet() {
                    return;
                }
                if let Ok(false) = obj.ok().and_then(|o| o.cast::<IInfoBar>()?.IsOpen()) {
                    emit(UiEvent::CloseRequested(id));
                }
            });
            let dp = statics::<InfoBarClass, IInfoBarStatics>()?.IsOpenProperty()?;
            el.cast::<IDependencyObject>()?.RegisterPropertyChangedCallback(&dp, &cb)?;
            el.cast::<IInfoBar>()?.SetIsClosable(false)?;
            let mut e = Entry::new(kind, el)?;
            e.extra = Some(Extra::Info(InfoState { action: RefCell::new(None), revoker: RefCell::new(None) }));
            e
        }
        WidgetKind::Spinner => {
            let el = load("ProgressRing", "IsActive=\"True\" Width=\"24\" Height=\"24\"")?;
            let mut e = Entry::new(kind, el)?;
            e.extra = Some(Extra::Spinner);
            e.hints.halign = nativeui_platform::Align::Center;
            e.hints.valign = nativeui_platform::Align::Center;
            e
        }
        WidgetKind::Dialog => {
            let d = ContentDialog::new()?;
            if let Some(s) = xaml::style("DefaultContentDialogStyle") {
                xaml::fe(&d)?.SetStyle(&s)?;
            }
            let cd = d.cast::<IContentDialog>()?;
            let mut rv = Vec::new();
            rv.push(cd.CloseButtonClick(move |_, _| {
                crate::backend::with_entry(id, |e| {
                    if let Some(Extra::Dialog(s)) = &e.extra {
                        s.close_clicked.set(true);
                    }
                });
            })?);
            rv.push(cd.Closing(move |_, args| {
                let Ok(a) = args.ok().and_then(|a| a.cast::<IContentDialogClosingEventArgsExt>()) else { return };
                let result = a.Result().unwrap_or(0);
                let decision = crate::backend::with_entry(id, |e| {
                    let Some(Extra::Dialog(s)) = &e.extra else { return None };
                    if s.hiding.get() {
                        return None;
                    }
                    let ids = s.ids.borrow();
                    let button = match result {
                        1 => ids[0].clone(),
                        2 => ids[1].clone(),
                        _ if s.close_clicked.replace(false) => ids[2].clone(),
                        _ => None,
                    };
                    Some(button)
                })
                .flatten();
                match decision {
                    // Bouton : le métier décide (valider, fermer…).
                    Some(Some(b)) => {
                        crate::backend::with_entry(id, |e| {
                            if let Some(Extra::Dialog(s)) = &e.extra {
                                s.in_closing.set(true);
                            }
                        });
                        emit(UiEvent::DialogResponse(id, b));
                        // Fermé pendant la réponse : on laisse WinUI fermer.
                        let close = crate::backend::with_entry(id, |e| match &e.extra {
                            Some(Extra::Dialog(s)) => {
                                s.in_closing.set(false);
                                s.hiding.get()
                            }
                            _ => false,
                        })
                        // Entrée disparue : le dialogue a été fermé et détruit
                        // pendant la réponse.
                        .unwrap_or(true);
                        let _ = a.SetCancel(!close);
                    }
                    // Échap : fermeture demandée.
                    Some(None) => emit(UiEvent::CloseRequested(id)),
                    None => {}
                }
            })?);
            rv.push(cd.Closed(move |_, _| {
                crate::backend::with_entry(id, |e| {
                    if let Some(Extra::Dialog(s)) = &e.extra {
                        s.open.set(false);
                        s.hiding.set(false);
                    }
                });
            })?);
            let mut e = Entry::new(kind, d)?;
            e._revokers.extend(rv);
            e.extra = Some(Extra::Dialog(DialogState {
                ids: RefCell::new([None, None, None]),
                owner: Cell::new(None),
                hiding: Cell::new(false),
                close_clicked: Cell::new(false),
                in_closing: Cell::new(false),
                open: Cell::new(false),
                width: Cell::new(0),
            }));
            e
        }
        WidgetKind::Popover => {
            let f: FlyoutBase = XamlReader::Load(&format!("<Flyout {NS}/>"))?.cast()?;
            let fb = f.cast::<IFlyoutBase>()?;
            fb.SetPlacement(FlyoutPlacementMode::BottomEdgeAlignedLeft)?;
            let rv = fb.Closed(move |_, _| {
                let programmatic = crate::backend::with_entry(id, |e| match &e.extra {
                    Some(Extra::Popover(p)) => p.hiding.replace(false),
                    _ => true,
                })
                .unwrap_or(true);
                if !programmatic {
                    emit(UiEvent::CloseRequested(id));
                }
            })?;
            // L'entrée a besoin d'un élément : un conteneur invisible.
            let holder = Grid::new()?;
            let mut e = Entry::new(kind, holder)?;
            e._revokers.push(rv);
            e.extra = Some(Extra::Popover(PopoverState { flyout: f, owner: Cell::new(None), hiding: Cell::new(false) }));
            e
        }
        _ => unreachable!("widget de base"),
    };
    let _ = &mut e;
    Ok(e)
}

// ── Propriétés ──────────────────────────────────────────────────────────

/// `Ok(Err(prop))` : propriété non traitée ici (traitement commun ensuite).
pub(crate) fn set_prop(e: &mut Entry, id: WidgetId, prop: Prop) -> Result<std::result::Result<Effect, Prop>> {
    let el = e.element.clone();
    let Some(extra) = e.extra.as_ref() else { return Ok(Err(prop)) };
    match (extra, prop) {
        // Curseur et champ numérique.
        (Extra::Value { digits }, Prop::Range { min, max, step }) => {
            if let Ok(n) = el.cast::<INumberBox>() {
                n.SetMinimum(min)?;
                n.SetMaximum(max)?;
                n.SetSmallChange(step)?;
                n.SetLargeChange(step * 10.0)?;
                if digits.get() == 0 && step.fract() != 0.0 {
                    digits.set(decimals(step));
                }
            } else {
                let r = el.cast::<IRangeBase>()?;
                r.SetMinimum(min)?;
                r.SetMaximum(max)?;
                r.SetSmallChange(step)?;
                r.SetLargeChange(step * 10.0)?;
                el.cast::<ISlider>()?.SetStepFrequency(step)?;
            }
        }
        (Extra::Value { digits }, Prop::Value(v)) => {
            let p = 10f64.powi(digits.get() as i32);
            let v = (v * p).round() / p;
            if let Ok(n) = el.cast::<INumberBox>() {
                if n.Value()? != v {
                    n.SetValue(v)?;
                }
            } else {
                el.cast::<IRangeBase>()?.SetValue(v)?;
            }
        }
        (Extra::Value { digits }, Prop::Digits(d)) => digits.set(d),
        (Extra::Value { .. }, Prop::Placeholder(t)) => {
            if let Ok(n) = el.cast::<INumberBox>() {
                n.SetPlaceholderText(&t)?;
            }
        }
        // Case à cocher.
        (Extra::Check, Prop::Text(t)) => el.cast::<IContentControl>()?.SetContent(&xaml::boxed(&t)?)?,
        (Extra::Check, Prop::Checked(c)) => {
            let t = el.cast::<IToggleButton>()?;
            if t.IsChecked().and_then(|r| r.Value()).ok() != Some(c) {
                t.SetIsChecked(&windows_reference::IReference::<bool>::from(c))?;
            }
        }
        // Date.
        (Extra::Date, Prop::Date(d)) => {
            let p = el.cast::<ICalendarDatePicker>()?;
            match d {
                Some((y, m, day)) => {
                    let dt = windows_time::DateTime { universal_time: crate::services::date_to_ticks(y, m, day) };
                    p.SetDate(&windows_reference::IReference::<windows_time::DateTime>::from(dt))?;
                }
                None => p.SetDate(None::<&windows_reference::IReference<windows_time::DateTime>>)?,
            }
        }
        (Extra::Date, Prop::Placeholder(t)) => el.cast::<ICalendarDatePicker>()?.SetPlaceholderText(&t)?,
        // Section repliable.
        (Extra::Expander(s), Prop::Title(t)) => s.title.cast::<ITextBlock>()?.SetText(&t)?,
        (Extra::Expander(s), Prop::Subtitle(t)) => {
            s.subtitle.cast::<ITextBlock>()?.SetText(&t)?;
            xaml::ui(&s.subtitle)?.SetVisibility(if t.is_empty() { Visibility::Collapsed } else { Visibility::Visible })?;
        }
        (Extra::Expander(_), Prop::Expanded(v)) => {
            let x = el.cast::<IExpander>()?;
            if x.IsExpanded()? != v {
                x.SetIsExpanded(v)?;
            }
        }
        // Arborescence.
        (Extra::Tree(t), Prop::TreeItems(items)) => {
            *t.expanded.borrow_mut() = items.iter().filter(|i| i.expanded).map(|i| i.id).collect();
            *t.items.borrow_mut() = items;
            let t = t.clone();
            render_tree(&el, id, &t)?;
        }
        (Extra::Tree(t), Prop::SelectedItem(item)) => {
            t.selected.set(item);
            select_row(&el, item)?;
        }
        // Disposition fluide.
        (Extra::Flow(f), Prop::MinSize { width, .. }) => {
            f.item_width.set(width.max(0) as f64);
            return Ok(Ok(Effect::RelayoutSelf));
        }
        (Extra::Flow(f), Prop::Spacing(s)) => {
            f.spacing.set(s.max(0) as f64);
            return Ok(Ok(Effect::RelayoutSelf));
        }
        // Bandeau.
        (Extra::Info(_), Prop::Title(t)) => el.cast::<IInfoBar>()?.SetTitle(&t)?,
        (Extra::Info(_), Prop::Text(t)) => el.cast::<IInfoBar>()?.SetMessage(&t)?,
        (Extra::Info(_), Prop::Tone(t)) => el.cast::<IInfoBar>()?.SetSeverity(match t {
            Tone::Success => 1,
            Tone::Warning => 2,
            Tone::Error => 3,
            _ => 0,
        })?,
        (Extra::Info(_), Prop::Closable(c)) => el.cast::<IInfoBar>()?.SetIsClosable(c)?,
        (Extra::Info(_), Prop::Visible(v)) => {
            el.cast::<IInfoBar>()?.SetIsOpen(v)?;
            xaml::ui(&el)?.SetVisibility(if v { Visibility::Visible } else { Visibility::Collapsed })?;
        }
        (Extra::Info(s), Prop::InfoAction(a)) => {
            let bar = el.cast::<IInfoBar>()?;
            *s.revoker.borrow_mut() = None;
            match a {
                Some((aid, title)) => {
                    let b = Button::new()?;
                    b.cast::<IContentControl>()?.SetContent(&xaml::boxed(&title)?)?;
                    *s.action.borrow_mut() = Some(aid.clone());
                    let r = b.cast::<IButtonBase>()?.Click(move |_, _| emit(UiEvent::DialogResponse(id, aid.clone())))?;
                    *s.revoker.borrow_mut() = Some(r);
                    bar.SetActionButton(&b.cast::<ButtonBase>()?)?;
                }
                None => {
                    *s.action.borrow_mut() = None;
                    bar.SetActionButton(None::<&ButtonBase>)?;
                }
            }
        }
        // Indicateur d'activité.
        (Extra::Spinner, Prop::MinSize { width, height }) => {
            let f = xaml::fe(&el)?;
            if width > 0 {
                f.SetWidth(width as f64)?;
            }
            if height > 0 {
                f.SetHeight(height as f64)?;
            }
        }
        (Extra::Spinner, Prop::Checked(_)) => {}
        // Dialogue.
        (Extra::Dialog(_), Prop::Title(t)) => el.cast::<IContentDialog>()?.SetTitle(&xaml::boxed(&t)?)?,
        (Extra::Dialog(s), Prop::Owner(o)) => s.owner.set(Some(o)),
        (Extra::Dialog(s), Prop::ContentButtons(buttons)) => set_dialog_buttons(&el, s, &buttons)?,
        (Extra::Dialog(s), Prop::MinSize { width, .. }) => {
            s.width.set(width);
            if width > 0 {
                // Largeur au-delà du maximum Fluent (548) : ressources locales.
                let res: IMap<IInspectable, IInspectable> = xaml::fe(&el)?.Resources()?.cast()?;
                for key in ["ContentDialogMaxWidth", "ContentDialogMinWidth"] {
                    res.Insert(&xaml::boxed(key)?, &boxed_f64(width as f64 + 48.0)?)?;
                }
            }
        }
        // Bulle.
        (Extra::Popover(p), Prop::Owner(o)) => p.owner.set(Some(o)),
        (_, prop) => return Ok(Err(prop)),
    }
    Ok(Ok(Effect::None))
}

fn decimals(step: f64) -> u32 {
    let s = format!("{step}");
    s.split('.').nth(1).map(|d| d.len() as u32).unwrap_or(0).min(6)
}

fn set_dialog_buttons(el: &UIElement, s: &DialogState, buttons: &[ContentButton]) -> Result<()> {
    let cd = el.cast::<IContentDialog>()?;
    let mut ids: [Option<String>; 3] = [None, None, None];
    let mut default = ContentDialogButton::None;
    for b in buttons {
        if b.role == ButtonRole::Cancel {
            if ids[2].is_none() {
                cd.SetCloseButtonText(&b.label)?;
                ids[2] = Some(b.id.clone());
            }
            continue;
        }
        let slot = if ids[0].is_none() { 0 } else if ids[1].is_none() { 1 } else { continue };
        ids[slot] = Some(b.id.clone());
        let destructive = b.role == ButtonRole::Destructive;
        let style = if destructive { xaml::style("Nui.Button.Destructive") } else if b.role == ButtonRole::Default { xaml::style("AccentButtonStyle") } else { None };
        if slot == 0 {
            cd.SetPrimaryButtonText(&b.label)?;
            cd.SetIsPrimaryButtonEnabled(b.enabled)?;
            if let Some(st) = &style {
                cd.SetPrimaryButtonStyle(st)?;
            }
        } else {
            cd.SetSecondaryButtonText(&b.label)?;
            cd.SetIsSecondaryButtonEnabled(b.enabled)?;
            if let Some(st) = &style {
                cd.SetSecondaryButtonStyle(st)?;
            }
        }
        if b.role == ButtonRole::Default {
            default = if slot == 0 { ContentDialogButton::Primary } else { ContentDialogButton::Secondary };
        }
    }
    if ids[0].is_none() {
        cd.SetPrimaryButtonText("")?;
    }
    if ids[1].is_none() {
        cd.SetSecondaryButtonText("")?;
    }
    if ids[2].is_none() {
        cd.SetCloseButtonText("")?;
    }
    cd.SetDefaultButton(default)?;
    *s.ids.borrow_mut() = ids;
    Ok(())
}

// ── Présentation (dialogue, bulle) ──────────────────────────────────────

pub(crate) fn present(e: &Entry, root: Option<XamlRoot>, anchor: Option<UIElement>) -> Result<()> {
    match &e.extra {
        Some(Extra::Dialog(s)) => {
            if s.open.get() {
                return Ok(());
            }
            if let Some(r) = root {
                // Le dialogue vit dans la couche des fenêtres surgissantes :
                // il prend le thème de la fenêtre, pas celui du système.
                if let Ok(theme) = r.Content().and_then(|c| xaml::fe(&c)?.ActualTheme()) {
                    xaml::fe(&e.element)?.SetRequestedTheme(theme)?;
                }
                xaml::ui(&e.element)?.SetXamlRoot(&r)?;
            }
            s.open.set(true);
            s.hiding.set(false);
            // Résultat ignoré : les boutons passent par `Closing`.
            let _op = e.element.cast::<IContentDialog>()?.ShowAsync()?;
        }
        Some(Extra::Popover(p)) => {
            let Some(anchor) = anchor else { return Ok(()) };
            let fb = p.flyout.cast::<IFlyoutBase>()?;
            if let Ok(r) = xaml::ui(&anchor)?.XamlRoot() {
                fb.SetXamlRoot(&r)?;
            }
            fb.ShowAt(&anchor.cast::<FrameworkElement>()?)?;
        }
        _ => {}
    }
    Ok(())
}

thread_local! {
    /// Dialogues à fermer au prochain tour du répartiteur.
    static PENDING_HIDE: RefCell<Vec<UIElement>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn hide(e: &Entry) -> Result<()> {
    match &e.extra {
        Some(Extra::Dialog(s)) if s.open.get() => {
            s.hiding.set(true);
            if !s.in_closing.get() {
                // Plus tard : appelé depuis la réponse à un bouton (dont la
                // fermeture vient d'être annulée), un Hide() immédiat est
                // ignoré par WinUI et il fallait cliquer une seconde fois.
                // Le dialogue lui-même est gardé : l'entrée est souvent
                // détruite juste après la fermeture (`close` puis `destroy`).
                PENDING_HIDE.with(|p| p.borrow_mut().push(e.element.clone()));
                crate::backend::post(Box::new(|| {
                    let list = PENDING_HIDE.with(|p| std::mem::take(&mut *p.borrow_mut()));
                    for el in list {
                        if let Ok(d) = el.cast::<IContentDialog>() {
                            let _ = d.Hide();
                        }
                    }
                }));
            }
        }
        Some(Extra::Popover(p)) => {
            let fb = p.flyout.cast::<IFlyoutBase>()?;
            if fb.IsOpen().unwrap_or(false) {
                p.hiding.set(true);
                fb.Hide()?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn owner(e: &Entry) -> Option<WidgetId> {
    match &e.extra {
        Some(Extra::Dialog(s)) => s.owner.get(),
        Some(Extra::Popover(p)) => p.owner.get(),
        _ => None,
    }
}

// ── Arborescence ────────────────────────────────────────────────────────

/// (élément, déplaçable, accepte des enfants) lus dans le nom d'une ligne.
fn tree_id(item: &IInspectable) -> Option<(u64, bool, bool)> {
    let name = item.cast::<IFrameworkElement>().ok()?.Name().ok()?.to_string();
    let rest = name.strip_prefix("nuitree-")?;
    let mut parts = rest.split('-');
    let id = parts.next()?.parse().ok()?;
    let flags = parts.next().unwrap_or("");
    Some((id, flags.contains('d'), flags.contains('t')))
}

/// Ligne visée par `src` (élément sous le pointeur).
fn tree_row_of(src: &IInspectable) -> Option<(u64, bool, bool)> {
    let mut cur: DependencyObject = src.cast().ok()?;
    for _ in 0..20 {
        if let Some(r) = tree_id(&cur.cast().ok()?) {
            return Some(r);
        }
        // Survol du conteneur (ListViewItem) : la ligne est son contenu.
        if let Some(r) = cur.cast::<IContentControl>().ok().and_then(|c| c.Content().ok()).and_then(|c| tree_id(&c)) {
            return Some(r);
        }
        if cur.cast::<IListViewBase>().is_ok() {
            return None;
        }
        cur = VisualTreeHelper::GetParent(&cur).ok()?;
    }
    None
}

fn visible_rows(items: &[TreeItem], expanded: &HashSet<u64>) -> Vec<(usize, usize, bool)> {
    // (indice, profondeur, a des enfants)
    let mut out = Vec::new();
    fn walk(items: &[TreeItem], expanded: &HashSet<u64>, parent: Option<u64>, depth: usize, out: &mut Vec<(usize, usize, bool)>) {
        for (i, it) in items.iter().enumerate() {
            if it.parent != parent {
                continue;
            }
            let has = items.iter().any(|c| c.parent == Some(it.id));
            out.push((i, depth, has));
            if has && expanded.contains(&it.id) {
                walk(items, expanded, Some(it.id), depth + 1, out);
            }
        }
    }
    // Racines : sans parent, ou dont le parent est absent.
    let ids: HashSet<u64> = items.iter().map(|i| i.id).collect();
    for (i, it) in items.iter().enumerate() {
        let root = match it.parent {
            None => true,
            Some(p) => !ids.contains(&p),
        };
        if root {
            let has = items.iter().any(|c| c.parent == Some(it.id));
            out.push((i, 0, has));
            if has && expanded.contains(&it.id) {
                walk(items, expanded, Some(it.id), 1, &mut out);
            }
        }
    }
    out
}

/// Met l'arborescence à jour : seules les lignes entre le préfixe et le
/// suffixe communs avec l'affichage précédent sont recréées (déplier un
/// nœud insère ses enfants sans toucher au reste).
fn render_tree(el: &UIElement, id: WidgetId, t: &TreeState) -> Result<()> {
    let sigs: Vec<TreeRowSig> = {
        let items = t.items.borrow();
        let expanded = t.expanded.borrow();
        visible_rows(&items, &expanded)
            .into_iter()
            .map(|(i, depth, has_children)| TreeRowSig { item: items[i].clone(), depth, has_children, open: expanded.contains(&items[i].id) })
            .collect()
    };
    let Some(d) = nativeui_platform::Splice::between(&t.shown.borrow(), &sigs) else {
        return Ok(());
    };
    let list = xaml::items(el)?;
    with_quiet(|| -> Result<()> {
        let mut revokers = t.revokers.borrow_mut();
        for _ in 0..d.remove {
            if d.index as u32 >= list.Size()? {
                break;
            }
            list.RemoveAt(d.index as u32)?;
            if d.index < revokers.len() {
                revokers.remove(d.index);
            }
        }
        for (k, sig) in sigs[d.insert.clone()].iter().enumerate() {
            let (row, rv) = tree_row(id, &sig.item, sig.depth, sig.has_children, sig.open)?;
            list.InsertAt((d.index + k) as u32, &row.cast::<IInspectable>()?)?;
            let at = (d.index + k).min(revokers.len());
            revokers.insert(at, rv);
        }
        Ok(())
    })?;
    *t.shown.borrow_mut() = sigs;
    select_row(el, t.selected.get())
}

fn tree_row(id: WidgetId, it: &TreeItem, depth: usize, has: bool, open: bool) -> Result<(UIElement, Vec<EventRevoker>)> {
    let mut rv = Vec::new();
    let flags = format!("{}{}", if it.draggable { "d" } else { "" }, if it.drop_target { "t" } else { "" });
    let mut xml = format!(
        "<Grid {NS} Name=\"nuitree-{}-{}\" ColumnSpacing=\"6\" Padding=\"0,4\" CanDrag=\"{}\" AllowDrop=\"{}\" Background=\"Transparent\"><Grid.ColumnDefinitions><ColumnDefinition Width=\"{}\"/><ColumnDefinition Width=\"28\"/><ColumnDefinition Width=\"Auto\"/><ColumnDefinition Width=\"*\"/><ColumnDefinition Width=\"Auto\"/></Grid.ColumnDefinitions>",
        it.id,
        flags,
        // Glisser de la ligne elle-même (`DragStarting` ci-dessous retient
        // l'élément) : celui de la ListView ne démarrait pas.
        if it.draggable { "True" } else { "False" },
        if it.drop_target { "True" } else { "False" },
        depth * 20
    );
    if has {
        xml.push_str(&format!(
            "<Button Name=\"chev\" Grid.Column=\"1\" Width=\"28\" Height=\"28\" Padding=\"0\" Background=\"Transparent\" BorderThickness=\"0\" VerticalAlignment=\"Center\"><FontIcon Glyph=\"{}\" FontSize=\"10\"/></Button>",
            if open { "&#xE70D;" } else { "&#xE76C;" }
        ));
    }
    if let Some(icon) = it.icon {
        xml.push_str(&format!(
            "<FontIcon Grid.Column=\"2\" FontSize=\"16\" VerticalAlignment=\"Center\" Glyph=\"&#x{:X};\"/>",
            crate::look::glyph(icon) as u32
        ));
    }
    xml.push_str(&format!(
        "<StackPanel Grid.Column=\"3\" VerticalAlignment=\"Center\"><TextBlock Text=\"{}\" TextTrimming=\"CharacterEllipsis\"/>",
        esc(&it.title)
    ));
    if let Some(sub) = &it.subtitle {
        xml.push_str(&format!(
            "<TextBlock Name=\"sub\" Text=\"{}\" FontSize=\"12\" TextTrimming=\"CharacterEllipsis\"/>",
            esc(sub)
        ));
    }
    xml.push_str("</StackPanel>");
    if let Some((b, _)) = &it.badge {
        xml.push_str(&format!(
            "<Border Name=\"badge\" Grid.Column=\"4\" VerticalAlignment=\"Center\"><TextBlock Name=\"badgetext\" Text=\"{}\"/></Border>",
            esc(b)
        ));
    }
    xml.push_str("</Grid>");
    let row: UIElement = XamlReader::Load(&xml)?.cast()?;
    if it.draggable {
        let item = it.id;
        rv.push(row.cast::<IUIElement>()?.DragStarting(move |_, _| {
            DRAGGED.with(|d| d.set(Some((id, item))));
        })?);
    }
    let fe = xaml::fe(&row)?;
    if let Ok(sub) = fe.FindName("sub") {
        xaml::set_style(&sub.cast::<UIElement>()?, Some(&style::text_key(TextStyle::Caption, Tone::Dim)))?;
    }
    if let (Some((_, tone)), Ok(b), Ok(bt)) = (&it.badge, fe.FindName("badge"), fe.FindName("badgetext")) {
        let (bk, tk) = style::badge_keys(*tone);
        xaml::set_style(&b.cast::<UIElement>()?, Some(&bk))?;
        xaml::set_style(&bt.cast::<UIElement>()?, Some(&tk))?;
    }
    if let Ok(c) = fe.FindName("chev") {
        let item = it.id;
        rv.push(c.cast::<IButtonBase>()?.Click(move |_, _| {
            crate::backend::post(Box::new(move || set_expanded(id, item, None)));
        })?);
    }
    Ok((row, rv))
}

fn select_row(el: &UIElement, item: Option<u64>) -> Result<()> {
    let list = xaml::items(el)?;
    let mut index = -1;
    if let Some(item) = item {
        for i in 0..list.Size()? {
            if tree_id(&list.GetAt(i)?).map(|r| r.0) == Some(item) {
                index = i as i32;
                break;
            }
        }
    }
    with_quiet(|| el.cast::<ISelector>()?.SetSelectedIndex(index))
}

/// Ouvre, ferme (`Some`) ou bascule (`None`) un nœud et le signale.
fn set_expanded(id: WidgetId, item: u64, want: Option<bool>) {
    let changed = crate::backend::with_entry(id, |e| {
        let Some(Extra::Tree(t)) = &e.extra else { return None };
        let has = t.items.borrow().iter().any(|c| c.parent == Some(item));
        if !has {
            return None;
        }
        let open = t.expanded.borrow().contains(&item);
        let next = want.unwrap_or(!open);
        if next == open {
            return None;
        }
        if next {
            t.expanded.borrow_mut().insert(item);
        } else {
            t.expanded.borrow_mut().remove(&item);
        }
        let t = t.clone();
        let _ = render_tree(&e.element, id, &t);
        Some(next)
    })
    .flatten();
    if let Some(expanded) = changed {
        emit(UiEvent::TreeExpanded { id, item, expanded });
    }
}

/// Glisser une ligne sur une autre (nouveau parent) ou sur le vide (racine).
fn tree_dnd(l: &ListView, id: WidgetId) -> Result<Vec<EventRevoker>> {
    let mut rv = Vec::new();
    let base = l.cast::<IListViewBase>()?;
    base.SetCanDragItems(true)?;
    xaml::ui(l)?.SetAllowDrop(true)?;
    rv.push(base.DragItemsStarting(move |_, args| {
        let Ok(args) = args.ok() else { return };
        let row = args.Items().ok().and_then(|v| v.GetAt(0).ok()).and_then(|it| tree_id(&it));
        match row {
            Some((item, true, _)) => {
                DRAGGED.with(|d| d.set(Some((id, item))));
                if let Ok(data) = args.Data() {
                    let _ = data.SetText("nativeui-tree");
                    let _ = data.SetRequestedOperation(DataPackageOperation::Move);
                }
            }
            _ => {
                let _ = args.SetCancel(true);
            }
        }
    })?);
    let target = |args: &DragEventArgs| -> Option<(u64, bool, bool)> {
        args.cast::<IRoutedEventArgs>().and_then(|a| a.OriginalSource()).ok().and_then(|s| tree_row_of(&s))
    };
    rv.push(xaml::ui(l)?.DragOver(move |_, args| {
        let Ok(args) = args.ok() else { return };
        // Une ligne d'un autre arbre de l'application est acceptée aussi
        // (liste « non rattachés » à côté de l'arbre) : les identifiants
        // sont ceux de la couche métier.
        let Some((_tree, item)) = DRAGGED.with(|d| d.get()) else { return };
        let ok = match target(args) {
            Some((t, _, accepts)) => accepts && t != item,
            None => true,
        };
        let _ = args.SetAcceptedOperation(if ok { DataPackageOperation::Move } else { DataPackageOperation::None });
        let _ = args.SetHandled(true);
    })?);
    rv.push(xaml::ui(l)?.Drop(move |_, args| {
        let Ok(args) = args.ok() else { return };
        let Some((_tree, item)) = DRAGGED.with(|d| d.take()) else { return };
        let _ = args.SetHandled(true);
        let parent = match target(args) {
            Some((t, _, true)) if t != item => Some(t),
            Some(_) => return,
            None => None,
        };
        emit(UiEvent::TreeMoved { id, item, parent });
    })?);
    rv.push(base.DragItemsCompleted(move |_, _| {
        DRAGGED.with(|d| {
            if matches!(d.get(), Some((t, _)) if t == id) {
                d.set(None);
            }
        });
    })?);
    Ok(rv)
}

// ── Disposition fluide ──────────────────────────────────────────────────

/// Appelé par `widgets::layout` quand les enfants changent.
pub(crate) fn flow_children(e: &Entry, children: Vec<UIElement>) {
    if let Some(Extra::Flow(f)) = &e.extra {
        *f.children.borrow_mut() = children;
        let _ = arrange_flow(&e.element, f, e.id_hint());
    }
}

fn relayout_flow(id: WidgetId) {
    crate::backend::with_entry(id, |e| {
        if let Some(Extra::Flow(f)) = &e.extra {
            let f = f.clone();
            let _ = arrange_flow(&e.element, &f, id);
        }
    });
}

/// Place les enfants en lignes : colonnes égales d'au moins `item_width`
/// (tuiles), sinon largeur naturelle (puces) ; repli à la largeur du parent.
fn arrange_flow(grid: &UIElement, f: &FlowState, id: WidgetId) -> Result<()> {
    let width = xaml::fe(grid)?.ActualWidth()?;
    if width <= 0.0 {
        return Ok(());
    }
    let sp = f.spacing.get();
    let iw = f.item_width.get();
    let children = f.children.borrow().clone();
    // Suivre les changements de taille des enfants (texte, images).
    {
        let mut hooked = f.hooked.borrow_mut();
        hooked.retain(|(c, _)| children.iter().any(|x| xaml::same(x, c)));
        for c in &children {
            if !hooked.iter().any(|(h, _)| xaml::same(h, c)) {
                if let Ok(r) = xaml::fe(c).and_then(|fe| {
                    fe.SizeChanged(move |_, args| {
                        let grew = args
                            .ok()
                            .and_then(|a| Ok::<_, windows_core::Error>((a.PreviousSize()?, a.NewSize()?)))
                            .map(|(a, b)| (a.height - b.height).abs() > 0.5 || (a.width - b.width).abs() > 0.5)
                            .unwrap_or(true);
                        if grew {
                            crate::backend::post(Box::new(move || relayout_flow(id)));
                        }
                    })
                }) {
                    hooked.push((c.clone(), r));
                }
            }
        }
    }
    let visible: Vec<&UIElement> = children
        .iter()
        .filter(|c| xaml::ui(*c).and_then(|u| u.Visibility()).map(|v| v == Visibility::Visible).unwrap_or(true))
        .collect();
    let (cols, cell) = if iw > 0.0 {
        let cols = (((width + sp) / (iw + sp)).floor() as usize).max(1);
        (cols, ((width - sp * (cols as f64 - 1.0)) / cols as f64).floor())
    } else {
        (0, 0.0)
    };
    let (mut x, mut y, mut row_h, mut col) = (0.0f64, 0.0f64, 0.0f64, 0usize);
    let inf = Size { width: f32::INFINITY, height: f32::INFINITY };
    for c in visible {
        let fe = xaml::fe(c)?;
        fe.SetHorizontalAlignment(HorizontalAlignment::Left)?;
        fe.SetVerticalAlignment(VerticalAlignment::Top)?;
        let (w, h) = if cols > 0 {
            fe.SetWidth(cell)?;
            fe.SetMargin(Thickness { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 })?;
            xaml::ui(c)?.Measure(Size { width: cell as f32, height: f32::INFINITY })?;
            (cell, xaml::ui(c)?.DesiredSize()?.height as f64)
        } else {
            fe.SetMargin(Thickness { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 })?;
            xaml::ui(c)?.Measure(inf)?;
            let d = xaml::ui(c)?.DesiredSize()?;
            ((d.width as f64).min(width), d.height as f64)
        };
        let wrap = if cols > 0 { col >= cols } else { x > 0.0 && x + w > width + 0.5 };
        if wrap {
            x = 0.0;
            y += row_h + sp;
            row_h = 0.0;
            col = 0;
        }
        fe.SetMargin(Thickness { left: x, top: y, right: 0.0, bottom: 0.0 })?;
        x += w + sp;
        row_h = row_h.max(h);
        col += 1;
    }
    Ok(())
}

impl Entry {
    fn id_hint(&self) -> WidgetId {
        self.self_id
    }
}
