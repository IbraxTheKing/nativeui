//! Création des contrôles WinUI, application des propriétés et mise en page
//! (modèle remplir / étendre / aligner du contrat NativeUI).
//!
//! Les changements programmatiques n'émettent pas d'événement : les
//! gestionnaires ignorent ce qui arrive pendant `apply`, et l'écho
//! **asynchrone** de `TextBox.TextChanged` est filtré par la dernière valeur
//! écrite (`ECHO`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows_collections::IVector;
use windows_core::{EventRevoker, IInspectable, Interface, Result};

use nativeui_platform::{
    Align, ButtonStyle, ImageData, ListItem, NativeMaterial, Orientation, Prop, TextStyle, Tone,
    UiEvent, WidgetId, WidgetKind,
};

use crate::bindings::*;
use crate::window::WinWindow;
use crate::{emit, style, workbench, xaml};

thread_local! {
    /// Dernier texte écrit par programme, par widget.
    static ECHO: RefCell<HashMap<WidgetId, String>> = RefCell::new(HashMap::new());
}

fn remember_echo(id: WidgetId, text: &str) {
    ECHO.with(|e| e.borrow_mut().insert(id, text.to_string()));
}

/// Vrai si `text` est l'écho d'une écriture programmatique (consommé).
fn is_echo(id: WidgetId, text: &str) -> bool {
    ECHO.with(|e| {
        let mut e = e.borrow_mut();
        if e.get(&id).map(|t| t == text).unwrap_or(false) {
            e.remove(&id);
            true
        } else {
            false
        }
    })
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Hints {
    /// `None` : calculé d'après les enfants (comme `hexpand-set` de GTK).
    pub hexpand: Option<bool>,
    pub vexpand: Option<bool>,
    pub halign: Align,
    pub valign: Align,
    /// (ligne, colonne, lignes couvertes, colonnes couvertes)
    pub cell: (i32, i32, i32, i32),
}

pub(crate) struct Entry {
    pub kind: WidgetKind,
    /// Élément inséré chez le parent.
    pub element: UIElement,
    /// Grille qui reçoit les enfants (Box, Card, Grid, Stack).
    pub host: Option<Grid>,
    pub scroll: Option<ScrollViewer>,
    pub window: Option<Rc<WinWindow>>,
    pub parent: Option<WidgetId>,
    pub children: Vec<WidgetId>,
    pub hints: Hints,
    pub orientation: Orientation,
    pub homogeneous: bool,
    pub current_page: usize,
    text_style: TextStyle,
    tone: Tone,
    button_style: ButtonStyle,
    checked: bool,
    /// Icône et libellé d'un bouton, texte d'un badge.
    icon: Option<FontIcon>,
    label: Option<TextBlock>,
    /// Volet scindé : volet gardé et taille (partagés avec la poignée).
    pub split: Option<workbench::SplitInfo>,
    /// Onglets d'un `TabView`, dans l'ordre des enfants.
    pub tab_items: Vec<TabViewItem>,
    /// Surface dessinée (`WidgetKind::Canvas`).
    pub canvas: Option<std::rc::Rc<crate::canvas::WinCanvas>>,
    /// Glisser-déposer installé, suivi de la fin installé.
    drops: bool,
    follows: bool,
    pub(crate) _revokers: Vec<EventRevoker>,
    /// Identifiant du widget (renseigné à la création).
    pub(crate) self_id: WidgetId,
    /// Widgets ajoutés (`extra.rs`).
    pub(crate) extra: Option<crate::extra::Extra>,
    /// Menu contextuel natif et menu d'un bouton.
    pub(crate) context: Option<nativeui_platform::Menu>,
    context_hooked: bool,
    pub(crate) button_menu: Option<nativeui_platform::Menu>,
    clickable: bool,
    /// Origine des mises à l'échelle (fraction de la taille).
    origin: (f64, f64),
    /// Texte riche : retour à la ligne et sélection (le `TextBlock` est
    /// recréé à chaque contenu).
    rich_wrap: bool,
    rich_selectable: bool,
}

impl Entry {
    pub(crate) fn new(kind: WidgetKind, element: impl Interface) -> Result<Self> {
        Ok(Self {
            kind,
            element: element.cast()?,
            host: None,
            scroll: None,
            window: None,
            parent: None,
            children: Vec::new(),
            hints: Hints {
                cell: (0, 0, 1, 1),
                ..Default::default()
            },
            orientation: Orientation::Vertical,
            homogeneous: false,
            current_page: 0,
            text_style: TextStyle::Body,
            tone: Tone::Neutral,
            button_style: ButtonStyle::Standard,
            checked: false,
            icon: None,
            label: None,
            split: None,
            tab_items: Vec::new(),
            canvas: None,
            drops: false,
            follows: false,
            _revokers: Vec::new(),
            self_id: WidgetId(0),
            extra: None,
            context: None,
            context_hooked: false,
            button_menu: None,
            clickable: false,
            origin: (0.5, 0.5),
            rich_wrap: true,
            rich_selectable: true,
        })
    }

    pub fn window(w: Rc<WinWindow>) -> Result<Self> {
        let mut e = Self::new(WidgetKind::Window, w.root().clone())?;
        e.window = Some(w);
        Ok(e)
    }
}

/// Conséquence d'une propriété sur la mise en page.
pub(crate) enum Effect {
    None,
    /// Seul le parent direct se réorganise (enfant montré ou masqué).
    LayoutParent,
    RelayoutSelf,
    RelayoutParent,
}

// ── Création ────────────────────────────────────────────────────────────

pub(crate) fn create(kind: WidgetKind, id: WidgetId) -> Result<Entry> {
    let mut e = match kind {
        WidgetKind::Slider
        | WidgetKind::NumberField
        | WidgetKind::CheckBox
        | WidgetKind::DatePicker
        | WidgetKind::Expander
        | WidgetKind::Tree
        | WidgetKind::Flow
        | WidgetKind::Overlay
        | WidgetKind::InfoBar
        | WidgetKind::Spinner
        | WidgetKind::Dialog
        | WidgetKind::Popover => crate::extra::create(kind, id)?,
        WidgetKind::Box(o) => {
            let g = Grid::new()?;
            let mut e = Entry::new(kind, g.clone())?;
            e.host = Some(g);
            e.orientation = o;
            e
        }
        WidgetKind::Grid => {
            let g = Grid::new()?;
            let mut e = Entry::new(kind, g.clone())?;
            e.host = Some(g);
            e
        }
        // Pile de pages : un ContentControl dont le contenu est la page
        // courante ; ContentThemeTransition joue l'entrée de page Fluent
        // (fondu + glissement vers le haut), coupée par Windows quand
        // « Effets d'animation » est désactivé.
        WidgetKind::Stack => {
            let c = ContentControl::new()?;
            let cc = c.cast::<IContentControl>()?;
            let ctl = c.cast::<IControl>()?;
            ctl.SetHorizontalContentAlignment(HorizontalAlignment::Stretch)?;
            ctl.SetVerticalContentAlignment(VerticalAlignment::Stretch)?;
            let t = ContentThemeTransition::new()?;
            let ti = t.cast::<IContentThemeTransition>()?;
            ti.SetHorizontalOffset(0.0)?;
            ti.SetVerticalOffset(40.0)?;
            cc.SetContentTransitions(&xaml::transitions(&[t.cast()?])?)?;
            Entry::new(kind, c)?
        }
        WidgetKind::Card => {
            let b = Border::new()?;
            xaml::set_style(&b, Some("Nui.Card"))?;
            let g = Grid::new()?;
            b.cast::<IBorder>()?.SetChild(&g)?;
            let mut e = Entry::new(kind, b)?;
            e.host = Some(g);
            e
        }
        WidgetKind::ScrollArea => {
            let s = ScrollViewer::new()?;
            let sv = s.cast::<IScrollViewer>()?;
            sv.SetHorizontalScrollBarVisibility(ScrollBarVisibility::Disabled)?;
            sv.SetVerticalScrollBarVisibility(ScrollBarVisibility::Auto)?;
            let mut e = Entry::new(kind, s.clone())?;
            e._revokers.extend(crate::dnd::watch_scroll(&s, id)?);
            e.scroll = Some(s);
            e
        }
        WidgetKind::Label => {
            let t = TextBlock::new()?;
            xaml::set_style(&t, Some(&style::text_key(TextStyle::Body, Tone::Neutral)))?;
            Entry::new(kind, t)?
        }
        WidgetKind::RichText => {
            let b = Border::new()?;
            let mut e = Entry::new(kind, b)?;
            set_rich_spans(&mut e, &[])?;
            e
        }
        WidgetKind::Badge => {
            let b = Border::new()?;
            let t = TextBlock::new()?;
            b.cast::<IBorder>()?.SetChild(&t)?;
            let mut e = Entry::new(kind, b)?;
            e.label = Some(t);
            e.hints.halign = Align::Start;
            e.hints.valign = Align::Center;
            apply_badge_style(&e)?;
            e
        }
        WidgetKind::Button => {
            let b = Button::new()?;
            let content = StackPanel::new()?;
            let sp = content.cast::<IStackPanel>()?;
            sp.SetOrientation(crate::bindings::Orientation::Horizontal)?;
            sp.SetSpacing(8.0)?;
            let icon = xaml::icon(' ', 16.0)?;
            xaml::ui(&icon)?.SetVisibility(Visibility::Collapsed)?;
            let label = TextBlock::new()?;
            xaml::ui(&label)?.SetVisibility(Visibility::Collapsed)?;
            xaml::fe(&label)?.SetVerticalAlignment(VerticalAlignment::Center)?;
            xaml::append(&content, &icon)?;
            xaml::append(&content, &label)?;
            b.cast::<IContentControl>()?.SetContent(&content)?;
            let revoker = b.cast::<IButtonBase>()?.Click(move |_, _| {
                emit(UiEvent::Clicked(id));
                crate::backend::post(Box::new(move || crate::backend::open_button_menu(id)));
            })?;
            let mut e = Entry::new(kind, b)?;
            e.icon = Some(icon);
            e.label = Some(label);
            e._revokers.push(revoker);
            e
        }
        WidgetKind::LineEdit | WidgetKind::TextEdit => {
            let t = TextBox::new()?;
            let tb = t.cast::<ITextBox>()?;
            if kind == WidgetKind::TextEdit {
                tb.SetAcceptsReturn(true)?;
                tb.SetTextWrapping(TextWrapping::Wrap)?;
                xaml::fe(&t)?.SetMinHeight(80.0)?;
            }
            let changed = tb.TextChanged(move |sender, _| {
                let Ok(text) = sender.ok().and_then(|s| s.cast::<ITextBox>()?.Text()) else {
                    return;
                };
                if crate::applying() || is_echo(id, &text) {
                    return;
                }
                emit(UiEvent::TextChanged(id, text));
            })?;
            let mut e = Entry::new(kind, t.clone())?;
            e._revokers.push(changed);
            if kind == WidgetKind::LineEdit {
                e._revokers.push(on_enter(&t, id)?);
            }
            e
        }
        WidgetKind::PasswordField => {
            let p = PasswordBox::new()?;
            let changed = p
                .cast::<IPasswordBox>()?
                .PasswordChanged(move |sender, _| {
                    let Ok(text) = sender
                        .ok()
                        .and_then(|s| s.cast::<IPasswordBox>()?.Password())
                    else {
                        return;
                    };
                    if crate::applying() || is_echo(id, &text) {
                        return;
                    }
                    emit(UiEvent::TextChanged(id, text));
                })?;
            let mut e = Entry::new(kind, p.clone())?;
            e._revokers.push(changed);
            e._revokers.push(on_enter(&p, id)?);
            e
        }
        WidgetKind::SearchField => {
            let s = AutoSuggestBox::new()?;
            let a = s.cast::<IAutoSuggestBox>()?;
            a.SetQueryIcon(&xaml::icon('\u{E721}', 12.0)?.cast::<IconElement>()?)?;
            let changed = a.TextChanged(move |sender, args| {
                let user = args
                    .ok()
                    .and_then(|a| a.cast::<IAutoSuggestBoxTextChangedEventArgs>()?.Reason())
                    .map(|r| r == AutoSuggestionBoxTextChangeReason::UserInput)
                    .unwrap_or(false);
                if !user || crate::applying() {
                    return;
                }
                if let Ok(text) = sender
                    .ok()
                    .and_then(|s| s.cast::<IAutoSuggestBox>()?.Text())
                {
                    emit(UiEvent::TextChanged(id, text));
                }
            })?;
            let submitted = a.QuerySubmitted(move |_, _| emit(UiEvent::Activated(id)))?;
            let mut e = Entry::new(kind, s)?;
            e._revokers.extend([changed, submitted]);
            e
        }
        WidgetKind::Switch => {
            let t = ToggleSwitch::new()?;
            let ts = t.cast::<IToggleSwitch>()?;
            // Interrupteur seul, comme sous GNOME et macOS (pas de « Activé »).
            ts.SetOnContent(&xaml::boxed("")?)?;
            ts.SetOffContent(&xaml::boxed("")?)?;
            xaml::fe(&t)?.SetMinWidth(0.0)?;
            let toggled = ts.Toggled(move |sender, _| {
                if crate::applying() {
                    return;
                }
                if let Ok(on) = sender.ok().and_then(|s| s.cast::<IToggleSwitch>()?.IsOn()) {
                    emit(UiEvent::Toggled(id, on));
                }
            })?;
            let mut e = Entry::new(kind, t)?;
            e._revokers.push(toggled);
            e.hints.valign = Align::Center;
            e
        }
        WidgetKind::ProgressBar => {
            let p = ProgressBar::new()?;
            let r = p.cast::<IRangeBase>()?;
            r.SetMinimum(0.0)?;
            r.SetMaximum(1.0)?;
            let mut e = Entry::new(kind, p)?;
            e.hints.valign = Align::Center;
            e
        }
        WidgetKind::Icon => Entry::new(kind, xaml::icon(' ', 16.0)?)?,
        WidgetKind::Image => {
            // L'image dans un `Border` : coins arrondis (le cadre découpe
            // son contenu) et mode « couvrir ».
            let b = Border::new()?;
            let i = Image::new()?;
            i.cast::<IImage>()?.SetStretch(Stretch::Uniform)?;
            b.cast::<IBorder>()?.SetChild(&i)?;
            Entry::new(kind, b)?
        }
        WidgetKind::ComboBox => {
            let c = ComboBox::new()?;
            let changed = c.cast::<ISelector>()?.SelectionChanged(move |sender, _| {
                if crate::applying() {
                    return;
                }
                if let Ok(i) = sender
                    .ok()
                    .and_then(|s| s.cast::<ISelector>()?.SelectedIndex())
                {
                    emit(UiEvent::SelectionChanged(
                        id,
                        (i >= 0).then_some(i as usize),
                    ));
                }
            })?;
            let mut e = Entry::new(kind, c)?;
            e._revokers.push(changed);
            e.hints.valign = Align::Center;
            e
        }
        WidgetKind::Segmented => {
            // Convention Windows : SelectorBar (Windows App SDK 1.5+).
            let s = SelectorBar::new()?;
            let changed = s
                .cast::<ISelectorBar>()?
                .SelectionChanged(move |sender, _| {
                    if crate::applying() {
                        return;
                    }
                    let Ok(bar) = sender.ok().and_then(|s| s.cast::<ISelectorBar>()) else {
                        return;
                    };
                    let index = (|| -> Result<Option<usize>> {
                        let Ok(item) = bar.SelectedItem() else {
                            return Ok(None);
                        };
                        let items: IVector<SelectorBarItem> = bar.Items()?.cast()?;
                        let mut i = 0u32;
                        Ok(items.IndexOf(&item, &mut i)?.then_some(i as usize))
                    })()
                    .ok()
                    .flatten();
                    emit(UiEvent::SelectionChanged(id, index));
                })?;
            let mut e = Entry::new(kind, s)?;
            e._revokers.push(changed);
            e.hints.halign = Align::Center;
            e.hints.valign = Align::Center;
            e
        }
        WidgetKind::ItemList => {
            let l = ListView::new()?;
            l.cast::<IListViewBase>()?
                .SetSelectionMode(ListViewSelectionMode::Single)?;
            let changed = l.cast::<ISelector>()?.SelectionChanged(move |sender, _| {
                if crate::applying() {
                    return;
                }
                if let Ok(i) = sender
                    .ok()
                    .and_then(|s| s.cast::<ISelector>()?.SelectedIndex())
                {
                    emit(UiEvent::SelectionChanged(
                        id,
                        (i >= 0).then_some(i as usize),
                    ));
                }
            })?;
            let context = crate::system::list_context(&l, id)?;
            let mut e = Entry::new(kind, l)?;
            e._revokers.push(changed);
            e._revokers.push(context);
            e
        }
        WidgetKind::Separator => {
            let b = Border::new()?;
            xaml::set_style(&b, Some("Nui.Divider"))?;
            orient_separator(&b.cast()?, false)?;
            Entry::new(kind, b)?
        }
        WidgetKind::Spacer => Entry::new(kind, Border::new()?)?,
        WidgetKind::Splitter(o) => {
            let (g, info, rv) = workbench::splitter(o, id)?;
            workbench::apply_tracks(&g, o == Orientation::Horizontal, info.keep(), info.size.load(std::sync::atomic::Ordering::Relaxed))?;
            let mut e = Entry::new(kind, g.clone())?;
            e.host = Some(g);
            e.split = Some(info);
            e.orientation = o;
            e._revokers.extend(rv);
            e
        }
        WidgetKind::Canvas => {
            let (c, rv) = crate::canvas::WinCanvas::new(id)?;
            let mut e = Entry::new(kind, c.element().clone())?;
            e.canvas = Some(c);
            e._revokers.extend(rv);
            e
        }
        WidgetKind::TabView => {
            let (t, rv) = workbench::tab_view(id)?;
            let mut e = Entry::new(kind, t)?;
            e._revokers.extend(rv);
            e
        }
        WidgetKind::Window => unreachable!("fenêtres créées par le backend"),
    };
    e.self_id = id;
    apply_alignment(&e)?;
    if e.kind == WidgetKind::Box(Orientation::Horizontal)
        || e.kind == WidgetKind::Box(Orientation::Vertical)
    {
        e.orientation = match e.kind {
            WidgetKind::Box(o) => o,
            _ => Orientation::Vertical,
        };
    }
    Ok(e)
}

/// Entrée → `Activated` (TextBox, PasswordBox).
fn on_enter(el: &impl Interface, id: WidgetId) -> Result<EventRevoker> {
    xaml::ui(el)?.KeyDown(move |_, args| {
        if let Ok(a) = args.ok().and_then(|a| a.cast::<IKeyRoutedEventArgs>()) {
            if a.Key().map(|k| k == VirtualKey::Enter).unwrap_or(false) {
                emit(UiEvent::Activated(id));
            }
        }
    })
}

pub(crate) fn orient_separator(el: &UIElement, horizontal_parent: bool) -> Result<()> {
    let f = xaml::fe(el)?;
    if horizontal_parent {
        f.SetWidth(1.0)?;
        f.SetHeight(f64::NAN)?;
        f.SetVerticalAlignment(VerticalAlignment::Stretch)?;
    } else {
        f.SetHeight(1.0)?;
        f.SetWidth(f64::NAN)?;
        f.SetHorizontalAlignment(HorizontalAlignment::Stretch)?;
    }
    Ok(())
}

fn apply_alignment(e: &Entry) -> Result<()> {
    if e.kind == WidgetKind::Separator {
        return Ok(());
    }
    let f = xaml::fe(&e.element)?;
    f.SetHorizontalAlignment(xaml::halign(e.hints.halign))?;
    f.SetVerticalAlignment(xaml::valign(e.hints.valign))
}

// ── Styles ──────────────────────────────────────────────────────────────

fn apply_text_style(e: &Entry) -> Result<()> {
    if e.kind == WidgetKind::RichText {
        let Some(t) = &e.label else { return Ok(()) };
        xaml::set_style(t, Some(&style::text_key(e.text_style, e.tone)))?;
        if e.text_style == TextStyle::Monospace {
            t.cast::<ITextBlock>()?.SetFontFamily(&xaml::font_family(&mono_family())?)?;
        }
        return Ok(());
    }
    xaml::set_style(&e.element, Some(&style::text_key(e.text_style, e.tone)))
}

/// Police à chasse fixe : celle de l'application, sinon Cascadia Mono.
fn mono_family() -> String {
    match nativeui_platform::look().mono_font {
        Some(name) => crate::look::family(&name, "Cascadia Mono, Consolas"),
        None => "Cascadia Mono, Consolas".to_string(),
    }
}

/// Remplace le `TextBlock` d'un texte riche (XAML de `rich.rs`).
fn set_rich_spans(e: &mut Entry, spans: &[nativeui_platform::TextSpan]) -> Result<()> {
    let xml = crate::rich::text_block(spans, &mono_family(), e.rich_wrap, e.rich_selectable);
    let t: TextBlock = XamlReader::Load(&xml)?.cast()?;
    e.element.cast::<IBorder>()?.SetChild(&t)?;
    e.label = Some(t);
    apply_text_style(e)
}

fn apply_badge_style(e: &Entry) -> Result<()> {
    let (border, text) = style::badge_keys(e.tone);
    xaml::set_style(&e.element, Some(&border))?;
    if let Some(l) = &e.label {
        xaml::set_style(l, Some(&text))?;
    }
    Ok(())
}

fn apply_button_style(e: &Entry) -> Result<()> {
    xaml::set_style(&e.element, style::button_key(e.button_style, e.checked))?;
    // Les styles de base peuvent manquer (dictionnaire de boutons ignoré) :
    // on garantit au moins l'apparence « plate ».
    if e.button_style == ButtonStyle::Flat && xaml::style("Nui.Button.Flat").is_none() {
        let c = e.element.cast::<IControl>()?;
        c.SetBackground(&xaml::transparent()?)?;
        c.SetBorderBrush(&xaml::transparent()?)?;
    }
    let align = if e.button_style == ButtonStyle::Flat {
        HorizontalAlignment::Left
    } else {
        HorizontalAlignment::Center
    };
    e.element
        .cast::<IControl>()?
        .SetHorizontalContentAlignment(align)
}

fn apply_tone(e: &Entry) -> Result<()> {
    match e.kind {
        WidgetKind::Label | WidgetKind::RichText => apply_text_style(e),
        WidgetKind::Badge => apply_badge_style(e),
        WidgetKind::Icon => xaml::set_style(&e.element, style::icon_key(e.tone).as_deref()),
        WidgetKind::ProgressBar => {
            // ProgressBar dérive d'un gabarit : on fixe le pinceau directement.
            let c = e.element.cast::<IControl>()?;
            match style::tone_foreground(e.tone).and_then(xaml::brush) {
                Some(b) if e.tone != Tone::Dim => c.SetForeground(&b),
                _ => e
                    .element
                    .cast::<IDependencyObject>()?
                    .ClearValue(&Control::ForegroundProperty()?),
            }
        }
        _ => Ok(()),
    }
}

// ── Propriétés ──────────────────────────────────────────────────────────

pub(crate) fn set_window_prop(w: &WinWindow, prop: Prop) -> Result<()> {
    match prop {
        Prop::Title(t) => w.set_title(&t),
        Prop::Subtitle(t) => w.set_subtitle(&t),
        Prop::PageTitle(t) => w.set_page_title(&t),
        Prop::SidebarTitle(t) => w.set_sidebar_title(&t),
        Prop::Navigation { items, footer } => w.set_navigation(&items, &footer),
        Prop::SelectedNavigation(p) => w.select(&p),
        Prop::SidebarVisible(v) => w.set_sidebar_visible(v),
        Prop::SidebarToggle(v) => w.set_sidebar_toggle(v),
        Prop::ToolbarActions(a) => w.set_actions(&a),
        Prop::Search(p) => w.set_search(p.as_deref()),
        Prop::Margins(m) => w.set_margins(m),
        Prop::BackEnabled(v) => w.set_back_enabled(v),
        Prop::WindowShortcuts(list) => {
            w.set_shortcuts(list);
            Ok(())
        }
        Prop::Toast { text, tone } => w.toast(&text, tone),
        Prop::DefaultSize { width, height } => w.set_default_size(width, height),
        Prop::MinSize { width, height } => w.set_min_size(width, height),
        Prop::Material(m) => w.set_material(m),
        Prop::MenuBar(m) => w.set_menu_bar(&m),
        Prop::AcceptDrops(true) => crate::dnd::install_window(w.root(), w.id()),
        _ => Ok(()),
    }
}

pub(crate) fn set_prop(e: &mut Entry, id: WidgetId, prop: Prop) -> Result<Effect> {
    let prop = if e.extra.is_some() {
        match crate::extra::set_prop(e, id, prop)? {
            Ok(effect) => return Ok(effect),
            Err(p) => p,
        }
    } else {
        prop
    };
    let el = e.element.clone();
    match prop {
        Prop::MaxWidth(px) => xaml::fe(&el)?.SetMaxWidth(if px > 0 { px as f64 } else { f64::INFINITY })?,
        Prop::Opacity(o) => xaml::ui(&el)?.SetOpacity(o.clamp(0.0, 1.0))?,
        Prop::Translation { x, y } => xaml::ui(&el)?.SetTranslation(windows_numerics::Vector3 { x: x as f32, y: y as f32, z: 0.0 })?,
        Prop::TransformOrigin { x, y } => e.origin = (x, y),
        Prop::Scale { x, y } => {
            let f = xaml::fe(&el)?;
            let (w, h) = (f.ActualWidth()?, f.ActualHeight()?);
            let u = xaml::ui(&el)?;
            u.SetCenterPoint(windows_numerics::Vector3 { x: (w * e.origin.0) as f32, y: (h * e.origin.1) as f32, z: 0.0 })?;
            u.SetScale(windows_numerics::Vector3 { x: x as f32, y: y as f32, z: 1.0 })?;
        }
        Prop::StackTransition(t) if e.kind == WidgetKind::Stack => {
            let cc = el.cast::<IContentControl>()?;
            let offsets = match t {
                nativeui_platform::StackTransition::None => None,
                nativeui_platform::StackTransition::Platform => Some((0.0, 40.0)),
                nativeui_platform::StackTransition::Crossfade => Some((0.0, 0.0)),
                nativeui_platform::StackTransition::SlideForward => Some((60.0, 0.0)),
                nativeui_platform::StackTransition::SlideBack => Some((-60.0, 0.0)),
            };
            match offsets {
                Some((h, v)) => {
                    let tr = ContentThemeTransition::new()?;
                    let ti = tr.cast::<IContentThemeTransition>()?;
                    ti.SetHorizontalOffset(h)?;
                    ti.SetVerticalOffset(v)?;
                    cc.SetContentTransitions(&xaml::transitions(&[tr.cast()?])?)?;
                }
                None => cc.SetContentTransitions(None::<&TransitionCollection>)?,
            }
        }
        Prop::ContextMenu(m) => {
            e.context = m;
            if !e.context_hooked && e.kind != WidgetKind::Canvas && e.kind != WidgetKind::ItemList {
                e.context_hooked = true;
                let r = xaml::ui(&el)?.ContextRequested(move |sender, args| {
                    let (Ok(sender), Ok(args)) = (sender.ok(), args.ok()) else { return };
                    let mut p = Point { x: -1.0, y: -1.0 };
                    if !args.TryGetPosition(sender, &mut p).unwrap_or(false) {
                        p = Point { x: -1.0, y: -1.0 };
                    }
                    let (x, y) = (p.x, p.y);
                    let has = crate::backend::with_entry(id, |e| e.context.is_some()).unwrap_or(false);
                    if has {
                        let _ = args.SetHandled(true);
                        crate::backend::post(Box::new(move || crate::backend::canvas_context(id, x, y)));
                    }
                })?;
                e._revokers.push(r);
            }
        }
        Prop::ButtonMenu(m) => e.button_menu = m,
        Prop::Clickable(c) => {
            if c && !e.clickable {
                e.clickable = true;
                let r = xaml::ui(&el)?.Tapped(move |_, _| emit(UiEvent::Clicked(id)))?;
                e._revokers.push(r);
                if let Ok(p) = el.cast::<IPanel>() {
                    if p.Background().is_err() {
                        p.SetBackground(&xaml::transparent()?)?;
                    }
                }
            }
        }
        Prop::Foreground(c) => {
            let brush = c.map(xaml::solid).transpose()?;
            if let Ok(t) = el.cast::<ITextBlock>() {
                match &brush {
                    Some(b) => t.SetForeground(b)?,
                    None => apply_tone(e)?,
                }
            } else if let Ok(i) = el.cast::<IIconElement>() {
                match &brush {
                    Some(b) => i.SetForeground(b)?,
                    None => apply_tone(e)?,
                }
            } else if let Ok(ctl) = el.cast::<IControl>() {
                match &brush {
                    Some(b) => ctl.SetForeground(b)?,
                    None => el.cast::<IDependencyObject>()?.ClearValue(&Control::ForegroundProperty()?)?,
                }
            }
        }
        Prop::Background(c) => {
            let brush = c.map(xaml::solid).transpose()?;
            if let Ok(b) = el.cast::<IBorder>() {
                match &brush {
                    Some(br) => b.SetBackground(br)?,
                    None => el.cast::<IDependencyObject>()?.ClearValue(&Border::BackgroundProperty()?)?,
                }
            } else if let Ok(p) = el.cast::<IPanel>() {
                p.SetBackground(brush.as_ref())?;
            } else if let Ok(ctl) = el.cast::<IControl>() {
                match &brush {
                    Some(br) => ctl.SetBackground(br)?,
                    None => el.cast::<IDependencyObject>()?.ClearValue(&Control::BackgroundProperty()?)?,
                }
            }
        }
        Prop::Border(b) => {
            let (brush, w) = match b {
                Some((c, w)) => (Some(xaml::solid(c)?), w.max(0) as f64),
                None => (None, 0.0),
            };
            if let Ok(bd) = el.cast::<IBorder>() {
                match &brush {
                    Some(br) => {
                        bd.SetBorderBrush(br)?;
                        bd.SetBorderThickness(xaml::uniform(w))?;
                    }
                    None => {
                        let d = el.cast::<IDependencyObject>()?;
                        d.ClearValue(&Border::BorderBrushProperty()?)?;
                        d.ClearValue(&Border::BorderThicknessProperty()?)?;
                    }
                }
            } else if let Ok(g) = el.cast::<IGrid>() {
                g.SetBorderBrush(brush.as_ref())?;
                g.SetBorderThickness(xaml::uniform(w))?;
            } else if let Ok(ctl) = el.cast::<IControl>() {
                if let Some(br) = &brush {
                    ctl.SetBorderBrush(br)?;
                }
                ctl.SetBorderThickness(xaml::uniform(w))?;
            }
        }
        Prop::Text(t) => match e.kind {
            WidgetKind::Button | WidgetKind::Badge => {
                if let Some(l) = &e.label {
                    l.cast::<ITextBlock>()?.SetText(&t)?;
                    if e.kind == WidgetKind::Button {
                        xaml::ui(l)?.SetVisibility(if t.is_empty() {
                            Visibility::Collapsed
                        } else {
                            Visibility::Visible
                        })?;
                    }
                }
            }
            WidgetKind::Label => el.cast::<ITextBlock>()?.SetText(&t)?,
            WidgetKind::LineEdit | WidgetKind::TextEdit => {
                let tb = el.cast::<ITextBox>()?;
                if tb.Text()? != t {
                    remember_echo(id, &t);
                    tb.SetText(&t)?;
                }
            }
            WidgetKind::PasswordField => {
                let p = el.cast::<IPasswordBox>()?;
                if p.Password()? != t {
                    remember_echo(id, &t);
                    p.SetPassword(&t)?;
                }
            }
            WidgetKind::SearchField => {
                let a = el.cast::<IAutoSuggestBox>()?;
                if a.Text()? != t {
                    a.SetText(&t)?;
                }
            }
            // Pas de texte dans une ProgressBar WinUI : info-bulle.
            WidgetKind::ProgressBar => ToolTipService::SetToolTip(&el, &xaml::boxed(&t)?)?,
            _ => {}
        },
        Prop::Placeholder(t) => match e.kind {
            WidgetKind::LineEdit | WidgetKind::TextEdit => {
                el.cast::<ITextBox>()?.SetPlaceholderText(&t)?
            }
            WidgetKind::PasswordField => el.cast::<IPasswordBox>()?.SetPlaceholderText(&t)?,
            WidgetKind::SearchField => el.cast::<IAutoSuggestBox>()?.SetPlaceholderText(&t)?,
            WidgetKind::ComboBox => el.cast::<IComboBox>()?.SetPlaceholderText(&t)?,
            _ => {}
        },
        Prop::Tooltip(t) => {
            if t.is_empty() {
                el.cast::<IDependencyObject>()?
                    .ClearValue(&ToolTipService::ToolTipProperty()?)?;
            } else {
                ToolTipService::SetToolTip(&el, &xaml::boxed(&t)?)?;
            }
        }
        Prop::Icon(icon) => {
            let target = if e.kind == WidgetKind::Button {
                e.icon.clone()
            } else {
                el.cast::<FontIcon>().ok()
            };
            if let Some(i) = target {
                i.cast::<IFontIcon>()?
                    .SetGlyph(&crate::look::glyph(icon).to_string())?;
                xaml::ui(&i)?.SetVisibility(Visibility::Visible)?;
            }
        }
        Prop::IconSize(px) => {
            let target = if e.kind == WidgetKind::Button {
                e.icon.clone()
            } else {
                el.cast::<FontIcon>().ok()
            };
            if let Some(i) = target {
                i.cast::<IFontIcon>()?.SetFontSize(px as f64)?;
            }
        }
        Prop::Value(v) => {
            if e.kind == WidgetKind::ProgressBar {
                el.cast::<IRangeBase>()?.SetValue(v.clamp(0.0, 1.0))?;
            }
        }
        Prop::Checked(c) => match e.kind {
            WidgetKind::Switch => {
                let t = el.cast::<IToggleSwitch>()?;
                if t.IsOn()? != c {
                    t.SetIsOn(c)?;
                }
            }
            WidgetKind::Button => {
                e.checked = c;
                apply_button_style(e)?;
            }
            _ => {}
        },
        Prop::Visible(v) => {
            let u = xaml::ui(&el)?;
            let want = if v { Visibility::Visible } else { Visibility::Collapsed };
            if u.Visibility()? != want {
                u.SetVisibility(want)?;
                // L'espacement d'une boîte saute les enfants masqués.
                return Ok(Effect::LayoutParent);
            }
        }
        Prop::Enabled(v) => match el.cast::<IControl>() {
            Ok(c) => c.SetIsEnabled(v)?,
            Err(_) => {
                let u = xaml::ui(&el)?;
                u.SetIsHitTestVisible(v)?;
                u.SetOpacity(if v { 1.0 } else { 0.45 })?;
            }
        },
        Prop::Spacing(s) => {
            if let Some(h) = &e.host {
                let g = h.cast::<IGrid>()?;
                g.SetRowSpacing(s.max(0) as f64)?;
                g.SetColumnSpacing(s.max(0) as f64)?;
            }
        }
        Prop::RowSpacing(s) => {
            if let Some(h) = &e.host {
                h.cast::<IGrid>()?.SetRowSpacing(s.max(0) as f64)?;
            }
        }
        Prop::ColumnSpacing(s) => {
            if let Some(h) = &e.host {
                h.cast::<IGrid>()?.SetColumnSpacing(s.max(0) as f64)?;
            }
        }
        // Listes vivantes : apparition / disparition et glissement des voisins
        // Fluent (les mêmes transitions que ListView).
        Prop::AnimatedChildren(a) => {
            if let Some(h) = &e.host {
                let p = h.cast::<IPanel>()?;
                if a {
                    let list = [
                        AddDeleteThemeTransition::new()?.cast::<Transition>()?,
                        RepositionThemeTransition::new()?.cast::<Transition>()?,
                    ];
                    p.SetChildrenTransitions(&xaml::transitions(&list)?)?;
                } else {
                    p.SetChildrenTransitions(None::<&TransitionCollection>)?;
                }
            }
        }
        Prop::Homogeneous(h) => {
            e.homogeneous = h;
            return Ok(Effect::RelayoutSelf);
        }
        Prop::Margins(m) => xaml::fe(&el)?.SetMargin(xaml::thickness(m))?,
        Prop::Padding(m) => {
            let t = xaml::thickness(m);
            if let Ok(b) = el.cast::<IBorder>() {
                b.SetPadding(t)?;
            } else if let Ok(c) = el.cast::<IControl>() {
                c.SetPadding(t)?;
            } else if let Ok(g) = el.cast::<IGrid>() {
                g.SetPadding(t)?;
            }
        }
        Prop::HExpand(v) => {
            e.hints.hexpand = Some(v);
            return Ok(Effect::RelayoutParent);
        }
        Prop::VExpand(v) => {
            e.hints.vexpand = Some(v);
            return Ok(Effect::RelayoutParent);
        }
        Prop::HAlign(a) => {
            e.hints.halign = a;
            apply_alignment(e)?;
            if e.kind == WidgetKind::Label {
                el.cast::<ITextBlock>()?.SetTextAlignment(match a {
                    Align::Center => TextAlignment::Center,
                    Align::End => TextAlignment::Right,
                    _ => TextAlignment::Left,
                })?;
            }
        }
        Prop::VAlign(a) => {
            e.hints.valign = a;
            apply_alignment(e)?;
        }
        Prop::MinSize { width, height } => {
            let f = xaml::fe(&el)?;
            f.SetMinWidth(width.max(0) as f64)?;
            f.SetMinHeight(height.max(0) as f64)?;
        }
        Prop::GridCell {
            row,
            column,
            row_span,
            column_span,
        } => {
            e.hints.cell = (
                row.max(0),
                column.max(0),
                row_span.max(1),
                column_span.max(1),
            );
            return Ok(Effect::RelayoutParent);
        }
        Prop::CurrentPage(i) if e.kind == WidgetKind::TabView => {
            e.current_page = i;
            workbench::select_tab(&el, i)?;
        }
        Prop::CurrentPage(i) => {
            e.current_page = i;
            return Ok(Effect::RelayoutSelf);
        }
        Prop::Tabs(tabs) => workbench::set_tabs(&e.tab_items, &tabs)?,
        Prop::SplitPosition(px) => {
            if let (Some(info), Some(g)) = (&e.split, &e.host) {
                info.size.store(px, std::sync::atomic::Ordering::Relaxed);
                workbench::apply_tracks(g, e.orientation == Orientation::Horizontal, info.keep(), px)?;
            }
        }
        Prop::SplitKeep(keep) => {
            if let (Some(info), Some(g)) = (&e.split, &e.host) {
                info.set_keep(keep);
                let px = info.size.load(std::sync::atomic::Ordering::Relaxed);
                workbench::apply_tracks(g, e.orientation == Orientation::Horizontal, keep, px)?;
            }
        }
        Prop::Framed(f) if e.kind == WidgetKind::TextEdit => {
            // Éditeur plein volet : ni bordure ni coins arrondis du TextBox.
            let c = el.cast::<IControl>()?;
            c.SetBorderThickness(xaml::uniform(if f { 1.0 } else { 0.0 }))?;
            c.SetCornerRadius(xaml::corner(if f { 4.0 } else { 0.0 }))?;
            xaml::fe(&el)?.SetMinHeight(if f { 80.0 } else { 0.0 })?;
        }
        Prop::TextStyle(s) => match e.kind {
            WidgetKind::Label | WidgetKind::RichText => {
                e.text_style = s;
                apply_text_style(e)?;
            }
            WidgetKind::TextEdit | WidgetKind::LineEdit if s == TextStyle::Monospace => {
                el.cast::<IControl>()?
                    .SetFontFamily(&xaml::font_family("Cascadia Mono, Consolas")?)?;
            }
            _ => {}
        },
        Prop::Tone(t) => {
            e.tone = t;
            apply_tone(e)?;
        }
        Prop::ButtonStyle(s) => {
            if e.kind == WidgetKind::Button {
                e.button_style = s;
                apply_button_style(e)?;
                if let Some(content) = el
                    .cast::<IContentControl>()?
                    .Content()
                    .ok()
                    .and_then(|c| c.cast::<IFrameworkElement>().ok())
                {
                    content.SetHorizontalAlignment(if s == ButtonStyle::Flat {
                        HorizontalAlignment::Left
                    } else {
                        HorizontalAlignment::Center
                    })?;
                }
            }
        }
        Prop::Material(m) => {
            if e.kind == WidgetKind::Card {
                xaml::set_style(
                    &el,
                    Some(match m {
                        NativeMaterial::Acrylic => "Nui.Card.Acrylic",
                        NativeMaterial::Mica | NativeMaterial::MicaAlt => "Nui.Card.Clear",
                        _ => "Nui.Card",
                    }),
                )?;
            }
        }
        Prop::Tint(c) => {
            if let Ok(b) = el.cast::<IBorder>() {
                match c {
                    Some(c) => b.SetBackground(&xaml::solid(c)?)?,
                    None => el
                        .cast::<IDependencyObject>()?
                        .ClearValue(&Border::BackgroundProperty()?)?,
                }
            }
        }
        Prop::ImageCover(v) if e.kind == WidgetKind::Image => {
            inner_image(&el)?.SetStretch(if v { Stretch::UniformToFill } else { Stretch::Uniform })?;
        }
        Prop::CornerRadius(r) => {
            let cr = xaml::corner(r as f64);
            if let Ok(b) = el.cast::<IBorder>() {
                b.SetCornerRadius(cr)?;
            } else if let Ok(c) = el.cast::<IControl>() {
                c.SetCornerRadius(cr)?;
            } else if let Ok(g) = el.cast::<IGrid>() {
                g.SetCornerRadius(cr)?;
            }
        }
        Prop::Wrap(v) if e.kind == WidgetKind::TextEdit => {
            let tb = el.cast::<ITextBox>()?;
            tb.SetTextWrapping(if v { TextWrapping::Wrap } else { TextWrapping::NoWrap })?;
            ScrollViewer::SetHorizontalScrollBarVisibility(
                &el.cast::<DependencyObject>()?,
                if v { ScrollBarVisibility::Disabled } else { ScrollBarVisibility::Auto },
            )?;
        }
        Prop::Spans(spans) if e.kind == WidgetKind::RichText => set_rich_spans(e, &spans)?,
        Prop::Selectable(v) => {
            e.rich_selectable = v;
            if let Some(t) = e.label.as_ref().filter(|_| e.kind == WidgetKind::RichText) {
                t.cast::<ITextBlock>()?.SetIsTextSelectionEnabled(v)?;
            } else if let Ok(t) = el.cast::<ITextBlock>() {
                t.SetIsTextSelectionEnabled(v)?;
            }
        }
        Prop::Wrap(v) if e.kind == WidgetKind::RichText => {
            e.rich_wrap = v;
            if let Some(t) = &e.label {
                t.cast::<ITextBlock>()?.SetTextWrapping(if v { TextWrapping::Wrap } else { TextWrapping::NoWrap })?;
            }
        }
        Prop::Wrap(v) => {
            if let Ok(t) = el.cast::<ITextBlock>() {
                t.SetTextWrapping(if v {
                    TextWrapping::WrapWholeWords
                } else {
                    TextWrapping::NoWrap
                })?;
            }
        }
        Prop::StyleClass(c) => {
            if xaml::style(&c).is_some() {
                xaml::set_style(&el, Some(&c))?;
            }
        }
        Prop::Items(items) => set_items(e, &items)?,
        Prop::ListItems(items) => set_list_items(&el, &items)?,
        Prop::SelectedIndex(i) => set_selected(e.kind, &el, i)?,
        Prop::ImageData(img) => set_image(&el, img.as_ref())?,
        Prop::DrawOps(ops) => {
            if let Some(c) = &e.canvas {
                c.set_ops(&ops)?;
            }
        }
        Prop::CanvasFont(f) => {
            if let Some(c) = &e.canvas {
                c.set_font(id, f)?;
            }
        }
        Prop::Cursor(shape) => {
            if let Some(c) = &e.canvas {
                c.set_cursor(shape);
            }
        }
        Prop::CapturedShortcuts(list) => {
            if let Some(c) = &e.canvas {
                c.set_captured(list);
            }
        }
        Prop::PopupMenu { menu, x, y } => {
            if let Ok(u) = el.cast::<UIElement>() {
                crate::system::popup_menu(&u, id, &menu, x, y)?;
            }
        }
        Prop::AcceptDrops(true) if !e.drops => {
            e.drops = true;
            let list = el.cast::<ListView>().ok();
            let r = crate::dnd::install(&el, id, list.as_ref())?;
            e._revokers.extend(r);
        }
        Prop::FollowEnd(true) if !e.follows => {
            if let Some(s) = e.scroll.clone() {
                e.follows = true;
                let r = crate::dnd::follow_end(&s)?;
                e._revokers.extend(r);
            }
        }
        Prop::Compact(on) if e.kind == WidgetKind::Window => {
            if on {
                crate::backend::install_compact_density();
            }
        }
        Prop::Compact(on) if e.kind == WidgetKind::Button => {
            // Bouton de barre d'état : petit, aligné sur le texte.
            let c = el.cast::<IControl>()?;
            c.SetPadding(if on { Thickness { left: 6.0, top: 1.0, right: 6.0, bottom: 1.0 } } else { Thickness { left: 11.0, top: 5.0, right: 11.0, bottom: 6.0 } })?;
            c.SetFontSize(if on { 12.0 } else { 14.0 })?;
            xaml::fe(&el)?.SetMinHeight(0.0)?;
        }
        Prop::Compact(on) => {
            if let Ok(ic) = el.cast::<IItemsControl>() {
                match on.then(|| xaml::style("Nui.ListItem.Compact")).flatten() {
                    Some(st) => ic.SetItemContainerStyle(&st)?,
                    None => ic.SetItemContainerStyle(None::<&Style>)?,
                }
            }
        }
        Prop::Focus => match &e.canvas {
            Some(c) => c.focus()?,
            None => {
                if let Ok(u) = el.cast::<IUIElement>() {
                    let _ = u.Focus(FocusState::Programmatic);
                }
            }
        },
        // Propriétés de fenêtre : voir `set_window_prop`.
        _ => {}
    }
    Ok(Effect::None)
}

fn set_items(e: &Entry, items: &[String]) -> Result<()> {
    match e.kind {
        WidgetKind::ComboBox => {
            let v = xaml::items(&e.element)?;
            v.Clear()?;
            for s in items {
                v.Append(&xaml::boxed(s)?)?;
            }
        }
        WidgetKind::Segmented => {
            let v: IVector<SelectorBarItem> = e.element.cast::<ISelectorBar>()?.Items()?.cast()?;
            v.Clear()?;
            for s in items {
                let it = SelectorBarItem::new()?;
                it.cast::<ISelectorBarItem>()?.SetText(s)?;
                v.Append(&it)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn set_list_items(el: &UIElement, items: &[ListItem]) -> Result<()> {
    let Ok(sel) = el.cast::<ISelector>() else {
        return Ok(());
    };
    let selected = sel.SelectedIndex()?;
    let v = xaml::items(el)?;
    v.Clear()?;
    for (n, it) in items.iter().enumerate() {
        let row = StackPanel::new()?;
        // Repère de ligne pour les menus contextuels (`system::row_of`).
        xaml::fe(&row)?.SetName(&format!("nuirow-{n}"))?;
        let sp = row.cast::<IStackPanel>()?;
        sp.SetOrientation(crate::bindings::Orientation::Horizontal)?;
        sp.SetSpacing(12.0)?;
        xaml::fe(&row)?.SetMargin(Thickness {
            left: it.indent as f64 * 16.0,
            top: 2.0,
            right: 0.0,
            bottom: 2.0,
        })?;
        if let Some(icon) = it.icon {
            let i = xaml::icon(crate::look::glyph(icon), 16.0)?;
            xaml::fe(&i)?.SetVerticalAlignment(VerticalAlignment::Center)?;
            if let Some(c) = it.tint {
                i.cast::<crate::bindings::IIconElement>()?.SetForeground(&xaml::solid(c)?)?;
            }
            xaml::append(&row, &i)?;
        }
        let col = StackPanel::new()?;
        let t = xaml::text_block(&it.title)?;
        xaml::set_style(&t, Some(&style::text_key(TextStyle::Body, Tone::Neutral)))?;
        xaml::append(&col, &t)?;
        if let Some(s) = &it.subtitle {
            let st = xaml::text_block(s)?;
            xaml::set_style(&st, Some(&style::text_key(TextStyle::Caption, Tone::Dim)))?;
            xaml::append(&col, &st)?;
        }
        xaml::append(&row, &col)?;
        v.Append(&row.cast::<IInspectable>()?)?;
    }
    if selected >= 0 && (selected as usize) < items.len() {
        sel.SetSelectedIndex(selected)?;
    }
    Ok(())
}

fn set_selected(kind: WidgetKind, el: &UIElement, index: Option<usize>) -> Result<()> {
    match kind {
        WidgetKind::ComboBox | WidgetKind::ItemList => {
            el.cast::<ISelector>()?
                .SetSelectedIndex(index.map(|i| i as i32).unwrap_or(-1))?;
        }
        WidgetKind::Segmented => {
            let bar = el.cast::<ISelectorBar>()?;
            let items: IVector<SelectorBarItem> = bar.Items()?.cast()?;
            match index.filter(|i| (*i as u32) < items.Size().unwrap_or(0)) {
                Some(i) => bar.SetSelectedItem(&items.GetAt(i as u32)?)?,
                None => bar.SetSelectedItem(None::<&SelectorBarItem>)?,
            }
        }
        _ => {}
    }
    Ok(())
}

/// `Image` d'un `WidgetKind::Image` (dans son `Border`).
fn inner_image(el: &UIElement) -> Result<IImage> {
    match el.cast::<IBorder>() {
        Ok(b) => b.Child()?.cast::<IImage>(),
        Err(_) => el.cast::<IImage>(),
    }
}

fn set_image(el: &UIElement, img: Option<&ImageData>) -> Result<()> {
    let image = inner_image(el)?;
    let Some(img) = img else {
        return image.SetSource(None::<&ImageSource>);
    };
    // SoftwareBitmap attend du BGRA8 prémultiplié.
    let mut bgra = Vec::with_capacity(img.rgba.len());
    for p in img.rgba.chunks_exact(4) {
        let a = p[3] as u32;
        let pm = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        bgra.extend_from_slice(&[pm(p[2]), pm(p[1]), pm(p[0]), p[3]]);
    }
    let buffer = CryptographicBuffer::CreateFromByteArray(&bgra)?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        img.width as i32,
        img.height as i32,
        BitmapAlphaMode::Premultiplied,
    )?;
    let source = SoftwareBitmapSource::new()?;
    // Opération asynchrone : l'image s'affiche dès qu'elle est prête.
    let _pending = source
        .cast::<ISoftwareBitmapSource>()?
        .SetBitmapAsync(&bitmap)?;
    image.SetSource(&source.cast::<ImageSource>()?)
}

// ── Mise en page ────────────────────────────────────────────────────────

/// Expansion effective (explicite, sinon héritée des enfants comme GTK).
fn expands(entries: &HashMap<WidgetId, Entry>, id: WidgetId, horizontal: bool) -> bool {
    let Some(e) = entries.get(&id) else {
        return false;
    };
    let own = if horizontal {
        e.hints.hexpand
    } else {
        e.hints.vexpand
    };
    match own {
        Some(v) => v,
        None => e.children.iter().any(|c| expands(entries, *c, horizontal)),
    }
}

/// Recalcule la mise en page de `id` puis de ses ancêtres (l'expansion
/// d'un enfant peut changer celle de tous ses parents).
pub(crate) fn relayout_from(
    entries: &HashMap<WidgetId, Entry>,
    mut id: Option<WidgetId>,
) -> Result<()> {
    while let Some(i) = id {
        layout(entries, i)?;
        id = entries.get(&i).and_then(|e| e.parent);
    }
    Ok(())
}

pub(crate) fn layout_one(entries: &HashMap<WidgetId, Entry>, id: WidgetId) -> Result<()> {
    layout(entries, id)
}

fn tracks(len: impl Iterator<Item = GridLength>, rows: bool, grid: &Grid) -> Result<()> {
    let g = grid.cast::<IGrid>()?;
    if rows {
        let v: IVector<RowDefinition> = g.RowDefinitions()?.cast()?;
        v.Clear()?;
        for l in len {
            let d = RowDefinition::new()?;
            d.cast::<IRowDefinition>()?.SetHeight(l)?;
            v.Append(&d)?;
        }
    } else {
        let v: IVector<ColumnDefinition> = g.ColumnDefinitions()?.cast()?;
        v.Clear()?;
        for l in len {
            let d = ColumnDefinition::new()?;
            d.cast::<IColumnDefinition>()?.SetWidth(l)?;
            v.Append(&d)?;
        }
    }
    Ok(())
}

fn layout(entries: &HashMap<WidgetId, Entry>, id: WidgetId) -> Result<()> {
    let Some(e) = entries.get(&id) else {
        return Ok(());
    };
    // La pile de pages n'a pas de grille hôte : son contenu est la page courante.
    if e.kind == WidgetKind::Stack {
        let cc = e.element.cast::<IContentControl>()?;
        let page = e
            .children
            .get(e.current_page)
            .and_then(|c| entries.get(c))
            .map(|ce| ce.element.clone());
        let current = cc.Content().ok();
        match (&page, &current) {
            // Même page : ne pas rejouer la transition.
            (Some(p), Some(c)) if xaml::same(p, c) => {}
            (Some(p), _) => cc.SetContent(p)?,
            (None, Some(_)) => cc.SetContent(None::<&IInspectable>)?,
            (None, None) => {}
        }
        return Ok(());
    }
    let Some(host) = &e.host else { return Ok(()) };
    match e.kind {
        WidgetKind::Box(_) | WidgetKind::Card => {
            let horizontal = e.orientation == Orientation::Horizontal;
            // Les enfants masqués partagent la piste d'un voisin visible :
            // l'espacement de la grille ne s'applique qu'entre enfants
            // affichés (comme GTK et AppKit).
            let shown: Vec<bool> = e
                .children
                .iter()
                .map(|c| {
                    entries
                        .get(c)
                        .and_then(|ce| xaml::ui(&ce.element).and_then(|u| u.Visibility()).ok())
                        .map(|v| v == Visibility::Visible)
                        .unwrap_or(true)
                })
                .collect();
            let mut slots = Vec::with_capacity(e.children.len());
            let mut next = 0i32;
            for s in &shown {
                if *s {
                    slots.push(next);
                    next += 1;
                } else {
                    slots.push(-1);
                }
            }
            let tracks_n = next.max(1);
            for s in slots.iter_mut() {
                if *s < 0 {
                    *s = 0;
                }
            }
            let main: Vec<GridLength> = e
                .children
                .iter()
                .zip(shown.iter())
                .filter(|(_, s)| **s)
                .map(|(c, _)| c)
                .map(|c| {
                    if e.homogeneous || expands(entries, *c, horizontal) {
                        xaml::star(1.0)
                    } else {
                        xaml::auto()
                    }
                })
                .collect();
            let main = if main.is_empty() { vec![xaml::auto(); tracks_n as usize] } else { main };
            tracks(main.into_iter(), !horizontal, host)?;
            tracks(std::iter::once(xaml::star(1.0)), horizontal, host)?;
            for (i, c) in e.children.iter().enumerate() {
                let Some(ce) = entries.get(c) else { continue };
                let slot = slots[i];
                let (row, col) = if horizontal {
                    (0, slot)
                } else {
                    (slot, 0)
                };
                Grid::SetRow(&ce.element.cast::<FrameworkElement>()?, row)?;
                Grid::SetColumn(&ce.element.cast::<FrameworkElement>()?, col)?;
                Grid::SetRowSpan(&ce.element.cast::<FrameworkElement>()?, 1)?;
                Grid::SetColumnSpan(&ce.element.cast::<FrameworkElement>()?, 1)?;
            }
        }
        WidgetKind::Grid => {
            let (mut rows, mut cols) = (1usize, 1usize);
            for c in &e.children {
                if let Some(ce) = entries.get(c) {
                    let (r, col, rs, cs) = ce.hints.cell;
                    rows = rows.max((r + rs) as usize);
                    cols = cols.max((col + cs) as usize);
                }
            }
            let mut col_star = vec![e.homogeneous; cols];
            let mut row_star = vec![e.homogeneous; rows];
            for c in &e.children {
                if let Some(ce) = entries.get(c) {
                    let (r, col, rs, cs) = ce.hints.cell;
                    if expands(entries, *c, true) {
                        for s in &mut col_star[col as usize..(col + cs) as usize] {
                            *s = true;
                        }
                    }
                    if expands(entries, *c, false) {
                        for s in &mut row_star[r as usize..(r + rs) as usize] {
                            *s = true;
                        }
                    }
                }
            }
            let len = |s: &bool| if *s { xaml::star(1.0) } else { xaml::auto() };
            tracks(row_star.iter().map(len), true, host)?;
            tracks(col_star.iter().map(len), false, host)?;
            for c in &e.children {
                if let Some(ce) = entries.get(c) {
                    let (r, col, rs, cs) = ce.hints.cell;
                    Grid::SetRow(&ce.element.cast::<FrameworkElement>()?, r)?;
                    Grid::SetColumn(&ce.element.cast::<FrameworkElement>()?, col)?;
                    Grid::SetRowSpan(&ce.element.cast::<FrameworkElement>()?, rs)?;
                    Grid::SetColumnSpan(&ce.element.cast::<FrameworkElement>()?, cs)?;
                }
            }
        }
        WidgetKind::Flow => {
            let list: Vec<UIElement> = e.children.iter().filter_map(|c| entries.get(c)).map(|c| c.element.clone()).collect();
            crate::extra::flow_children(e, list);
        }
        WidgetKind::Splitter(_) => {
            let horizontal = e.orientation == Orientation::Horizontal;
            for (i, c) in e.children.iter().take(2).enumerate() {
                let Some(ce) = entries.get(c) else { continue };
                let f = ce.element.cast::<FrameworkElement>()?;
                let slot = if i == 0 { 0 } else { 2 };
                Grid::SetRow(&f, if horizontal { 0 } else { slot })?;
                Grid::SetColumn(&f, if horizontal { slot } else { 0 })?;
                Grid::SetRowSpan(&f, 1)?;
                Grid::SetColumnSpan(&f, 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}
