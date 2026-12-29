//! `Canvas` WinUI : un `UserControl` focalisable qui contient un `Canvas`
//! XAML de `Rectangle` et de `TextBlock` (texte rendu par DirectWrite).
//!
//! Les éléments XAML sont recyclés d'une liste de dessin à l'autre, et une
//! opération identique à la précédente ne touche pas l'élément correspondant.
//!
//! * clavier : `KeyDown` (touches de navigation, raccourcis gardés) et
//!   `CharacterReceived` (texte tapé, AltGr compris) ;
//! * souris : capture du pointeur, comptage des clics avec le délai et la
//!   distance de double-clic du système, molette en pixels ;
//! * presse-papiers : API Win32 (texte Unicode), voir `backend.rs`.
//!
//! Limite connue : la composition des méthodes de saisie (IME) n'est pas
//! encore reliée (`CoreTextEditContext`) ; seul le texte final arrive.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use windows_core::{EventRevoker, Interface, Result};

use nativeui_platform::{
    CanvasAppearance, CanvasFont, CanvasMetrics, Color, CursorShape, DrawOp, FontFamily, Key,
    KeyEvent, Modifiers, MouseButton, PointerEvent, PointerPhase, Shortcut, UiEvent, WidgetId,
};

use crate::bindings::*;
use crate::{emit, xaml};

const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;

/// État partagé avec les gestionnaires d'événements (qui doivent être `Send`).
#[derive(Default)]
struct Shared {
    captured: Mutex<Vec<Shortcut>>,
    /// Hauteur de ligne (bits d'un f32) pour convertir les crans de molette.
    line_height: AtomicU32,
    pressed: AtomicU8,
    /// (horodatage µs, x, y, nombre de clics) du dernier appui.
    last_click: Mutex<(u64, f32, f32, u8)>,
    high_surrogate: AtomicU16,
    /// Dessin vectoriel affiché : la molette revient au défilement parent.
    vector: std::sync::atomic::AtomicBool,
}

enum Slot {
    Rect(Rectangle),
    Text(TextBlock),
}

pub(crate) struct WinCanvas {
    control: UserControl,
    panel: Canvas,
    shared: Arc<Shared>,
    font: RefCell<CanvasFont>,
    family: RefCell<Option<XamlFont>>,
    slots: RefCell<Vec<(Slot, Option<DrawOp>)>>,
    brushes: RefCell<HashMap<Color, Brush>>,
    /// Calque vectoriel (XAML chargé) et ses opérations.
    vector: RefCell<Option<(UIElement, Vec<DrawOp>)>>,
}

/// Police XAML mise en cache.
struct XamlFont {
    family: crate::bindings::FontFamily,
    size: f64,
}

fn key_down(vk: i32) -> bool {
    // SAFETY: lecture de l'état du clavier du thread courant.
    unsafe { GetKeyState(vk) < 0 }
}

fn current_modifiers() -> Modifiers {
    Modifiers {
        primary: key_down(VK_CONTROL),
        shift: key_down(VK_SHIFT),
        alt: key_down(VK_MENU),
    }
}

fn map_key(vk: VirtualKey) -> Option<Key> {
    let v = vk.0;
    Some(match vk {
        VirtualKey::Left => Key::Left,
        VirtualKey::Right => Key::Right,
        VirtualKey::Up => Key::Up,
        VirtualKey::Down => Key::Down,
        VirtualKey::Home => Key::Home,
        VirtualKey::End => Key::End,
        VirtualKey::PageUp => Key::PageUp,
        VirtualKey::PageDown => Key::PageDown,
        VirtualKey::Insert => Key::Insert,
        VirtualKey::Delete => Key::Delete,
        VirtualKey::Back => Key::Backspace,
        VirtualKey::Enter => Key::Enter,
        VirtualKey::Tab => Key::Tab,
        VirtualKey::Escape => Key::Escape,
        VirtualKey::Space => Key::Space,
        _ if (0x41..=0x5A).contains(&v) => Key::Char((v as u8 as char).to_ascii_lowercase()),
        _ if (0x30..=0x39).contains(&v) => Key::Char(v as u8 as char),
        _ if (VirtualKey::F1.0..=VirtualKey::F24.0).contains(&v) => {
            Key::F((v - VirtualKey::F1.0 + 1) as u8)
        }
        _ => return None,
    })
}

