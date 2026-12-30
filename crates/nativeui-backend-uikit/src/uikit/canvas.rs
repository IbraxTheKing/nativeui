//! `Canvas` : `UIView` dessinée dans `drawRect:`.
//!
//! Au doigt, un toucher devient un clic et un glissement un défilement avec
//! élan ; l'appui long ouvre le menu contextuel (`menus.rs`). Un widget qui
//! demande les contacts bruts (`Prop::ReportTouch`) les reçoit à la place.
//!
//! Clavier : `UITextInput`. La composition en cours (japonais, chinois,
//! coréen, touches mortes, dictée) part en `TextPreedit`, le texte validé en
//! `TextInput` ; ce qu'UIKit voit du texte est décrit dans `saisie.rs`.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use std::sync::Arc;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly, Message};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGColorSpace, CGContext, CGGradient, CGGradientDrawingOptions};
use objc2_foundation::{NSArray, NSAttributedStringKey, NSComparisonResult, NSCopying, NSDictionary, NSInteger, NSRange, NSRunLoop, NSRunLoopCommonModes, NSSet, NSString, NSTimer};
use objc2_ui_kit::*;

use nativeui_platform::*;

use super::emit;
use super::saisie::{self, offset, offsets};
use super::style::{self, ns};

pub struct Ivars {
    id: WidgetId,
    ops: RefCell<Arc<Vec<DrawOp>>>,
    font: RefCell<Retained<UIFont>>,
    captured: RefCell<Vec<Shortcut>>,
    size: Cell<(f64, f64)>,
    /// Un rectangle de curseur a été donné : c'est un éditeur de texte.
    editor: Cell<bool>,
    /// État donné par l'application aux lecteurs d'écran (« coché »).
    value: RefCell<Option<Retained<NSString>>>,
    raw_touch: Cell<bool>,
    /// Composition en cours.
    marked: RefCell<Preedit>,
    /// Curseur dans la vue, donné par l'application.
    caret: Cell<CGRect>,
    /// Le clavier, prévenu quand la composition cesse sans lui.
    input_delegate: RefCell<Option<Weak<ProtocolObject<dyn UITextInputDelegate>>>>,
    tokenizer: RefCell<Option<Retained<UITextInputStringTokenizer>>>,
    last_tap: Cell<f64>,
    taps: Cell<u8>,
    fling: RefCell<Option<Retained<NSTimer>>>,
}

