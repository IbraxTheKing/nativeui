//! `Canvas` AppKit : `NSView` retournée (origine en haut) dessinée dans
//! `drawRect:` avec Core Text (`NSAttributedString`) et `NSBezierPath`.
//!
//! * clavier : `keyDown:` ; les touches de navigation et les raccourcis ⌘
//!   gardés remontent en `KeyPressed`. Le reste passe par la méthode de saisie
//!   du système (`NSTextInputClient`) : texte validé en `TextInput`,
//!   composition (touches mortes, japonais, chinois…) en `TextPreedit` ;
//! * souris : `mouseDown:`/`mouseDragged:`/`mouseUp:` avec le nombre de clics
//!   d'AppKit, molette et pavé tactile en points ;
//! * apparence : `viewDidChangeEffectiveAppearance` (sombre/clair) et
//!   couleur d'accentuation du système.
//!
//! Le texte appartient à l'application : la méthode de saisie ne voit que la
//! composition en cours, jamais ce qui l'entoure.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{
    define_class, msg_send, AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSAttributedStringNSStringDrawing, NSBezierPath, NSColor, NSColorSpace, NSCursor, NSEvent,
    NSEventModifierFlags, NSFont, NSFontAttributeName, NSFontWeightRegular,
    NSForegroundColorAttributeName, NSTextInputClient, NSView,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSDictionary, NSNotFound, NSPoint, NSRange,
    NSRangePointer, NSRect, NSSize, NSString, NSUInteger,
};

use nativeui_platform::{
    CanvasAppearance, CanvasFont, CanvasMetrics, Color, CursorShape, DrawOp, FontFamily, Key,
    KeyEvent, Modifiers, MouseButton, PointerEvent, PointerPhase, Preedit, Shortcut, UiEvent,
    WidgetId,
};

use crate::util::{color, ns};
use crate::workbench::Emit;

