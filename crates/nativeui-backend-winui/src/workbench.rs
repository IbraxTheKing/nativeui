//! Widgets d'atelier WinUI : volets scindés, onglets de documents (`TabView`)
//! et barre de menus (`MenuBar`).
//!
//! WinUI 3 n'a pas de contrôle « splitter » (celui du Community Toolkit
//! n'est pas dans le SDK) : le volet scindé est une `Grid` à trois pistes
//! — volet, poignée de 5 px avec un trait `Nui.Divider`, volet — et la
//! poignée suit le pointeur (capture, curseur de redimensionnement).

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

use windows_collections::IVector;
use windows_core::{EventRevoker, IInspectable, Interface, Result};

use nativeui_platform::{
    Key, Menu, MenuEntry, Orientation, Shortcut, SplitPane, TabItem, UiEvent, WidgetId,
};

use crate::bindings::*;
use crate::{emit, xaml};

const HANDLE: f64 = 5.0;

/// État partagé entre l'entrée et les gestionnaires de pointeur.
pub(crate) struct SplitInfo {
    keep_end: Arc<AtomicBool>,
    pub size: Arc<AtomicI32>,
}

impl SplitInfo {
    pub fn keep(&self) -> SplitPane {
        if self.keep_end.load(Ordering::Relaxed) {
            SplitPane::End
        } else {
            SplitPane::Start
        }
    }

    pub fn set_keep(&self, keep: SplitPane) {
        self.keep_end
            .store(keep == SplitPane::End, Ordering::Relaxed);
    }
}

pub(crate) fn pixel(v: f64) -> GridLength {
    GridLength {
        value: v,
        grid_unit_type: GridUnitType::Pixel,
    }
}

/// Pistes (début, poignée, fin) selon le volet gardé.
pub(crate) fn split_tracks(keep: SplitPane, size: i32) -> [GridLength; 3] {
    let size = pixel(size.max(0) as f64);
    match keep {
        SplitPane::Start => [size, pixel(HANDLE), xaml::star(1.0)],
        SplitPane::End => [xaml::star(1.0), pixel(HANDLE), size],
    }
}