fn font_name(f: &FontFamily) -> String {
    match f {
        FontFamily::Monospace => "Cascadia Mono, Consolas, Courier New".into(),
        FontFamily::Ui => "Segoe UI Variable Text, Segoe UI".into(),
        FontFamily::Named(n) => crate::look::family(n, "Cascadia Mono, Consolas"),
        _ => "Cascadia Mono, Consolas, Courier New".into(),
    }
}

impl WinCanvas {
    pub fn new(id: WidgetId) -> Result<(std::rc::Rc<Self>, Vec<EventRevoker>)> {
        let control = UserControl::new()?;
        let panel = Canvas::new()?;
        panel
            .cast::<IPanel>()?
            .SetBackground(&xaml::transparent()?)?;
        control.cast::<IUserControl>()?.SetContent(&panel)?;
        let c = control.cast::<IControl>()?;
        c.SetBackground(&xaml::transparent()?)?;
        let u = xaml::ui(&control)?;
        u.SetIsTabStop(true)?;
        u.SetUseSystemFocusVisuals(false)?;
        let fe = xaml::fe(&control)?;
        fe.SetHorizontalAlignment(HorizontalAlignment::Stretch)?;
        fe.SetVerticalAlignment(VerticalAlignment::Stretch)?;
        let clip = RectangleGeometry::new()?;
        xaml::ui(&panel)?.SetClip(&clip)?;

        let shared = Arc::new(Shared::default());
        let me = std::rc::Rc::new(Self {
            control: control.clone(),
            panel,
            shared: shared.clone(),
            font: RefCell::new(CanvasFont::default()),
            family: RefCell::new(None),
            slots: RefCell::new(Vec::new()),
            brushes: RefCell::new(HashMap::new()),
            vector: RefCell::new(None),
        });
        me.set_cursor(CursorShape::Text);
        let rv = wire(&control, id, shared)?;
        Ok((me, rv))
    }

    pub fn element(&self) -> &UserControl {
        &self.control
    }

    fn brush(&self, c: Color) -> Result<Brush> {
        if let Some(b) = self.brushes.borrow().get(&c) {
            return Ok(b.clone());
        }
        let b = xaml::solid(c)?;
        let mut cache = self.brushes.borrow_mut();
        if cache.len() > 256 {
            cache.clear();
        }
        cache.insert(c, b.clone());
        Ok(b)
    }

    /// Mesure la police et renvoie ses dimensions au métier.
    pub fn set_font(&self, id: WidgetId, font: CanvasFont) -> Result<()> {
        let family = xaml::font_family(&font_name(&font.family))?;
        let probe = TextBlock::new()?;
        let tb = probe.cast::<ITextBlock>()?;
        tb.SetFontFamily(&family)?;
        tb.SetFontSize(font.size as f64)?;
        tb.SetIsTextScaleFactorEnabled(false)?;
        tb.SetText(&"M".repeat(64))?;
        let ui = xaml::ui(&probe)?;
        ui.Measure(Size {
            width: f32::INFINITY,
            height: f32::INFINITY,
        })?;
        let s = ui.DesiredSize()?;
        let metrics = CanvasMetrics {
            char_width: s.width / 64.0,
            line_height: s.height.ceil(),
            ascent: (s.height * 0.78).round(),
        };
        self.shared
            .line_height
            .store(metrics.line_height.to_bits(), Ordering::Relaxed);
        *self.family.borrow_mut() = Some(XamlFont {
            family,
            size: font.size as f64,
        });
        *self.font.borrow_mut() = font;
        // Les textes existants doivent reprendre la nouvelle police.
        for (_, last) in self.slots.borrow_mut().iter_mut() {
            *last = None;
        }
        emit(UiEvent::CanvasMetrics(id, metrics));
        Ok(())
    }

