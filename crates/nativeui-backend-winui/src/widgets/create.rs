//! Création des contrôles WinUI pour chaque `WidgetKind` et styles de texte,
//! de badge, de bouton et de ton.

use super::*;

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
            // Un bouton ne tire pas son nom d'un contenu composé : sans ce lien,
            // le Narrateur lirait « bouton », sans son texte.
            AutomationProperties::SetLabeledBy(&b.cast::<UIElement>()?, &label.cast::<UIElement>()?)?;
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
            let i = Image::new()?;
            i.cast::<IImage>()?.SetStretch(Stretch::Uniform)?;
            Entry::new(kind, i)?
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
        WidgetKind::Native => Entry::new(kind, Border::new()?)?,
        WidgetKind::Spacer => Entry::new(kind, Border::new()?)?,
        WidgetKind::Splitter(o) => {
            let (g, info, rv) = workbench::splitter(o, id)?;
            workbench::apply_tracks(&g, o == Orientation::Horizontal, info.keep(), info.size.load(std::sync::atomic::Ordering::Relaxed), None)?;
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
pub(crate) fn on_enter(el: &impl Interface, id: WidgetId) -> Result<EventRevoker> {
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

pub(crate) fn apply_alignment(e: &Entry) -> Result<()> {
    if e.kind == WidgetKind::Separator {
        return Ok(());
    }
    let f = xaml::fe(&e.element)?;
    f.SetHorizontalAlignment(xaml::halign(e.hints.halign))?;
    f.SetVerticalAlignment(xaml::valign(e.hints.valign))
}

// ── Styles ──────────────────────────────────────────────────────────────

pub(crate) fn apply_text_style(e: &Entry) -> Result<()> {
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
pub(crate) fn mono_family() -> String {
    match nativeui_platform::look().mono_font {
        Some(name) => crate::look::family(&name, "Cascadia Mono, Consolas"),
        None => "Cascadia Mono, Consolas".to_string(),
    }
}

/// Remplace le `TextBlock` d'un texte riche (XAML de `rich.rs`).
pub(crate) fn set_rich_spans(e: &mut Entry, spans: &[nativeui_platform::TextSpan]) -> Result<()> {
    let xml = crate::rich::text_block(spans, &mono_family(), e.rich_wrap, e.rich_selectable);
    let t: TextBlock = XamlReader::Load(&xml)?.cast()?;
    e.element.cast::<IBorder>()?.SetChild(&t)?;
    e.label = Some(t);
    apply_text_style(e)
}

pub(crate) fn apply_badge_style(e: &Entry) -> Result<()> {
    let (border, text) = style::badge_keys(e.tone);
    xaml::set_style(&e.element, Some(&border))?;
    if let Some(l) = &e.label {
        xaml::set_style(l, Some(&text))?;
    }
    Ok(())
}

pub(crate) fn apply_button_style(e: &Entry) -> Result<()> {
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

pub(crate) fn apply_tone(e: &Entry) -> Result<()> {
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