/// Crée la grille du volet scindé et sa poignée ; renvoie (grille, état,
/// gestionnaires).
pub(crate) fn splitter(
    o: Orientation,
    id: WidgetId,
) -> Result<(Grid, SplitInfo, Vec<EventRevoker>)> {
    let horizontal = o == Orientation::Horizontal;
    let grid = Grid::new()?;
    let size = Arc::new(AtomicI32::new(240));

    let handle = Grid::new()?;
    handle
        .cast::<IPanel>()?
        .SetBackground(&xaml::transparent()?)?;
    let line = Border::new()?;
    xaml::set_style(&line, Some("Nui.Divider"))?;
    let lf = xaml::fe(&line)?;
    if horizontal {
        lf.SetWidth(1.0)?;
        lf.SetHorizontalAlignment(HorizontalAlignment::Center)?;
        lf.SetVerticalAlignment(VerticalAlignment::Stretch)?;
        Grid::SetColumn(&handle, 1)?;
    } else {
        lf.SetHeight(1.0)?;
        lf.SetVerticalAlignment(VerticalAlignment::Center)?;
        lf.SetHorizontalAlignment(HorizontalAlignment::Stretch)?;
        Grid::SetRow(&handle, 1)?;
    }
    xaml::append(&handle, &line)?;
    // Curseur ↔ / ↕ : propriété protégée de UIElement, accessible par QI.
    if let Ok(p) = handle.cast::<IUIElementProtected>() {
        let shape = if horizontal {
            InputSystemCursorShape::SizeWestEast
        } else {
            InputSystemCursorShape::SizeNorthSouth
        };
        if let Ok(c) = InputSystemCursor::Create(shape) {
            let _ = p.SetProtectedCursor(&c);
        }
    }
    xaml::append(&grid, &handle)?;

    let dragging = Arc::new(AtomicBool::new(false));
    let keep_end = Arc::new(AtomicBool::new(false));
    let ui = xaml::ui(&handle)?;
    let mut rv = Vec::new();

    let d = dragging.clone();
    rv.push(ui.PointerPressed(move |sender, args| {
        let (Some(s), Some(a)) = (sender.ok().ok(), args.ok().ok()) else {
            return;
        };
        if let (Ok(ui), Ok(p)) = (
            s.cast::<IUIElement>(),
            a.cast::<IPointerRoutedEventArgs>()
                .and_then(|a| a.Pointer()),
        ) {
            if ui.CapturePointer(&p).unwrap_or(false) {
                d.store(true, Ordering::Relaxed);
                let _ = a
                    .cast::<IPointerRoutedEventArgs>()
                    .and_then(|a| a.SetHandled(true));
            }
        }
    })?);

    let (d, sz, ke) = (dragging.clone(), size.clone(), keep_end.clone());
    rv.push(ui.PointerMoved(move |sender, args| {
        if !d.load(Ordering::Relaxed) {
            return;
        }
        let (Some(s), Some(a)) = (sender.ok().ok(), args.ok().ok()) else {
            return;
        };
        let _ = (|| -> Result<()> {
            let handle = s.cast::<IFrameworkElement>()?;
            let grid: Grid = handle.Parent()?.cast()?;
            let gf = xaml::fe(&grid)?;
            let pt = a
                .cast::<IPointerRoutedEventArgs>()?
                .GetCurrentPoint(&grid)?
                .cast::<IPointerPoint>()?
                .Position()?;
            let (pos, total) = if horizontal {
                (pt.x as f64, gf.ActualWidth()?)
            } else {
                (pt.y as f64, gf.ActualHeight()?)
            };
            let start = (pos - HANDLE / 2.0).clamp(0.0, (total - HANDLE).max(0.0));
            let kept = if ke.load(Ordering::Relaxed) {
                total - HANDLE - start
            } else {
                start
            };
            let kept = kept.max(0.0).round() as i32;
            sz.store(kept, Ordering::Relaxed);
            let keep = if ke.load(Ordering::Relaxed) {
                SplitPane::End
            } else {
                SplitPane::Start
            };
            apply_tracks(&grid, horizontal, keep, kept)
        })();
    })?);

    let (d, sz) = (dragging, size.clone());
    let release = move |sender: windows_core::Ref<IInspectable>,
                        args: windows_core::Ref<PointerRoutedEventArgs>| {
        if !d.swap(false, Ordering::Relaxed) {
            return;
        }
        if let (Some(s), Some(a)) = (sender.ok().ok(), args.ok().ok()) {
            if let (Ok(ui), Ok(p)) = (
                s.cast::<IUIElement>(),
                a.cast::<IPointerRoutedEventArgs>()
                    .and_then(|a| a.Pointer()),
            ) {
                let _ = ui.ReleasePointerCapture(&p);
            }
        }
        emit(UiEvent::SplitMoved(id, sz.load(Ordering::Relaxed)));
    };
    let release2 = release.clone();
    rv.push(ui.PointerReleased(release)?);
    rv.push(ui.PointerCaptureLost(release2)?);

    Ok((grid, SplitInfo { keep_end, size }, rv))
}

pub(crate) fn apply_tracks(
    grid: &Grid,
    horizontal: bool,
    keep: SplitPane,
    size: i32,
) -> Result<()> {
    let g = grid.cast::<IGrid>()?;
    let t = split_tracks(keep, size);
    if horizontal {
        let v: IVector<ColumnDefinition> = g.ColumnDefinitions()?.cast()?;
        if v.Size()? != 3 {
            v.Clear()?;
            for _ in 0..3 {
                v.Append(&ColumnDefinition::new()?)?;
            }
        }
        for (i, l) in t.into_iter().enumerate() {
            v.GetAt(i as u32)?
                .cast::<IColumnDefinition>()?
                .SetWidth(l)?;
        }
    } else {
        let v: IVector<RowDefinition> = g.RowDefinitions()?.cast()?;
        if v.Size()? != 3 {
            v.Clear()?;
            for _ in 0..3 {
                v.Append(&RowDefinition::new()?)?;
            }
        }
        for (i, l) in t.into_iter().enumerate() {
            v.GetAt(i as u32)?.cast::<IRowDefinition>()?.SetHeight(l)?;
        }
    }
    Ok(())
}