    pub fn set_ops(&self, ops: &[DrawOp]) -> Result<()> {
        let children = xaml::children(&self.panel)?;
        let mut slots = self.slots.borrow_mut();
        if crate::vector::has_vector(ops) {
            self.shared.vector.store(true, Ordering::Relaxed);
            if matches!(&*self.vector.borrow(), Some((_, last)) if last.as_slice() == ops) {
                return Ok(());
            }
            for (slot, last) in slots.iter_mut() {
                if last.take().is_some() {
                    let el: UIElement = match slot {
                        Slot::Text(t) => t.cast()?,
                        Slot::Rect(r) => r.cast()?,
                    };
                    xaml::ui(&el)?.SetVisibility(Visibility::Collapsed)?;
                }
            }
            let family = font_name(&self.font.borrow().family);
            let size = self.font.borrow().size as f64;
            let xml = crate::vector::to_xaml(
                ops,
                &crate::vector::LegacyFont {
                    family: &family,
                    size,
                },
            );
            let el: UIElement = XamlReader::Load(&xml)?.cast()?;
            let old = self.vector.borrow_mut().take();
            match old {
                Some((prev, _)) => {
                    let mut i = 0u32;
                    if children.IndexOf(&prev, &mut i)? {
                        children.SetAt(i, &el)?;
                    } else {
                        children.Append(&el)?;
                    }
                }
                None => children.Append(&el)?,
            }
            *self.vector.borrow_mut() = Some((el, ops.to_vec()));
            return Ok(());
        }
        self.shared.vector.store(false, Ordering::Relaxed);
        if let Some((prev, _)) = self.vector.borrow_mut().take() {
            let mut i = 0u32;
            if children.IndexOf(&prev, &mut i)? {
                children.RemoveAt(i)?;
            }
        }
        for (i, op) in ops.iter().enumerate() {
            let want_text = matches!(op, DrawOp::Text { .. });
            let fits = matches!(slots.get(i), Some((Slot::Text(_), _)) if want_text)
                || matches!(slots.get(i), Some((Slot::Rect(_), _)) if !want_text);
            if !fits {
                let slot = if want_text {
                    let t = TextBlock::new()?;
                    let tb = t.cast::<ITextBlock>()?;
                    tb.SetIsTextScaleFactorEnabled(false)?;
                    tb.SetTextWrapping(TextWrapping::NoWrap)?;
                    Slot::Text(t)
                } else {
                    Slot::Rect(Rectangle::new()?)
                };
                let el: UIElement = match &slot {
                    Slot::Text(t) => t.cast()?,
                    Slot::Rect(r) => r.cast()?,
                };
                xaml::ui(&el)?.SetIsHitTestVisible(false)?;
                if i < slots.len() {
                    children.SetAt(i as u32, &el)?;
                    slots[i] = (slot, None);
                } else {
                    children.Append(&el)?;
                    slots.push((slot, None));
                }
            }
            let (slot, last) = &mut slots[i];
            if last.as_ref() == Some(op) {
                continue;
            }
            match (slot, op) {
                (
                    Slot::Rect(r),
                    DrawOp::Rect {
                        x,
                        y,
                        width,
                        height,
                        color,
                    },
                ) => {
                    let f = xaml::fe(r)?;
                    f.SetWidth(width.max(0.0) as f64)?;
                    f.SetHeight(height.max(0.0) as f64)?;
                    r.cast::<IShape>()?.SetFill(&self.brush(*color)?)?;
                    Canvas::SetLeft(&*r, *x as f64)?;
                    Canvas::SetTop(&*r, *y as f64)?;
                    xaml::ui(r)?.SetVisibility(Visibility::Visible)?;
                }
                (
                    Slot::Text(t),
                    DrawOp::Text {
                        x,
                        y,
                        text,
                        color,
                        bold,
                        italic,
                    },
                ) => {
                    let tb = t.cast::<ITextBlock>()?;
                    let restyle = !matches!(last, Some(DrawOp::Text { .. }));
                    if restyle {
                        if let Some(f) = self.family.borrow().as_ref() {
                            tb.SetFontFamily(&f.family)?;
                            tb.SetFontSize(f.size)?;
                        }
                    }
                    if !matches!(last, Some(DrawOp::Text { text: old, .. }) if old == text) {
                        tb.SetText(text)?;
                    }
                    tb.SetForeground(&self.brush(*color)?)?;
                    tb.SetFontWeight(FontWeight {
                        weight: if *bold { 700 } else { 400 },
                    })?;
                    tb.SetFontStyle(if *italic {
                        FontStyle::Italic
                    } else {
                        FontStyle::Normal
                    })?;
                    Canvas::SetLeft(&*t, *x as f64)?;
                    Canvas::SetTop(&*t, *y as f64)?;
                    xaml::ui(t)?.SetVisibility(Visibility::Visible)?;
                }
                _ => {}
            }
            *last = Some(op.clone());
        }
        // Éléments en trop : masqués, gardés pour les prochaines images.
        for (slot, last) in slots.iter_mut().skip(ops.len()) {
            if last.take().is_some() {
                let el: UIElement = match slot {
                    Slot::Text(t) => t.cast()?,
                    Slot::Rect(r) => r.cast()?,
                };
                xaml::ui(&el)?.SetVisibility(Visibility::Collapsed)?;
            }
        }
        Ok(())
    }