define_class!(
    #[unsafe(super = UIView)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUICanvas"]
    #[ivars = Ivars]
    pub struct Canvas;

    impl Canvas {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: CGRect) {
            self.draw();
        }

        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let _: () = unsafe { msg_send![super(self), layoutSubviews] };
            let s = self.bounds().size;
            if self.ivars().size.replace((s.width, s.height)) != (s.width, s.height) {
                emit(UiEvent::CanvasResized(self.ivars().id, s.width as f32, s.height as f32));
                self.setNeedsDisplay();
            }
        }

        #[unsafe(method(traitCollectionDidChange:))]
        fn traits_changed(&self, old: Option<&UITraitCollection>) {
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let _: () = unsafe { msg_send![super(self), traitCollectionDidChange: old] };
            self.send_appearance();
        }

        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> bool {
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let ok: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            if ok {
                emit(UiEvent::FocusChanged(self.ivars().id, true));
                super::with(|b| b.focus_may_move());
            }
            ok
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> bool {
            self.finish_composition();
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let ok: bool = unsafe { msg_send![super(self), resignFirstResponder] };
            if ok {
                emit(UiEvent::FocusChanged(self.ivars().id, false));
                super::with(|b| b.focus_may_move());
            }
            ok
        }

        /// Une surface qui n'est pas un éditeur prend le focus (clavier
        /// physique) sans faire monter le clavier virtuel.
        #[unsafe(method_id(inputView))]
        fn input_view(&self) -> Option<Retained<UIView>> {
            (!self.ivars().editor.get()).then(|| UIView::new(self.mtm()))
        }

        /// Pour un `UITextInput`, UIKit lirait le texte de la saisie, un
        /// caractère invisible, à la place de l'état donné.
        #[unsafe(method_id(accessibilityValue))]
        fn accessibility_value(&self) -> Option<Retained<NSString>> {
            self.ivars().value.borrow().clone()
        }

        #[unsafe(method(setAccessibilityValue:))]
        fn set_accessibility_value(&self, value: Option<&NSString>) {
            self.ivars().value.replace(value.map(|v| v.copy()));
        }

        #[unsafe(method(pressesBegan:withEvent:))]
        fn presses_began(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            let handled = presses.iter().filter_map(|p| p.key(self.mtm())).filter(|k| self.key(k)).count() > 0;
            if !handled {
                // SAFETY: méthode héritée, appelée avec les arguments reçus.
                let _: () = unsafe { msg_send![super(self), pressesBegan: presses, withEvent: event] };
            }
        }

        #[unsafe(method(nuiTap:))]
        fn tap(&self, g: &UITapGestureRecognizer) {
            let iv = self.ivars();
            let p = g.locationInView(Some(self));
            // Le curseur s'en va : la composition est validée où elle est.
            self.finish_composition();
            self.becomeFirstResponder();
            let now = objc2_foundation::NSProcessInfo::processInfo().systemUptime();
            let clicks = if now - iv.last_tap.replace(now) < 0.35 { iv.taps.get() % 3 + 1 } else { 1 };
            iv.taps.set(clicks);
            for phase in [PointerPhase::Down, PointerPhase::Up] {
                let clicks = if phase == PointerPhase::Down { clicks } else { 0 };
                emit(UiEvent::Pointer(
                    iv.id,
                    PointerEvent { phase, x: p.x as f32, y: p.y as f32, button: MouseButton::Primary, clicks, modifiers: Modifiers::default() },
                ));
            }
        }

        #[unsafe(method(nuiPan:))]
        fn pan(&self, g: &UIPanGestureRecognizer) {
            let t = g.translationInView(Some(self));
            g.setTranslation_inView(CGPoint::new(0.0, 0.0), Some(self));
            self.stop_fling();
            self.scroll(-t.x, -t.y);
            if g.state() == UIGestureRecognizerState::Ended {
                self.start_fling(-g.velocityInView(Some(self)).y);
            }
        }
    }

    unsafe impl NSObjectProtocol for Canvas {}

    /// Du code ou un texte dont l'application a la charge : rien n'est
    /// corrigé ni remplacé dans son dos.
    unsafe impl UITextInputTraits for Canvas {
        #[unsafe(method(autocapitalizationType))]
        fn autocapitalization(&self) -> UITextAutocapitalizationType {
            UITextAutocapitalizationType::None
        }

        #[unsafe(method(autocorrectionType))]
        fn autocorrection(&self) -> UITextAutocorrectionType {
            UITextAutocorrectionType::No
        }

        #[unsafe(method(spellCheckingType))]
        fn spell_checking(&self) -> UITextSpellCheckingType {
            UITextSpellCheckingType::No
        }

        #[unsafe(method(smartQuotesType))]
        fn smart_quotes(&self) -> UITextSmartQuotesType {
            UITextSmartQuotesType::No
        }

        #[unsafe(method(smartDashesType))]
        fn smart_dashes(&self) -> UITextSmartDashesType {
            UITextSmartDashesType::No
        }

        #[unsafe(method(smartInsertDeleteType))]
        fn smart_insert_delete(&self) -> UITextSmartInsertDeleteType {
            UITextSmartInsertDeleteType::No
        }
    }

    unsafe impl UIKeyInput for Canvas {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            // Le texte appartient à l'application : toujours laisser effacer.
            true
        }

        #[unsafe(method(insertText:))]
        fn insert_text(&self, text: &NSString) {
            // Le texte validé remplace la composition.
            self.set_marked(Preedit::default());
            self.send_text(&text.to_string());
        }

        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            let at = self.caret_offset();
            self.replace(at.saturating_sub(1), at, "");
        }
    }

    unsafe impl UITextInput for Canvas {
        #[unsafe(method_id(textInRange:))]
        fn text_in_range(&self, range: &UITextRange) -> Option<Retained<NSString>> {
            let (a, b) = offsets(range);
            let units: Vec<u16> = saisie::BEFORE.encode_utf16().chain(self.ivars().marked.borrow().text.encode_utf16()).collect();
            let b = b.min(units.len());
            Some(ns(&String::from_utf16_lossy(&units[a.min(b)..b])))
        }

        #[unsafe(method(replaceRange:withText:))]
        fn replace_range(&self, range: &UITextRange, text: &NSString) {
            let (a, b) = offsets(range);
            self.replace(a, b, &text.to_string());
        }

        #[unsafe(method_id(selectedTextRange))]
        fn selected_text_range(&self) -> Option<Retained<UITextRange>> {
            let at = self.caret_offset();
            Some(saisie::range(self.mtm(), at, at))
        }

        /// Hors composition, le curseur appartient à l'application.
        #[unsafe(method(setSelectedTextRange:))]
        fn set_selected_text_range(&self, range: Option<&UITextRange>) {
            if let (Some(r), true) = (range, self.composing()) {
                let text = self.ivars().marked.borrow().text.clone();
                self.set_marked(Preedit::from_utf16(text, offsets(r).1.saturating_sub(1)));
            }
        }

        #[unsafe(method_id(markedTextRange))]
        fn marked_text_range(&self) -> Option<Retained<UITextRange>> {
            self.composing().then(|| saisie::range(self.mtm(), 1, self.end()))
        }

        #[unsafe(method_id(markedTextStyle))]
        fn marked_text_style(&self) -> Option<Retained<NSDictionary<NSAttributedStringKey, AnyObject>>> {
            None
        }

        /// L'application dessine la composition à sa façon.
        #[unsafe(method(setMarkedTextStyle:))]
        fn set_marked_text_style(&self, _style: Option<&NSDictionary<NSAttributedStringKey, AnyObject>>) {}

        #[unsafe(method(setMarkedText:selectedRange:))]
        fn set_marked_text(&self, text: Option<&NSString>, selected: NSRange) {
            let text = text.map(|t| t.to_string()).unwrap_or_default();
            self.set_marked(Preedit::from_utf16(text, selected.location.saturating_add(selected.length)));
        }

        /// Le système valide la composition telle quelle.
        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            self.commit_marked();
        }

        #[unsafe(method_id(beginningOfDocument))]
        fn beginning_of_document(&self) -> Retained<UITextPosition> {
            saisie::position(self.mtm(), 0)
        }

        #[unsafe(method_id(endOfDocument))]
        fn end_of_document(&self) -> Retained<UITextPosition> {
            saisie::position(self.mtm(), self.end())
        }

        #[unsafe(method_id(textRangeFromPosition:toPosition:))]
        fn range_between(&self, from: &UITextPosition, to: &UITextPosition) -> Option<Retained<UITextRange>> {
            Some(saisie::range(self.mtm(), offset(from), offset(to)))
        }

        #[unsafe(method_id(positionFromPosition:offset:))]
        fn position_from(&self, from: &UITextPosition, by: NSInteger) -> Option<Retained<UITextPosition>> {
            self.shifted(from, by)
        }

        #[unsafe(method_id(positionFromPosition:inDirection:offset:))]
        fn position_toward(&self, from: &UITextPosition, toward: UITextLayoutDirection, by: NSInteger) -> Option<Retained<UITextPosition>> {
            match toward {
                UITextLayoutDirection::Right => self.shifted(from, by),
                UITextLayoutDirection::Left => self.shifted(from, -by),
                // Une seule ligne aux yeux d'UIKit.
                _ => None,
            }
        }

        #[unsafe(method(comparePosition:toPosition:))]
        fn compare(&self, a: &UITextPosition, b: &UITextPosition) -> NSComparisonResult {
            offset(a).cmp(&offset(b)).into()
        }

        #[unsafe(method(offsetFromPosition:toPosition:))]
        fn offset_between(&self, from: &UITextPosition, to: &UITextPosition) -> NSInteger {
            offset(to) as NSInteger - offset(from) as NSInteger
        }

        #[unsafe(method_id(inputDelegate))]
        fn input_delegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
            self.keyboard()
        }

        #[unsafe(method(setInputDelegate:))]
        fn set_input_delegate(&self, delegate: Option<&ProtocolObject<dyn UITextInputDelegate>>) {
            *self.ivars().input_delegate.borrow_mut() = delegate.map(|d| Weak::from_retained(&d.retain()));
        }

        #[unsafe(method_id(tokenizer))]
        fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
            let mut kept = self.ivars().tokenizer.borrow_mut();
            // SAFETY: `self` est un `UITextInput` ; le découpeur ne le retient
            // pas, et ne lui survit pas puisqu'il lui appartient.
            let t = kept.get_or_insert_with(|| unsafe { UITextInputStringTokenizer::initWithTextInput(UITextInputStringTokenizer::alloc(self.mtm()), self) });
            ProtocolObject::from_retained(t.clone())
        }

        #[unsafe(method_id(positionWithinRange:farthestInDirection:))]
        fn farthest(&self, range: &UITextRange, toward: UITextLayoutDirection) -> Option<Retained<UITextPosition>> {
            let (a, b) = offsets(range);
            let start = matches!(toward, UITextLayoutDirection::Left | UITextLayoutDirection::Up);
            Some(saisie::position(self.mtm(), if start { a } else { b }))
        }

        #[unsafe(method_id(characterRangeByExtendingPosition:inDirection:))]
        fn extend(&self, from: &UITextPosition, toward: UITextLayoutDirection) -> Option<Retained<UITextRange>> {
            let start = matches!(toward, UITextLayoutDirection::Left | UITextLayoutDirection::Up);
            Some(saisie::range(self.mtm(), offset(from), if start { 0 } else { self.end() }))
        }

        #[unsafe(method(baseWritingDirectionForPosition:inDirection:))]
        fn writing_direction(&self, _at: &UITextPosition, _toward: UITextStorageDirection) -> NSWritingDirection {
            NSWritingDirection::Natural
        }

        #[unsafe(method(setBaseWritingDirection:forRange:))]
        fn set_writing_direction(&self, _direction: NSWritingDirection, _range: &UITextRange) {}

        /// Où ouvrir la liste des candidats.
        #[unsafe(method(firstRectForRange:))]
        fn first_rect(&self, _range: &UITextRange) -> CGRect {
            self.ivars().caret.get()
        }

        #[unsafe(method(caretRectForPosition:))]
        fn caret_rect(&self, _at: &UITextPosition) -> CGRect {
            self.ivars().caret.get()
        }

        #[unsafe(method_id(selectionRectsForRange:))]
        fn selection_rects(&self, _range: &UITextRange) -> Retained<NSArray<UITextSelectionRect>> {
            NSArray::new()
        }

        #[unsafe(method_id(closestPositionToPoint:))]
        fn closest(&self, _point: CGPoint) -> Option<Retained<UITextPosition>> {
            Some(saisie::position(self.mtm(), self.caret_offset()))
        }

        #[unsafe(method_id(closestPositionToPoint:withinRange:))]
        fn closest_within(&self, _point: CGPoint, range: &UITextRange) -> Option<Retained<UITextPosition>> {
            let (a, b) = offsets(range);
            Some(saisie::position(self.mtm(), self.caret_offset().clamp(a, b)))
        }

        #[unsafe(method_id(characterRangeAtPoint:))]
        fn character_at(&self, _point: CGPoint) -> Option<Retained<UITextRange>> {
            None
        }
    }
);