pub struct CanvasIvars {
    id: WidgetId,
    emit: Emit,
    ops: RefCell<Arc<Vec<DrawOp>>>,
    font: RefCell<Option<Retained<NSFont>>>,
    bold: RefCell<Option<Retained<NSFont>>>,
    captured: RefCell<Vec<Shortcut>>,
    metrics: Cell<CanvasMetrics>,
    size: Cell<(f64, f64)>,
    cursor: Cell<CursorShape>,
    pressed: Cell<MouseButton>,
    /// Curseur de texte de l'application : la fenêtre de candidats s'ouvre là.
    caret: Cell<NSRect>,
    /// Composition en cours (vide : aucune).
    marked: RefCell<Preedit>,
    /// Touche en cours d'examen par la méthode de saisie, rendue à
    /// l'application si celle-ci n'en veut pas (`doCommandBySelector:`).
    pending: Cell<Option<KeyEvent>>,
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = CanvasIvars]
    pub struct NuiCanvas;

    impl NuiCanvas {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> bool {
            (self.ivars().emit)(UiEvent::FocusChanged(self.ivars().id, true));
            true
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> bool {
            self.finish_composition();
            (self.ivars().emit)(UiEvent::FocusChanged(self.ivars().id, false));
            true
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            if self.ivars().size.get() != (size.width, size.height) {
                self.ivars().size.set((size.width, size.height));
                (self.ivars().emit)(UiEvent::CanvasResized(self.ivars().id, size.width as f32, size.height as f32));
            }
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn did_change_appearance(&self) {
            self.send_appearance();
        }

        #[unsafe(method(viewDidMoveToWindow))]
        fn did_move_to_window(&self) {
            self.send_appearance();
        }

        #[unsafe(method(resetCursorRects))]
        fn reset_cursor_rects(&self) {
            let cursor = match self.ivars().cursor.get() {
                CursorShape::Default => NSCursor::arrowCursor(),
                CursorShape::Text => NSCursor::IBeamCursor(),
                CursorShape::Pointer => NSCursor::pointingHandCursor(),
                _ => NSCursor::arrowCursor(),
            };
            self.addCursorRect_cursor(self.bounds(), &cursor);
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.on_key(event);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.on_mouse(event, PointerPhase::Down, MouseButton::Primary);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.on_mouse(event, PointerPhase::Move, MouseButton::Primary);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.on_mouse(event, PointerPhase::Up, MouseButton::Primary);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.on_mouse(event, PointerPhase::Down, MouseButton::Secondary);
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, event: &NSEvent) {
            self.on_mouse(event, PointerPhase::Up, MouseButton::Secondary);
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let (mut dx, mut dy) = (event.scrollingDeltaX(), event.scrollingDeltaY());
            if !event.hasPreciseScrollingDeltas() {
                // Molette à crans : 3 lignes par cran.
                let lh = self.ivars().metrics.get().line_height.max(16.0) as f64;
                dx *= 3.0 * lh;
                dy *= 3.0 * lh;
            }
            (self.ivars().emit)(UiEvent::Scroll(self.ivars().id, -dx as f32, -dy as f32));
        }
    }

    unsafe impl NSTextInputClient for NuiCanvas {
        #[unsafe(method(insertText:replacementRange:))]
        fn insert_text(&self, string: &AnyObject, _replacement: NSRange) {
            self.set_marked(Preedit::default());
            self.send_text(&plain(string));
        }

        #[unsafe(method(doCommandBySelector:))]
        fn do_command(&self, _selector: Sel) {
            if let Some(k) = self.ivars().pending.take() {
                (self.ivars().emit)(UiEvent::KeyPressed(self.ivars().id, k));
            }
        }

        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        fn set_marked_text(&self, string: &AnyObject, selected: NSRange, _replacement: NSRange) {
            self.set_marked(Preedit::from_utf16(plain(string), selected.location.saturating_add(selected.length)));
        }

        /// Le système valide la composition telle quelle.
        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            self.commit_marked();
        }

        #[unsafe(method(selectedRange))]
        fn selected_range(&self) -> NSRange {
            let m = self.ivars().marked.borrow();
            NSRange::new(m.text[..m.cursor].encode_utf16().count(), 0)
        }

        #[unsafe(method(markedRange))]
        fn marked_range(&self) -> NSRange {
            let m = self.ivars().marked.borrow();
            if m.is_empty() {
                NSRange::new(NSNotFound as NSUInteger, 0)
            } else {
                NSRange::new(0, m.text.encode_utf16().count())
            }
        }

        #[unsafe(method(hasMarkedText))]
        fn has_marked_text(&self) -> bool {
            self.composing()
        }

        #[unsafe(method_id(attributedSubstringForProposedRange:actualRange:))]
        fn substring(&self, _range: NSRange, _actual: NSRangePointer) -> Option<Retained<NSAttributedString>> {
            None
        }

        #[unsafe(method_id(validAttributesForMarkedText))]
        fn valid_attributes(&self) -> Retained<NSArray<NSAttributedStringKey>> {
            NSArray::new()
        }

        /// À l'écran, origine en bas à gauche.
        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        fn first_rect(&self, _range: NSRange, _actual: NSRangePointer) -> NSRect {
            let r = self.convertRect_toView(self.ivars().caret.get(), None);
            self.window().map_or(r, |w| w.convertRectToScreen(r))
        }

        #[unsafe(method(characterIndexForPoint:))]
        fn character_index(&self, _point: NSPoint) -> NSUInteger {
            NSNotFound as NSUInteger
        }
    }
);