    pub fn set_cursor(&self, shape: CursorShape) {
        let s = match shape {
            CursorShape::Default => InputSystemCursorShape::Arrow,
            CursorShape::Text => InputSystemCursorShape::IBeam,
            CursorShape::Pointer => InputSystemCursorShape::Hand,
            _ => InputSystemCursorShape::Arrow,
        };
        if let (Ok(p), Ok(c)) = (
            self.control.cast::<IUIElementProtected>(),
            InputSystemCursor::Create(s),
        ) {
            let _ = p.SetProtectedCursor(&c);
        }
    }

    pub fn set_captured(&self, list: Vec<Shortcut>) {
        if let Ok(mut c) = self.shared.captured.lock() {
            *c = list;
        }
    }

    pub fn focus(&self) -> Result<()> {
        xaml::ui(&self.control)?.Focus(FocusState::Programmatic)?;
        Ok(())
    }
}

fn appearance(el: &FrameworkElement) -> CanvasAppearance {
    let dark = xaml::fe(el)
        .and_then(|f| f.ActualTheme())
        .map(|t| t == ElementTheme::Dark)
        .unwrap_or(false);
    let accent = xaml::brush("AccentFillColorDefaultBrush")
        .and_then(|b| b.cast::<ISolidColorBrush>().ok())
        .and_then(|b| b.Color().ok())
        .map(|c| Color::rgba(c.r, c.g, c.b, 255))
        .unwrap_or(CanvasAppearance::default().accent);
    CanvasAppearance { dark, accent }
}