impl Canvas {
    pub fn new(mtm: MainThreadMarker, id: WidgetId) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            id,
            ops: RefCell::default(),
            font: RefCell::new(style::mono(14.0)),
            captured: RefCell::default(),
            size: Cell::new((0.0, 0.0)),
            editor: Cell::new(false),
            value: RefCell::new(None),
            raw_touch: Cell::new(false),
            marked: RefCell::default(),
            caret: Cell::new(CGRect::ZERO),
            input_delegate: RefCell::default(),
            tokenizer: RefCell::default(),
            last_tap: Cell::new(0.0),
            taps: Cell::new(0),
            fling: RefCell::new(None),
        });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        this.setBackgroundColor(Some(&UIColor::clearColor()));
        this.setContentMode(UIViewContentMode::Redraw);
        this.setIsAccessibilityElement(true, mtm);
        // SAFETY: les méthodes visées sont définies ci-dessus ; UIKit ne
        // retient pas la cible.
        unsafe {
            let tap = UITapGestureRecognizer::initWithTarget_action(UITapGestureRecognizer::alloc(mtm), Some(&this), Some(sel!(nuiTap:)));
            this.addGestureRecognizer(&tap);
            let pan = UIPanGestureRecognizer::initWithTarget_action(UIPanGestureRecognizer::alloc(mtm), Some(&this), Some(sel!(nuiPan:)));
            pan.setMaximumNumberOfTouches(1);
            this.addGestureRecognizer(&pan);
        }
        this
    }

    /// Dimensions de la police et apparence, une fois le widget créé.
    pub fn start(&self) {
        self.send_metrics();
        self.send_appearance();
    }

    fn send_metrics(&self) {
        let f = self.ivars().font.borrow().clone();
        let width = style::attributed(&"0".repeat(64), &f, &UIColor::labelColor()).size().width / 64.0;
        // SAFETY: simples lectures.
        let (line, ascent) = unsafe { (f.lineHeight(), f.ascender()) };
        emit(UiEvent::CanvasMetrics(
            self.ivars().id,
            CanvasMetrics { char_width: width as f32, line_height: line.ceil() as f32, ascent: ascent as f32 },
        ));
    }

    fn send_appearance(&self) {
        let traits = self.traitCollection();
        let accent = style::resolve(&style::accent().resolvedColorWithTraitCollection(&traits)).unwrap_or(CanvasAppearance::default().accent);
        let dark = style::dark(&traits);
        emit(UiEvent::CanvasAppearance(self.ivars().id, CanvasAppearance { dark, accent }));
    }

    pub fn set_font(&self, f: &CanvasFont) {
        let size = f.size as f64;
        *self.ivars().font.borrow_mut() = match &f.family {
            FontFamily::Monospace => style::mono(size),
            FontFamily::Ui => UIFont::systemFontOfSize(size),
            FontFamily::Named(n) => UIFont::fontWithName_size(&ns(n), size).unwrap_or_else(|| style::mono(size)),
            _ => style::mono(size),
        };
        self.send_metrics();
        self.setNeedsDisplay();
    }

    pub fn set_ops(&self, ops: Arc<Vec<DrawOp>>) {
        *self.ivars().ops.borrow_mut() = ops;
        self.setNeedsDisplay();
    }

    pub fn set_captured(&self, list: Vec<Shortcut>) {
        *self.ivars().captured.borrow_mut() = list;
    }

    // ── Composition ─────────────────────────────────────────────────────

    fn composing(&self) -> bool {
        !self.ivars().marked.borrow().is_empty()
    }

    /// Fin du texte vu par UIKit.
    fn end(&self) -> usize {
        1 + self.ivars().marked.borrow().text.encode_utf16().count()
    }

    fn shifted(&self, from: &UITextPosition, by: isize) -> Option<Retained<UITextPosition>> {
        let at = offset(from).checked_add_signed(by)?;
        (at <= self.end()).then(|| saisie::position(self.mtm(), at))
    }

    fn keyboard(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
        self.ivars().input_delegate.borrow().as_ref().and_then(Weak::load)
    }

    /// Curseur dans le texte vu par UIKit.
    fn caret_offset(&self) -> usize {
        let m = self.ivars().marked.borrow();
        1 + m.text[..m.cursor].encode_utf16().count()
    }

    /// Remplace la composition ; renvoie l'ancien texte.
    fn set_marked(&self, new: Preedit) -> String {
        let old = self.ivars().marked.replace(new.clone());
        if old != new {
            emit(UiEvent::TextPreedit(self.ivars().id, new));
        }
        old.text
    }

    fn commit_marked(&self) {
        let text = self.set_marked(Preedit::default());
        self.send_text(&text);
    }

    /// Valide la composition sans que le clavier l'ait demandé : il faut l'en
    /// prévenir, sinon il continue l'ancienne.
    fn finish_composition(&self) {
        if !self.composing() {
            return;
        }
        let keyboard = self.keyboard();
        let this = ProtocolObject::from_ref(self);
        if let Some(k) = &keyboard {
            k.textWillChange(Some(this));
        }
        self.commit_marked();
        if let Some(k) = &keyboard {
            k.textDidChange(Some(this));
        }
    }

    /// Remplacement demandé par le clavier : dans la composition il la
    /// modifie ; ailleurs, c'est une frappe ou un effacement.
    fn replace(&self, a: usize, b: usize, with: &str) {
        if self.composing() && a >= 1 {
            let (text, cursor) = saisie::splice(&self.ivars().marked.borrow().text, a - 1, b - 1, with);
            self.set_marked(Preedit::from_utf16(text, cursor));
            return;
        }
        if a < 1 && b > a {
            self.commit_marked();
            emit(UiEvent::KeyPressed(self.ivars().id, KeyEvent { key: Key::Backspace, modifiers: Modifiers::default() }));
        }
        self.send_text(with);
    }

    /// Texte validé ; un retour à la ligne est la touche Entrée.
    fn send_text(&self, text: &str) {
        let id = self.ivars().id;
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                emit(UiEvent::KeyPressed(id, KeyEvent { key: Key::Enter, modifiers: Modifiers::default() }));
            }
            if !line.is_empty() {
                emit(UiEvent::TextInput(id, line.into()));
            }
        }
    }

    pub fn set_caret(&self, [x, y, w, h]: [f64; 4]) {
        self.ivars().caret.set(CGRect::new(CGPoint::new(x, y), CGSize::new(w, h)));
        if !self.ivars().editor.replace(true) && self.isFirstResponder() {
            self.reloadInputViews();
        }
    }

    /// Contacts bruts demandés : les gestes intégrés se taisent.
    pub fn set_raw_touch(&self, on: bool) {
        self.ivars().raw_touch.set(on);
        for g in self.gestureRecognizers().iter().flat_map(|l| l.iter()) {
            if g.downcast_ref::<UITapGestureRecognizer>().is_some() || g.downcast_ref::<UIPanGestureRecognizer>().is_some() {
                g.setEnabled(!on);
            }
        }
    }

    fn scroll(&self, dx: f64, dy: f64) {
        if dx != 0.0 || dy != 0.0 {
            emit(UiEvent::Scroll(self.ivars().id, dx as f32, dy as f32));
        }
    }

    fn stop_fling(&self) {
        if let Some(t) = self.ivars().fling.borrow_mut().take() {
            t.invalidate();
        }
    }

    /// Élan après un glissement : même freinage que `UIScrollView`.
    fn start_fling(&self, velocity: f64) {
        if velocity.abs() < 50.0 {
            return;
        }
        const STEP: f64 = 1.0 / 60.0;
        let (view, speed) = (Weak::from_retained(&self.retain()), Cell::new(velocity));
        let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
            speed.set(speed.get() * 0.998f64.powf(1000.0 * STEP));
            match view.load() {
                Some(v) if speed.get().abs() > 10.0 => v.scroll(0.0, speed.get() * STEP),
                // SAFETY: le minuteur est valide pendant son appel.
                _ => unsafe { timer.as_ref().invalidate() },
            }
        });
        // SAFETY: le minuteur et la vue vivent sur le thread principal.
        unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(STEP, true, &block);
            NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
            *self.ivars().fling.borrow_mut() = Some(timer);
        }
    }

    // ── Clavier physique ────────────────────────────────────────────────

    /// Touche de navigation ou raccourci gardé. Le reste arrive par
    /// `insertText:`.
    fn key(&self, k: &UIKey) -> bool {
        // Flèches, Entrée et Échap servent d'abord à choisir un candidat.
        if self.composing() {
            return false;
        }
        let modifiers = super::keys::modifiers(k.modifierFlags());
        let Some(key) = super::keys::special(k.keyCode()).or_else(|| {
            let c = k.charactersIgnoringModifiers().to_string().chars().next()?;
            (modifiers.primary && !c.is_control()).then(|| Key::Char(c.to_ascii_lowercase()))
        }) else {
            return false;
        };
        let kept = |s: &Shortcut| s.key == key && s.primary == modifiers.primary && s.shift == modifiers.shift && s.alt == modifiers.alt;
        if modifiers.primary && !self.ivars().captured.borrow().iter().any(kept) {
            return false;
        }
        // Effacer et Entrée passent déjà par `UITextInput`.
        if !modifiers.primary && matches!(key, Key::Backspace | Key::Enter | Key::Space) {
            return false;
        }
        emit(UiEvent::KeyPressed(self.ivars().id, KeyEvent { key, modifiers }));
        true
    }

    // ── Dessin ──────────────────────────────────────────────────────────

    fn draw(&self) {
        let Some(ctx) = UIGraphicsGetCurrentContext() else { return };
        let ops = self.ivars().ops.borrow().clone();
        let font = self.ivars().font.borrow().clone();
        let mut clips = 0;
        for op in ops.iter() {
            match op {
                DrawOp::Rect { x, y, width, height, color } => {
                    style::color(*color).setFill();
                    UIRectFill(CGRect::new(CGPoint::new(*x as f64, *y as f64), CGSize::new(*width as f64, *height as f64)));
                }
                DrawOp::Text { x, y, text, color, bold, italic } => {
                    let mut traits = UIFontDescriptorSymbolicTraits::empty();
                    traits.set(UIFontDescriptorSymbolicTraits::TraitBold, *bold);
                    traits.set(UIFontDescriptorSymbolicTraits::TraitItalic, *italic);
                    let font = if traits.is_empty() { font.clone() } else { style::with_traits(&font, traits) };
                    style::attributed(text, &font, &style::color(*color)).drawAtPoint(CGPoint::new(*x as f64, *y as f64));
                }
                DrawOp::Path { path, fill, stroke } => draw_path(&ctx, path, fill.as_ref(), stroke.as_ref()),
                DrawOp::TextAt { x, y, text, size, weight, color, align, baseline, tabular } => {
                    // SAFETY: constantes d'UIKit.
                    let weight = unsafe {
                        match weight {
                            FontWeight::Regular => UIFontWeightRegular,
                            FontWeight::Semibold => UIFontWeightSemibold,
                            FontWeight::Bold => UIFontWeightBold,
                            _ => UIFontWeightRegular,
                        }
                    };
                    let font = if *tabular { UIFont::monospacedDigitSystemFontOfSize_weight(*size, weight) } else { UIFont::systemFontOfSize_weight(*size, weight) };
                    let s = style::attributed(text, &font, &style::color(*color));
                    let CGSize { width, height } = s.size();
                    let left = match align {
                        TextAlign::Start => *x,
                        TextAlign::Center => x - width / 2.0,
                        TextAlign::End => x - width,
                    };
                    let top = match baseline {
                        TextBaseline::Top => *y,
                        TextBaseline::Middle => y - height / 2.0,
                        TextBaseline::Bottom => y - height,
                    };
                    s.drawAtPoint(CGPoint::new(left, top));
                }
                DrawOp::PushClip(r) => {
                    CGContext::save_g_state(Some(&ctx));
                    CGContext::clip_to_rect(Some(&ctx), CGRect::new(CGPoint::new(r.x, r.y), CGSize::new(r.width.max(0.0), r.height.max(0.0))));
                    clips += 1;
                }
                DrawOp::PopClip if clips > 0 => {
                    clips -= 1;
                    CGContext::restore_g_state(Some(&ctx));
                }
                DrawOp::PopClip => {}
                other => nativeui_platform::report_unhandled(nativeui_platform::Platform::IOS, other),
            }
        }
        for _ in 0..clips {
            CGContext::restore_g_state(Some(&ctx));
        }
    }
}