// ── Onglets ─────────────────────────────────────────────────────────────

pub(crate) fn tab_view(id: WidgetId) -> Result<(TabView, Vec<EventRevoker>)> {
    let t = TabView::new()?;
    let tv = t.cast::<ITabView>()?;
    tv.SetIsAddTabButtonVisible(false)?;
    tv.SetTabWidthMode(TabViewWidthMode::SizeToContent)?;
    tv.SetCanDragTabs(false)?;
    tv.SetCanReorderTabs(false)?;
    let mut rv = Vec::new();
    rv.push(tv.SelectionChanged(move |sender, _| {
        if crate::applying() {
            return;
        }
        if let Some(Ok(i)) = sender
            .ok()
            .ok()
            .map(|s| s.cast::<ITabView>().and_then(|t| t.SelectedIndex()))
        {
            if i >= 0 {
                emit(UiEvent::SelectionChanged(id, Some(i as usize)));
            }
        }
    })?);
    rv.push(tv.TabCloseRequested(move |sender, args| {
        let _ = (|| -> Result<()> {
            let (Some(s), Some(a)) = (sender.ok().ok(), args.ok().ok()) else {
                return Ok(());
            };
            let tab = a.cast::<ITabViewTabCloseRequestedEventArgs>()?.Tab()?;
            let items = s.cast::<ITabView>()?.TabItems()?;
            let mut index = 0u32;
            if items.IndexOf(&tab.cast::<IInspectable>()?, &mut index)? {
                emit(UiEvent::TabCloseRequested(id, index as usize));
            }
            Ok(())
        })();
    })?);
    Ok((t, rv))
}

pub(crate) fn insert_tab(
    view: &UIElement,
    element: &UIElement,
    index: usize,
) -> Result<TabViewItem> {
    let item = TabViewItem::new()?;
    item.cast::<IContentControl>()?.SetContent(element)?;
    let items = view.cast::<ITabView>()?.TabItems()?;
    let i = (index as u32).min(items.Size()?);
    items.InsertAt(i, &item.cast::<IInspectable>()?)?;
    Ok(item)
}

pub(crate) fn remove_tab(view: &UIElement, item: &TabViewItem) -> Result<()> {
    let items = view.cast::<ITabView>()?.TabItems()?;
    let mut index = 0u32;
    if items.IndexOf(&item.cast::<IInspectable>()?, &mut index)? {
        items.RemoveAt(index)?;
    }
    item.cast::<IContentControl>()?
        .SetContent(None::<&IInspectable>)
}

pub(crate) fn set_tabs(items: &[TabViewItem], tabs: &[TabItem]) -> Result<()> {
    for (item, t) in items.iter().zip(tabs) {
        let ti = item.cast::<ITabViewItem>()?;
        // Convention Fluent (Visual Studio, Bloc-notes) : point après le
        // titre d'un document modifié.
        let title = if t.modified {
            format!("{} ●", t.title)
        } else {
            t.title.clone()
        };
        ti.SetHeader(&xaml::boxed(&title)?)?;
        ti.SetIsClosable(t.closable)?;
        match t.icon {
            Some(icon) => {
                let s = FontIconSource::new()?;
                let fs = s.cast::<IFontIconSource>()?;
                fs.SetGlyph(&crate::look::glyph(icon).to_string())?;
                ti.SetIconSource(&s.cast::<IconSource>()?)?;
            }
            None => ti.SetIconSource(None::<&IconSource>)?,
        }
        if let Some(tip) = &t.tooltip {
            ToolTipService::SetToolTip(&item.cast::<DependencyObject>()?, &xaml::boxed(tip)?)?;
        }
    }
    Ok(())
}