fn wire(control: &UserControl, id: WidgetId, shared: Arc<Shared>) -> Result<Vec<EventRevoker>> {
    let ui = xaml::ui(control)?;
    let fe = xaml::fe(control)?;
    let mut rv = Vec::new();

    // Taille (et apparence au premier affichage), découpe du dessin.
    rv.push(fe.SizeChanged(move |sender, args| {
        let Some(a) = args.ok().ok() else { return };
        let Ok(s) = a.cast::<ISizeChangedEventArgs>().and_then(|a| a.NewSize()) else {
            return;
        };
        let sender = sender.ok().ok();
        // Découpe : UserControl → Canvas → RectangleGeometry.
        let _ = (|| -> Result<()> {
            let panel = sender
                .ok_or_else(windows_core::Error::empty)?
                .cast::<IUserControl>()?
                .Content()?;
            let clip = xaml::ui(&panel)?.Clip()?;
            clip.cast::<IRectangleGeometry>()?.SetRect(Rect {
                x: 0.0,
                y: 0.0,
                width: s.width,
                height: s.height,
            })
        })();
        if let Some(el) = sender.and_then(|s| s.cast::<FrameworkElement>().ok()) {
            emit(UiEvent::CanvasAppearance(id, appearance(&el)));
        }
        emit(UiEvent::CanvasResized(id, s.width, s.height));
    })?);
    rv.push(fe.ActualThemeChanged(move |sender, _| {
        if let Ok(el) = sender.ok() {
            emit(UiEvent::CanvasAppearance(id, appearance(el)));
        }
    })?);

    // Focus.
    rv.push(ui.GotFocus(move |_, _| emit(UiEvent::FocusChanged(id, true)))?);
    rv.push(ui.LostFocus(move |_, _| emit(UiEvent::FocusChanged(id, false)))?);

    // Clavier : touches et raccourcis.
    let sh = shared.clone();
    rv.push(ui.KeyDown(move |_, args| {
        let Some(a) = args
            .ok()
            .ok()
            .and_then(|a| a.cast::<IKeyRoutedEventArgs>().ok())
        else {
            return;
        };
        let Ok(vk) = a.Key() else { return };
        let Some(key) = map_key(vk) else { return };
        let mut modifiers = current_modifiers();
        // AltGr = Ctrl+Alt sous Windows : c'est du texte, pas un raccourci.
        let altgr = modifiers.primary && modifiers.alt;
        if matches!(key, Key::Char(_) | Key::Space)
            && (altgr || !(modifiers.primary || modifiers.alt))
        {
            return;
        }
        if altgr {
            modifiers.primary = false;
            modifiers.alt = false;
        }
        if modifiers.primary || modifiers.alt {
            let captured = sh.captured.lock().is_ok_and(|c| {
                c.iter().any(|s| {
                    s.key == key
                        && s.primary == modifiers.primary
                        && s.alt == modifiers.alt
                        && s.shift == modifiers.shift
                })
            });
            if !captured {
                return; // raccourci de menu
            }
        }
        emit(UiEvent::KeyPressed(id, KeyEvent { key, modifiers }));
        let _ = a.SetHandled(true);
    })?);

    // Texte tapé (UTF-16, paires de substitution recomposées).
    let sh = shared.clone();
    rv.push(ui.CharacterReceived(move |_, args| {
        let Some(a) = args
            .ok()
            .ok()
            .and_then(|a| a.cast::<ICharacterReceivedRoutedEventArgs>().ok())
        else {
            return;
        };
        let Ok(unit) = a.Character() else { return };
        let m = current_modifiers();
        if m.alt && !m.primary {
            return; // Alt+lettre : accès aux menus
        }
        let text = match unit {
            0xD800..=0xDBFF => {
                sh.high_surrogate.store(unit, Ordering::Relaxed);
                return;
            }
            0xDC00..=0xDFFF => {
                let high = sh.high_surrogate.swap(0, Ordering::Relaxed);
                String::from_utf16(&[high, unit]).ok()
            }
            u if u < 0x20 || u == 0x7F => None,
            u => char::from_u32(u as u32).map(String::from),
        };
        if let Some(t) = text {
            emit(UiEvent::TextInput(id, t));
            let _ = a.SetHandled(true);
        }
    })?);

    // Souris.
    let point = |sender: &windows_core::IInspectable,
                 a: &IPointerRoutedEventArgs|
     -> Option<(f32, f32, IPointerPointProperties, u64)> {
        let rel = sender.cast::<UIElement>().ok()?;
        let p = a.GetCurrentPoint(&rel).ok()?.cast::<IPointerPoint>().ok()?;
        let pos = p.Position().ok()?;
        let props = p
            .Properties()
            .ok()?
            .cast::<IPointerPointProperties>()
            .ok()?;
        Some((pos.x, pos.y, props, p.Timestamp().unwrap_or(0)))
    };
    let mods = |a: &IPointerRoutedEventArgs| {
        let m = a.KeyModifiers().map(|m| m.0).unwrap_or(0);
        Modifiers {
            primary: m & 1 != 0,
            alt: m & 2 != 0,
            shift: m & 4 != 0,
        }
    };
    let button_code = |b: MouseButton| match b {
        MouseButton::None => 0,
        MouseButton::Primary => 1,
        MouseButton::Middle => 2,
        MouseButton::Secondary => 3,
        _ => 0,
    };
    let code_button = |c: u8| match c {
        1 => MouseButton::Primary,
        2 => MouseButton::Middle,
        3 => MouseButton::Secondary,
        _ => MouseButton::None,
    };

    let sh = shared.clone();
    rv.push(ui.PointerPressed(move |sender, args| {
        let (Some(s), Some(a)) = (
            sender.ok().ok(),
            args.ok()
                .ok()
                .and_then(|a| a.cast::<IPointerRoutedEventArgs>().ok()),
        ) else {
            return;
        };
        let Some((x, y, props, ts)) = point(s, &a) else {
            return;
        };
        let button = if props.IsLeftButtonPressed().unwrap_or(false) {
            MouseButton::Primary
        } else if props.IsRightButtonPressed().unwrap_or(false) {
            MouseButton::Secondary
        } else if props.IsMiddleButtonPressed().unwrap_or(false) {
            MouseButton::Middle
        } else {
            return;
        };
        if let Ok(ui) = s.cast::<IUIElement>() {
            let _ = ui.Focus(FocusState::Pointer);
            if let Ok(p) = a.Pointer() {
                let _ = ui.CapturePointer(&p);
            }
        }
        // SAFETY: lectures de réglages système sans effet de bord.
        let (delay_us, dist) = unsafe {
            (
                GetDoubleClickTime() as u64 * 1000,
                GetSystemMetrics(SM_CXDOUBLECLK) as f32 / 2.0,
            )
        };
        let clicks = {
            let mut last = sh.last_click.lock().unwrap_or_else(|e| e.into_inner());
            let (t, lx, ly, n) = *last;
            let c = if ts.saturating_sub(t) <= delay_us
                && (x - lx).abs() <= dist
                && (y - ly).abs() <= dist
                && n < 3
            {
                n + 1
            } else {
                1
            };
            *last = (ts, x, y, c);
            c
        };
        sh.pressed.store(button_code(button), Ordering::Relaxed);
        emit(UiEvent::Pointer(
            id,
            PointerEvent {
                phase: PointerPhase::Down,
                x,
                y,
                button,
                clicks,
                modifiers: mods(&a),
            },
        ));
        if button == MouseButton::Secondary {
            emit(UiEvent::ContextMenuRequested {
                id,
                row: None,
                x,
                y,
            });
            crate::backend::post(Box::new(move || crate::backend::canvas_context(id, x, y)));
        }
        let _ = a.SetHandled(true);
    })?);
    let sh = shared.clone();
    rv.push(ui.PointerMoved(move |sender, args| {
        let (Some(s), Some(a)) = (
            sender.ok().ok(),
            args.ok()
                .ok()
                .and_then(|a| a.cast::<IPointerRoutedEventArgs>().ok()),
        ) else {
            return;
        };
        let Some((x, y, _, _)) = point(s, &a) else {
            return;
        };
        let button = code_button(sh.pressed.load(Ordering::Relaxed));
        emit(UiEvent::Pointer(
            id,
            PointerEvent {
                phase: PointerPhase::Move,
                x,
                y,
                button,
                clicks: 0,
                modifiers: mods(&a),
            },
        ));
    })?);
    let sh = shared.clone();
    rv.push(ui.PointerReleased(move |sender, args| {
        let (Some(s), Some(a)) = (
            sender.ok().ok(),
            args.ok()
                .ok()
                .and_then(|a| a.cast::<IPointerRoutedEventArgs>().ok()),
        ) else {
            return;
        };
        let Some((x, y, _, _)) = point(s, &a) else {
            return;
        };
        let button = code_button(sh.pressed.swap(0, Ordering::Relaxed));
        if let Ok(ui) = s.cast::<IUIElement>() {
            let _ = ui.ReleasePointerCaptures();
        }
        emit(UiEvent::Pointer(
            id,
            PointerEvent {
                phase: PointerPhase::Up,
                x,
                y,
                button,
                clicks: 1,
                modifiers: mods(&a),
            },
        ));
        let _ = a.SetHandled(true);
    })?);
    rv.push(ui.PointerEntered(move |sender, args| {
        let (Some(s), Some(a)) = (
            sender.ok().ok(),
            args.ok()
                .ok()
                .and_then(|a| a.cast::<IPointerRoutedEventArgs>().ok()),
        ) else {
            return;
        };
        let Some((x, y, _, _)) = point(s, &a) else {
            return;
        };
        emit(UiEvent::Pointer(
            id,
            PointerEvent {
                phase: PointerPhase::Enter,
                x,
                y,
                button: MouseButton::None,
                clicks: 0,
                modifiers: mods(&a),
            },
        ));
    })?);
    rv.push(ui.PointerExited(move |sender, args| {
        let (Some(s), Some(a)) = (
            sender.ok().ok(),
            args.ok()
                .ok()
                .and_then(|a| a.cast::<IPointerRoutedEventArgs>().ok()),
        ) else {
            return;
        };
        let Some((x, y, _, _)) = point(s, &a) else {
            return;
        };
        emit(UiEvent::Pointer(
            id,
            PointerEvent {
                phase: PointerPhase::Leave,
                x,
                y,
                button: MouseButton::None,
                clicks: 0,
                modifiers: mods(&a),
            },
        ));
    })?);
    let sh = shared;
    rv.push(ui.PointerWheelChanged(move |sender, args| {
        if sh.vector.load(Ordering::Relaxed) {
            return;
        }
        let (Some(s), Some(a)) = (
            sender.ok().ok(),
            args.ok()
                .ok()
                .and_then(|a| a.cast::<IPointerRoutedEventArgs>().ok()),
        ) else {
            return;
        };
        let Some((_, _, props, _)) = point(s, &a) else {
            return;
        };
        let delta = props.MouseWheelDelta().unwrap_or(0) as f32 / 120.0;
        let lh = f32::from_bits(sh.line_height.load(Ordering::Relaxed)).max(16.0);
        let px = -delta * 3.0 * lh;
        let horizontal = props.IsHorizontalMouseWheel().unwrap_or(false) || mods(&a).shift;
        let (dx, dy) = if horizontal { (-px, 0.0) } else { (0.0, px) };
        emit(UiEvent::Scroll(id, dx, dy));
        let _ = a.SetHandled(true);
    })?);
    Ok(rv)
}