fn draw_path(ctx: &CGContext, path: &Path, fill: Option<&Paint>, stroke: Option<&Stroke>) {
    if path.segs.is_empty() {
        return;
    }
    let b = style::bezier(path);
    match fill {
        Some(Paint::Solid(c)) => {
            style::color(*c).setFill();
            b.fill();
        }
        Some(gradient) => {
            CGContext::save_g_state(Some(ctx));
            b.addClip();
            draw_gradient(ctx, gradient);
            CGContext::restore_g_state(Some(ctx));
        }
        None => {}
    }
    let Some(s) = stroke else { return };
    b.setLineWidth(s.width);
    b.setLineCapStyle(match s.cap {
        LineCap::Butt => objc2_core_graphics::CGLineCap::Butt,
        LineCap::Round => objc2_core_graphics::CGLineCap::Round,
        LineCap::Square => objc2_core_graphics::CGLineCap::Square,
    });
    b.setLineJoinStyle(match s.join {
        LineJoin::Miter => objc2_core_graphics::CGLineJoin::Miter,
        LineJoin::Round => objc2_core_graphics::CGLineJoin::Round,
        LineJoin::Bevel => objc2_core_graphics::CGLineJoin::Bevel,
    });
    if !s.dash.is_empty() {
        // SAFETY: UIKit copie le motif.
        unsafe { b.setLineDash_count_phase(s.dash.as_ptr(), s.dash.len() as isize, 0.0) };
    }
    match &s.paint {
        Paint::Solid(c) => {
            style::color(*c).setStroke();
            b.stroke();
        }
        gradient => {
            // Le contour du trait devient la découpe du dégradé.
            CGContext::save_g_state(Some(ctx));
            CGContext::add_path(Some(ctx), Some(&b.CGPath()));
            CGContext::set_line_width(Some(ctx), s.width);
            CGContext::replace_path_with_stroked_path(Some(ctx));
            CGContext::clip(Some(ctx));
            draw_gradient(ctx, gradient);
            CGContext::restore_g_state(Some(ctx));
        }
    }
}