/// Texte reçu de la méthode de saisie : `NSString` ou `NSAttributedString`.
fn plain(string: &AnyObject) -> String {
    match (
        string.downcast_ref::<NSAttributedString>(),
        string.downcast_ref::<NSString>(),
    ) {
        (Some(a), _) => a.string().to_string(),
        (_, Some(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn modifiers(flags: NSEventModifierFlags) -> Modifiers {
    Modifiers {
        primary: flags.contains(NSEventModifierFlags::Command),
        shift: flags.contains(NSEventModifierFlags::Shift),
        alt: flags.contains(NSEventModifierFlags::Option),
    }
}

/// Touche de navigation (caractères de fonction d'AppKit, 0xF700…).
fn special_key(c: char) -> Option<Key> {
    Some(match c as u32 {
        0xF702 => Key::Left,
        0xF703 => Key::Right,
        0xF700 => Key::Up,
        0xF701 => Key::Down,
        0xF729 => Key::Home,
        0xF72B => Key::End,
        0xF72C => Key::PageUp,
        0xF72D => Key::PageDown,
        0xF727 => Key::Insert,
        0xF728 => Key::Delete,
        0x7F | 0x08 => Key::Backspace,
        0x0D | 0x03 => Key::Enter,
        0x09 | 0x19 => Key::Tab,
        0x1B => Key::Escape,
        n @ 0xF704..=0xF71B => Key::F((n - 0xF704 + 1) as u8),
        _ => return None,
    })
}

impl NuiCanvas {
    pub fn new(mtm: MainThreadMarker, id: WidgetId, emit: Emit) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(CanvasIvars {
            id,
            emit,
            ops: RefCell::new(Arc::new(Vec::new())),
            font: RefCell::new(None),
            bold: RefCell::new(None),
            captured: RefCell::new(Vec::new()),
            metrics: Cell::new(CanvasMetrics::default()),
            size: Cell::new((0.0, 0.0)),
            cursor: Cell::new(CursorShape::Text),
            pressed: Cell::new(MouseButton::None),
            caret: Cell::new(NSRect::ZERO),
            marked: RefCell::default(),
            pending: Cell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn send_appearance(&self) {
        let names = NSArray::from_slice(&[unsafe { NSAppearanceNameAqua }, unsafe {
            NSAppearanceNameDarkAqua
        }]);
        let dark = self
            .effectiveAppearance()
            .bestMatchFromAppearancesWithNames(&names)
            .is_some_and(|n| &*n == unsafe { NSAppearanceNameDarkAqua });
        let accent = NSColor::controlAccentColor()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .map(|c| {
                let to = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                Color::rgb(
                    to(c.redComponent()),
                    to(c.greenComponent()),
                    to(c.blueComponent()),
                )
            })
            .unwrap_or(CanvasAppearance::default().accent);
        (self.ivars().emit)(UiEvent::CanvasAppearance(
            self.ivars().id,
            CanvasAppearance { dark, accent },
        ));
    }

    pub fn set_font(&self, font: &CanvasFont) {
        let size = font.size as f64;
        let f = match &font.family {
            FontFamily::Monospace => {
                Some(NSFont::monospacedSystemFontOfSize_weight(size, unsafe {
                    NSFontWeightRegular
                }))
            }
            FontFamily::Ui => Some(NSFont::systemFontOfSize(size)),
            FontFamily::Named(n) => NSFont::fontWithName_size(&ns(n), size),
            _ => Some(NSFont::monospacedSystemFontOfSize_weight(size, unsafe {
                NSFontWeightRegular
            })),
        }
        .unwrap_or_else(|| {
            NSFont::monospacedSystemFontOfSize_weight(size, unsafe { NSFontWeightRegular })
        });
        let bold = NSFont::monospacedSystemFontOfSize_weight(size, 0.4);
        let probe = attributed(&"M".repeat(64), &f, &NSColor::textColor());
        let width = probe.size().width / 64.0;
        let line = (f.ascender() - f.descender() + f.leading()).ceil();
        let metrics = CanvasMetrics {
            char_width: width as f32,
            line_height: line as f32,
            ascent: f.ascender() as f32,
        };
        *self.ivars().font.borrow_mut() = Some(f);
        *self.ivars().bold.borrow_mut() = Some(bold);
        self.ivars().metrics.set(metrics);
        (self.ivars().emit)(UiEvent::CanvasMetrics(self.ivars().id, metrics));
        self.setNeedsDisplay(true);
    }

    pub fn set_ops(&self, ops: Arc<Vec<DrawOp>>) {
        *self.ivars().ops.borrow_mut() = ops;
        self.setNeedsDisplay(true);
    }

    pub fn set_cursor(&self, shape: CursorShape) {
        self.ivars().cursor.set(shape);
        if let Some(w) = self.window() {
            w.invalidateCursorRectsForView(self);
        }
    }

    pub fn set_captured(&self, list: Vec<Shortcut>) {
        *self.ivars().captured.borrow_mut() = list;
    }

    pub fn set_caret(&self, x: f32, y: f32, width: f32, height: f32) {
        self.ivars().caret.set(NSRect::new(
            NSPoint::new(x as f64, y as f64),
            NSSize::new(width as f64, height as f64),
        ));
        if self.composing() {
            if let Some(c) = self.inputContext() {
                c.invalidateCharacterCoordinates();
            }
        }
    }

    fn composing(&self) -> bool {
        !self.ivars().marked.borrow().is_empty()
    }

    /// Remplace la composition ; renvoie l'ancien texte.
    fn set_marked(&self, new: Preedit) -> String {
        let old = self.ivars().marked.replace(new.clone());
        if old != new {
            (self.ivars().emit)(UiEvent::TextPreedit(self.ivars().id, new));
        }
        old.text
    }

    fn commit_marked(&self) {
        let text = self.set_marked(Preedit::default());
        self.send_text(&text);
    }

    /// Le focus ou le curseur s'en va : la composition est validée, comme
    /// dans les champs de texte du système.
    fn finish_composition(&self) {
        if self.composing() {
            if let Some(c) = self.inputContext() {
                c.discardMarkedText();
            }
            self.commit_marked();
        }
    }

    fn send_text(&self, text: &str) {
        let text: String = text
            .chars()
            .filter(|c| !c.is_control() && !(0xF700..=0xF8FF).contains(&(*c as u32)))
            .collect();
        if !text.is_empty() {
            (self.ivars().emit)(UiEvent::TextInput(self.ivars().id, text));
        }
    }

    pub fn focus(&self) {
        if let Some(w) = self.window() {
            w.makeFirstResponder(Some(self));
        }
    }

    fn draw(&self) {
        let ops = self.ivars().ops.borrow().clone();
        let font = self.ivars().font.borrow().clone();
        let bold = self.ivars().bold.borrow().clone();
        let fallback =
            NSFont::monospacedSystemFontOfSize_weight(14.0, unsafe { NSFontWeightRegular });
        for op in ops.iter() {
            match op {
                DrawOp::Rect {
                    x,
                    y,
                    width,
                    height,
                    color: c,
                } => {
                    color(*c).setFill();
                    NSBezierPath::fillRect(NSRect::new(
                        NSPoint::new(*x as f64, *y as f64),
                        NSSize::new(*width as f64, *height as f64),
                    ));
                }
                DrawOp::Text {
                    x,
                    y,
                    text,
                    color: c,
                    bold: b,
                    ..
                } => {
                    let f = if *b { bold.as_ref() } else { font.as_ref() }.unwrap_or(&fallback);
                    attributed(text, f, &color(*c)).drawAtPoint(NSPoint::new(*x as f64, *y as f64));
                }
                DrawOp::Path { path, fill, stroke } => {
                    vector::path(path, fill.as_ref(), stroke.as_ref())
                }
                DrawOp::TextAt {
                    x,
                    y,
                    text,
                    size,
                    weight,
                    color: c,
                    align,
                    baseline,
                    tabular,
                } => vector::text(
                    *x, *y, text, *size, *weight, *c, *align, *baseline, *tabular,
                ),
                DrawOp::PushClip(r) => vector::push_clip(*r),
                DrawOp::PopClip => vector::pop_clip(),
                other => {
                    nativeui_platform::report_unhandled(nativeui_platform::Platform::MacOS, other)
                }
            }
        }
        vector::reset_clips();
    }

    fn on_key(&self, event: &NSEvent) {
        let iv = self.ivars();
        let m = modifiers(event.modifierFlags());
        let chars = event
            .charactersIgnoringModifiers()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let first = chars.chars().next();
        if self.composing() && !m.primary {
            // Flèches, Entrée, Échap… : la méthode de saisie d'abord.
            iv.pending.set(
                first
                    .and_then(special_key)
                    .map(|key| KeyEvent { key, modifiers: m }),
            );
            let handled = self.inputContext().is_some_and(|c| c.handleEvent(event));
            let left = iv.pending.take();
            if !handled {
                if let Some(k) = left {
                    (iv.emit)(UiEvent::KeyPressed(iv.id, k));
                }
            }
            return;
        }
        if let Some(key) = first.and_then(special_key) {
            if m.primary && !self.captured(key, m) {
                return;
            }
            (iv.emit)(UiEvent::KeyPressed(iv.id, KeyEvent { key, modifiers: m }));
            return;
        }
        if m.primary {
            // Raccourci ⌘ : gardé par le canvas ou laissé aux menus.
            let key = match first {
                Some(' ') => Key::Space,
                Some(c) => Key::Char(c.to_ascii_lowercase()),
                None => return,
            };
            if self.captured(key, m) {
                (iv.emit)(UiEvent::KeyPressed(iv.id, KeyEvent { key, modifiers: m }));
            }
            return;
        }
        // Une touche maintenue répète son caractère : la méthode de saisie
        // ouvrirait à la place le choix d'accents, qui remplace un texte
        // qu'elle ne voit pas.
        if !event.isARepeat() && self.inputContext().is_some_and(|c| c.handleEvent(event)) {
            return;
        }
        // Option sert à taper des caractères sous macOS.
        self.send_text(
            &event
                .characters()
                .map(|s| s.to_string())
                .unwrap_or_default(),
        );
    }

    fn captured(&self, key: Key, m: Modifiers) -> bool {
        self.ivars()
            .captured
            .borrow()
            .iter()
            .any(|s| s.key == key && s.primary == m.primary && s.shift == m.shift && s.alt == m.alt)
    }

    fn on_mouse(&self, event: &NSEvent, phase: PointerPhase, button: MouseButton) {
        let iv = self.ivars();
        let p = self.convertPoint_fromView(event.locationInWindow(), None);
        if phase == PointerPhase::Down {
            self.finish_composition();
            self.focus();
            iv.pressed.set(button);
        }
        let button = if phase == PointerPhase::Move {
            iv.pressed.get()
        } else {
            button
        };
        if phase == PointerPhase::Up {
            iv.pressed.set(MouseButton::None);
        }
        let clicks = if phase == PointerPhase::Down {
            event.clickCount().clamp(1, 3) as u8
        } else {
            0
        };
        (iv.emit)(UiEvent::Pointer(
            iv.id,
            PointerEvent {
                phase,
                x: p.x as f32,
                y: p.y as f32,
                button,
                clicks,
                modifiers: modifiers(event.modifierFlags()),
            },
        ));
        // Clic droit, ou Contrôle-clic (convention macOS) : menu contextuel.
        let control = event
            .modifierFlags()
            .contains(objc2_app_kit::NSEventModifierFlags::Control);
        if phase == PointerPhase::Down
            && (button == MouseButton::Secondary || (button == MouseButton::Primary && control))
        {
            (iv.emit)(UiEvent::ContextMenuRequested {
                id: iv.id,
                row: None,
                x: p.x as f32,
                y: p.y as f32,
            });
        }
    }
}

fn attributed(text: &str, font: &NSFont, c: &NSColor) -> Retained<NSAttributedString> {
    let keys = [unsafe { NSFontAttributeName }, unsafe {
        NSForegroundColorAttributeName
    }];
    let values: [&AnyObject; 2] = [font.as_ref(), c.as_ref()];
    let attrs = NSDictionary::from_slices(&keys, &values);
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &ns(text),
            Some(&attrs),
        )
    }
}

/// Presse-papiers général (texte).
pub(crate) fn clipboard_set(text: &str) {
    let pb = objc2_app_kit::NSPasteboard::generalPasteboard();
    pb.clearContents();
    pb.setString_forType(&ns(text), unsafe { objc2_app_kit::NSPasteboardTypeString });
}

pub(crate) fn clipboard_get() -> Option<String> {
    let pb = objc2_app_kit::NSPasteboard::generalPasteboard();
    pb.stringForType(unsafe { objc2_app_kit::NSPasteboardTypeString })
        .map(|s: Retained<NSString>| s.to_string())
}

/// Tracés vectoriels (`NSBezierPath`, `NSGradient`) et texte positionné.
mod vector {
    use std::cell::Cell;

    use objc2::AllocAnyThread;
    use objc2_app_kit::{
        NSAttributedStringNSStringDrawing, NSBezierPath, NSColor, NSFont, NSFontWeightBold,
        NSFontWeightRegular, NSFontWeightSemibold, NSGradient, NSGraphicsContext, NSLineCapStyle,
        NSLineJoinStyle,
    };
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize};

    use nativeui_platform::{
        Color, FontWeight, LineCap, LineJoin, Paint, Path, PathSeg, Rect, Stroke, TextAlign,
        TextBaseline,
    };

    use crate::util::color;

    thread_local! {
        static DEPTH: Cell<usize> = const { Cell::new(0) };
    }

    fn bezier(p: &Path) -> objc2::rc::Retained<NSBezierPath> {
        let b = NSBezierPath::bezierPath();
        for s in &p.segs {
            match s {
                PathSeg::MoveTo(a) => b.moveToPoint(NSPoint::new(a.x, a.y)),
                PathSeg::LineTo(a) => b.lineToPoint(NSPoint::new(a.x, a.y)),
                PathSeg::CubicTo(c1, c2, a) => b.curveToPoint_controlPoint1_controlPoint2(
                    NSPoint::new(a.x, a.y),
                    NSPoint::new(c1.x, c1.y),
                    NSPoint::new(c2.x, c2.y),
                ),
                PathSeg::Close => b.closePath(),
            }
        }
        b
    }

    fn gradient(b: &NSBezierPath, from: (f64, f64), to: (f64, f64), stops: &[(f32, Color)]) {
        if stops.is_empty() {
            return;
        }
        let colors: Vec<objc2::rc::Retained<NSColor>> =
            stops.iter().map(|(_, c)| color(*c)).collect();
        let refs: Vec<&NSColor> = colors.iter().map(|c| &**c).collect();
        let arr = NSArray::from_slice(&refs);
        let locs: Vec<f64> = stops.iter().map(|(o, _)| *o as f64).collect();
        let Some(g) = (unsafe {
            NSGradient::initWithColors_atLocations_colorSpace(
                NSGradient::alloc(),
                &arr,
                locs.as_ptr() as *mut f64,
                &objc2_app_kit::NSColorSpace::sRGBColorSpace(),
            )
        }) else {
            return;
        };
        NSGraphicsContext::saveGraphicsState_class();
        b.addClip();
        g.drawFromPoint_toPoint_options(
            NSPoint::new(from.0, from.1),
            NSPoint::new(to.0, to.1),
            objc2_app_kit::NSGradientDrawingOptions::DrawsBeforeStartingLocation
                | objc2_app_kit::NSGradientDrawingOptions::DrawsAfterEndingLocation,
        );
        NSGraphicsContext::restoreGraphicsState_class();
    }

    pub(super) fn path(p: &Path, fill: Option<&Paint>, stroke: Option<&Stroke>) {
        if p.segs.is_empty() {
            return;
        }
        let b = bezier(p);
        match fill {
            Some(Paint::Solid(c)) => {
                color(*c).setFill();
                b.fill();
            }
            Some(Paint::Linear { from, to, stops }) => {
                gradient(&b, (from.x, from.y), (to.x, to.y), stops)
            }
            None => {}
            Some(other) => {
                nativeui_platform::report_unhandled(nativeui_platform::Platform::MacOS, other)
            }
        }
        let Some(s) = stroke else { return };
        b.setLineWidth(s.width);
        b.setLineCapStyle(match s.cap {
            LineCap::Butt => NSLineCapStyle::Butt,
            LineCap::Round => NSLineCapStyle::Round,
            LineCap::Square => NSLineCapStyle::Square,
        });
        b.setLineJoinStyle(match s.join {
            LineJoin::Miter => NSLineJoinStyle::Miter,
            LineJoin::Round => NSLineJoinStyle::Round,
            LineJoin::Bevel => NSLineJoinStyle::Bevel,
        });
        if !s.dash.is_empty() {
            let d: Vec<f64> = s.dash.clone();
            unsafe { b.setLineDash_count_phase(d.as_ptr(), d.len() as isize, 0.0) };
        }
        match &s.paint {
            Paint::Solid(c) => {
                color(*c).setStroke();
                b.stroke();
            }
            Paint::Linear { from, to, stops } => {
                // Dégradé sur le contour : on dessine le trait comme une zone.
                let first = stops.first().map(|s| s.1).unwrap_or(Color::rgb(0, 0, 0));
                let _ = (from, to);
                color(first).setStroke();
                b.stroke();
            }
            other => nativeui_platform::report_unhandled(nativeui_platform::Platform::MacOS, other),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn text(
        x: f64,
        y: f64,
        text: &str,
        size: f64,
        weight: FontWeight,
        c: Color,
        align: TextAlign,
        baseline: TextBaseline,
        tabular: bool,
    ) {
        let w = unsafe {
            match weight {
                FontWeight::Regular => NSFontWeightRegular,
                FontWeight::Semibold => NSFontWeightSemibold,
                FontWeight::Bold => NSFontWeightBold,
                _ => NSFontWeightRegular,
            }
        };
        let font = if tabular {
            NSFont::monospacedDigitSystemFontOfSize_weight(size, w)
        } else {
            NSFont::systemFontOfSize_weight(size, w)
        };
        let s = super::attributed(text, &font, &color(c));
        let NSSize { width, height } = s.size();
        let left = match align {
            TextAlign::Start => x,
            TextAlign::Center => x - width / 2.0,
            TextAlign::End => x - width,
        };
        let top = match baseline {
            TextBaseline::Top => y,
            TextBaseline::Middle => y - height / 2.0,
            TextBaseline::Bottom => y - height,
        };
        s.drawAtPoint(NSPoint::new(left, top));
    }

    pub(super) fn push_clip(r: Rect) {
        NSGraphicsContext::saveGraphicsState_class();
        NSBezierPath::clipRect(NSRect::new(
            NSPoint::new(r.x, r.y),
            NSSize::new(r.width.max(0.0), r.height.max(0.0)),
        ));
        DEPTH.with(|d| d.set(d.get() + 1));
    }

    pub(super) fn pop_clip() {
        DEPTH.with(|d| {
            if d.get() > 0 {
                d.set(d.get() - 1);
                NSGraphicsContext::restoreGraphicsState_class();
            }
        });
    }

    pub(super) fn reset_clips() {
        while DEPTH.with(|d| d.get()) > 0 {
            pop_clip();
        }
    }
}