pub(crate) fn select_tab(view: &UIElement, index: usize) -> Result<()> {
    view.cast::<ITabView>()?.SetSelectedIndex(index as i32)
}

// ── Menus ───────────────────────────────────────────────────────────────

fn virtual_key(k: Key) -> Option<VirtualKey> {
    Some(match k {
        Key::Char(c) if c.is_ascii_alphanumeric() => VirtualKey(c.to_ascii_uppercase() as i32),
        Key::Char(c) => VirtualKey(match c {
            ';' => 186,
            '=' => 187,
            ',' => 188,
            '-' => 189,
            '.' => 190,
            '/' => 191,
            '`' => 192,
            '[' => 219,
            '\\' => 220,
            ']' => 221,
            '\'' => 222,
            _ => return None,
        }),
        Key::F(n) if (1..=24).contains(&n) => VirtualKey(VirtualKey::F1.0 + n as i32 - 1),
        Key::F(_) => return None,
        Key::Enter => VirtualKey::Enter,
        Key::Escape => VirtualKey::Escape,
        Key::Tab => VirtualKey::Tab,
        Key::Delete => VirtualKey::Delete,
        Key::Backspace => VirtualKey::Back,
        Key::Space => VirtualKey::Space,
        Key::Left => VirtualKey::Left,
        Key::Right => VirtualKey::Right,
        Key::Up => VirtualKey::Up,
        Key::Down => VirtualKey::Down,
        Key::Home => VirtualKey::Home,
        Key::End => VirtualKey::End,
        Key::PageUp => VirtualKey::PageUp,
        Key::PageDown => VirtualKey::PageDown,
        Key::Insert => VirtualKey::Insert,
        _ => return None,
    })
}

/// « Ctrl+Maj+P » : libellé d'un raccourci affiché dans un menu.
fn shortcut_label(sc: Shortcut) -> String {
    let mut s = String::new();
    if sc.primary {
        s.push_str("Ctrl+");
    }
    if sc.shift {
        s.push_str("Maj+");
    }
    if sc.alt {
        s.push_str("Alt+");
    }
    s.push_str(&match sc.key {
        Key::Char(c) => c.to_uppercase().to_string(),
        Key::F(n) => format!("F{n}"),
        Key::Enter => "Entrée".into(),
        Key::Escape => "Échap".into(),
        Key::Tab => "Tab".into(),
        Key::Delete => "Suppr".into(),
        Key::Backspace => "Retour arrière".into(),
        Key::Space => "Espace".into(),
        Key::Left => "Gauche".into(),
        Key::Right => "Droite".into(),
        Key::Up => "Haut".into(),
        Key::Down => "Bas".into(),
        Key::Home => "Début".into(),
        Key::End => "Fin".into(),
        Key::PageUp => "Pg préc".into(),
        Key::PageDown => "Pg suiv".into(),
        Key::Insert => "Inser".into(),
        other => format!("{other:?}"),
    });
    s
}

fn accelerator(sc: Shortcut) -> Result<Option<KeyboardAccelerator>> {
    let Some(key) = virtual_key(sc.key) else {
        return Ok(None);
    };
    let a = KeyboardAccelerator::new()?;
    let ai = a.cast::<IKeyboardAccelerator>()?;
    ai.SetKey(key)?;
    let mut m = VirtualKeyModifiers::None;
    if sc.primary {
        m |= VirtualKeyModifiers::Control;
    }
    if sc.shift {
        m |= VirtualKeyModifiers::Shift;
    }
    if sc.alt {
        m |= VirtualKeyModifiers::Menu;
    }
    ai.SetModifiers(m)?;
    Ok(Some(a))
}