fn draw_gradient(ctx: &CGContext, paint: &Paint) {
    let Paint::Linear { from, to, stops } = paint else { return };
    let mut components = Vec::with_capacity(stops.len() * 4);
    for (_, c) in stops {
        components.extend([c.r, c.g, c.b, c.a].map(|v| v as f64 / 255.0));
    }
    let locations: Vec<f64> = stops.iter().map(|(o, _)| *o as f64).collect();
    // SAFETY: quatre composantes par couleur, une position par couleur.
    let gradient = unsafe { CGGradient::with_color_components(CGColorSpace::new_device_rgb().as_deref(), components.as_ptr(), locations.as_ptr(), stops.len()) };
    CGContext::draw_linear_gradient(
        Some(ctx),
        gradient.as_deref(),
        CGPoint::new(from.x, from.y),
        CGPoint::new(to.x, to.y),
        CGGradientDrawingOptions::DrawsBeforeStartLocation | CGGradientDrawingOptions::DrawsAfterEndLocation,
    );
}

// ── Contacts bruts ──────────────────────────────────────────────────────

define_class!(
    /// Reconnaît dès le premier contact, pour que ni un défilement autour ni
    /// un autre geste ne prenne la main, et transmet chaque doigt.
    #[unsafe(super = UIGestureRecognizer)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUITouches"]
    #[ivars = (WidgetId, Cell<usize>)]
    pub struct Touches;

    impl Touches {
        #[unsafe(method(touchesBegan:withEvent:))]
        fn began(&self, touches: &NSSet<UITouch>, _event: &UIEvent) {
            let down = self.ivars().1.get();
            self.ivars().1.set(down + touches.len());
            self.setState(if down == 0 { UIGestureRecognizerState::Began } else { UIGestureRecognizerState::Changed });
            self.send(touches, TouchPhase::Began);
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn moved(&self, touches: &NSSet<UITouch>, _event: &UIEvent) {
            self.setState(UIGestureRecognizerState::Changed);
            self.send(touches, TouchPhase::Moved);
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn ended(&self, touches: &NSSet<UITouch>, _event: &UIEvent) {
            self.lift(touches, TouchPhase::Ended);
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn cancelled(&self, touches: &NSSet<UITouch>, _event: &UIEvent) {
            self.lift(touches, TouchPhase::Cancelled);
        }

        #[unsafe(method(reset))]
        fn reset(&self) {
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let _: () = unsafe { msg_send![super(self), reset] };
            self.ivars().1.set(0);
        }
    }
);

impl Touches {
    pub fn new(mtm: MainThreadMarker, id: WidgetId) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars((id, Cell::new(0)));
        // SAFETY: une cible nulle est permise.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithTarget: None::<&objc2::runtime::AnyObject>, action: None::<objc2::runtime::Sel>] };
        this.setCancelsTouchesInView(false);
        this
    }

    fn lift(&self, touches: &NSSet<UITouch>, phase: TouchPhase) {
        self.send(touches, phase);
        let left = self.ivars().1.get().saturating_sub(touches.len());
        self.ivars().1.set(left);
        self.setState(match (left, phase) {
            (0, TouchPhase::Cancelled) => UIGestureRecognizerState::Cancelled,
            (0, _) => UIGestureRecognizerState::Ended,
            _ => UIGestureRecognizerState::Changed,
        });
    }

    fn send(&self, touches: &NSSet<UITouch>, phase: TouchPhase) {
        let view = self.view();
        for t in touches.iter() {
            let p = t.locationInView(view.as_deref());
            // Un même `UITouch` suit son doigt du contact au relâchement.
            let finger = Retained::as_ptr(&t) as usize as u64;
            let time_ms = (t.timestamp() * 1000.0) as u64;
            emit(UiEvent::Touch(self.ivars().0, TouchEvent { finger, phase, x: p.x as f32, y: p.y as f32, time_ms }));
        }
    }
}