/// Presse-papiers Win32 (texte Unicode). `owner` : fenêtre propriétaire.
pub(crate) fn clipboard_set(owner: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: séquence Win32 documentée ; la mémoire passe au système après
    // SetClipboardData, et n'est libérée ici qu'en cas d'échec.
    unsafe {
        if OpenClipboard(owner) == windows_core::BOOL(0) {
            return;
        }
        let _ = EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE as u32, wide.len() * 2);
        if !mem.is_null() {
            let p = GlobalLock(mem) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                let _ = GlobalUnlock(mem);
                if SetClipboardData(CF_UNICODETEXT as u32, mem).is_null() {
                    GlobalFree(mem);
                }
            } else {
                GlobalFree(mem);
            }
        }
        let _ = CloseClipboard();
    }
}

pub(crate) fn clipboard_get(owner: HWND) -> Option<String> {
    // SAFETY: séquence Win32 documentée ; la donnée appartient au système et
    // n'est lue qu'entre GlobalLock et GlobalUnlock.
    unsafe {
        if OpenClipboard(owner) == windows_core::BOOL(0) {
            return None;
        }
        let mut out = None;
        let h = GetClipboardData(CF_UNICODETEXT as u32);
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let mut len = 0;
                while *p.add(len) != 0 {
                    len += 1;
                }
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
                let _ = GlobalUnlock(h);
            }
        }
        let _ = CloseClipboard();
        out
    }
}

/// Touche NativeUI d'une touche virtuelle (raccourcis de fenêtre).
pub(crate) fn map_key_pub(vk: VirtualKey) -> Option<Key> {
    map_key(vk)
}

/// Modificateurs enfoncés (état du clavier du thread courant).
pub(crate) fn modifiers_pub() -> Modifiers {
    current_modifiers()
}