fn fill_flyout(
    out: &IVector<MenuFlyoutItemBase>,
    entries: &[MenuEntry],
    window: WidgetId,
    rv: &mut Vec<EventRevoker>,
) -> Result<()> {
    fill_flyout_with(out, entries, window, rv, true)
}

/// Menu contextuel : raccourcis affichés mais pas actifs (ils le sont déjà
/// dans la barre de menus ou dans le widget).
pub(crate) fn fill_flyout_display(
    out: &IVector<MenuFlyoutItemBase>,
    entries: &[MenuEntry],
    target: WidgetId,
    rv: &mut Vec<EventRevoker>,
) -> Result<()> {
    fill_flyout_with(out, entries, target, rv, false)
}

fn fill_flyout_with(
    out: &IVector<MenuFlyoutItemBase>,
    entries: &[MenuEntry],
    window: WidgetId,
    rv: &mut Vec<EventRevoker>,
    live_shortcuts: bool,
) -> Result<()> {
    for e in entries {
        match e {
            MenuEntry::Separator => {
                out.Append(&MenuFlyoutSeparator::new()?.cast::<MenuFlyoutItemBase>()?)?
            }
            MenuEntry::Submenu(m) => {
                let sub = MenuFlyoutSubItem::new()?;
                let si = sub.cast::<IMenuFlyoutSubItem>()?;
                si.SetText(&m.title)?;
                fill_flyout_with(&si.Items()?, &m.entries, window, rv, live_shortcuts)?;
                out.Append(&sub.cast::<MenuFlyoutItemBase>()?)?;
            }
            MenuEntry::Item(item) => {
                let mi = MenuFlyoutItem::new()?;
                let i = mi.cast::<IMenuFlyoutItem>()?;
                i.SetText(&item.title)?;
                mi.cast::<IControl>()?.SetIsEnabled(item.enabled)?;
                // Icône ; une coche tient lieu d'élément à cocher (la place
                // reste réservée pour aligner les entrées d'un même groupe).
                let glyph = match item.checked {
                    Some(true) => Some('\u{E73E}'),
                    Some(false) => Some(' '),
                    None => item.icon.map(|i| crate::look::glyph(i)),
                };
                if let Some(g) = glyph {
                    i.SetIcon(&xaml::icon(g, 16.0)?.cast::<IconElement>()?)?;
                }
                if item.destructive {
                    if let Some(b) = xaml::brush("SystemFillColorCriticalBrush") {
                        mi.cast::<IControl>()?.SetForeground(&b)?;
                    }
                }
                let aid = item.id.clone();
                rv.push(i.Click(move |_, _| emit(UiEvent::ActionTriggered(window, aid.clone())))?);
                if let Some(sc) = item.shortcut {
                    if live_shortcuts {
                        if let Some(a) = accelerator(sc)? {
                            xaml::ui(&mi)?.KeyboardAccelerators()?.Append(&a)?;
                        }
                    } else {
                        i.SetKeyboardAcceleratorTextOverride(&shortcut_label(sc))?;
                    }
                }
                out.Append(&mi.cast::<MenuFlyoutItemBase>()?)?;
            }
            other => {
                nativeui_platform::report_unhandled(nativeui_platform::Platform::Windows, other)
            }
        }
    }
    Ok(())
}

/// Remplit la `MenuBar` (vidée d'abord) ; renvoie les gestionnaires.
pub(crate) fn fill_menu_bar(
    bar: &MenuBar,
    menus: &[Menu],
    window: WidgetId,
) -> Result<Vec<EventRevoker>> {
    let items = bar.cast::<IMenuBar>()?.Items()?;
    items.Clear()?;
    let mut rv = Vec::new();
    for m in menus {
        let top = MenuBarItem::new()?;
        let ti = top.cast::<IMenuBarItem>()?;
        ti.SetTitle(&m.title)?;
        fill_flyout(&ti.Items()?, &m.entries, window, &mut rv)?;
        items.Append(&top)?;
    }
    Ok(rv)
}
