//! `Canvas` : widget GTK dessiné par `snapshot` (GSK) avec du texte Pango,
//! comme les vues de GNOME Builder.
//!
//! * dessin : rectangles (`append_color`) et `pango::Layout` (`append_layout`) ;
//! * saisie : `GtkIMMulticontext` (accents, compositions, CJK) relié au
//!   contrôleur de clavier ; le texte composé remonte en `TextInput` ;
//! * souris : contrôleur « legacy » (appui, relâchement, déplacement) avec
//!   comptage des clics, molette en pixels.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, pango};

use nativeui_platform::{
    CanvasAppearance, CanvasFont, CanvasMetrics, CursorShape, DrawOp, FontFamily, Key, KeyEvent,
    Modifiers, MouseButton, PointerEvent, PointerPhase, Shortcut, UiEvent, WidgetId,
};

use crate::extra::Emit;

type ResizeFn = Box<dyn Fn(i32, i32)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct NuiCanvas {
        pub ops: RefCell<Arc<Vec<DrawOp>>>,
        pub font: RefCell<Option<pango::FontDescription>>,
        pub size: Cell<(i32, i32)>,
        pub on_resize: RefCell<Option<ResizeFn>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for NuiCanvas {
        const NAME: &'static str = "NuiCanvas";
        type Type = super::NuiCanvas;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for NuiCanvas {}

    impl WidgetImpl for NuiCanvas {
        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            self.parent_size_allocate(width, height, baseline);
            if self.size.get() != (width, height) {
                self.size.set((width, height));
                if let Some(f) = self.on_resize.borrow().as_ref() {
                    f(width, height);
                }
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let (w, h) = self.size.get();
            snapshot.push_clip(&graphene::Rect::new(0.0, 0.0, w as f32, h as f32));
            let font = self.font.borrow().clone();
            let ops = self.ops.borrow().clone();
            let mut i = 0;
            while i < ops.len() {
                // Suite d'opérations vectorielles : un seul nœud cairo.
                if crate::vector::is_vector(&ops[i]) {
                    let start = i;
                    while i < ops.len() && crate::vector::is_vector(&ops[i]) {
                        i += 1;
                    }
                    let cr =
                        snapshot.append_cairo(&graphene::Rect::new(0.0, 0.0, w as f32, h as f32));
                    crate::vector::render(widget.upcast_ref(), &cr, &ops[start..i]);
                    continue;
                }
                let op = &ops[i];
                i += 1;
                match op {
                    DrawOp::Rect {
                        x,
                        y,
                        width,
                        height,
                        color,
                    } => {
                        snapshot.append_color(
                            &rgba(*color),
                            &graphene::Rect::new(*x, *y, *width, *height),
                        );
                    }
                    DrawOp::Text {
                        x,
                        y,
                        text,
                        color,
                        bold,
                        italic,
                    } => {
                        let layout = widget.create_pango_layout(Some(text));
                        let mut desc = font
                            .clone()
                            .unwrap_or_else(|| pango::FontDescription::from_string("Monospace 11"));
                        if *bold {
                            desc.set_weight(pango::Weight::Bold);
                        }
                        if *italic {
                            desc.set_style(pango::Style::Italic);
                        }
                        layout.set_font_description(Some(&desc));
                        snapshot.save();
                        snapshot.translate(&graphene::Point::new(*x, *y));
                        snapshot.append_layout(&layout, &rgba(*color));
                        snapshot.restore();
                    }
                    _ => {}
                }
            }
            snapshot.pop();
        }
    }
}

glib::wrapper! {
    pub struct NuiCanvas(ObjectSubclass<imp::NuiCanvas>) @extends gtk::Widget;
}

fn rgba(c: nativeui_platform::Color) -> gdk::RGBA {
    gdk::RGBA::new(
        c.r as f32 / 255.0,
        c.g as f32 / 255.0,
        c.b as f32 / 255.0,
        c.a as f32 / 255.0,
    )
}

/// État côté backend d'un canvas.
pub(crate) struct CanvasState {
    widget: NuiCanvas,
    im: gtk::IMMulticontext,
    captured: RefCell<Vec<Shortcut>>,
    font: RefCell<CanvasFont>,
    metrics: Cell<CanvasMetrics>,
    id: WidgetId,
    emit: Emit,
    /// Menu contextuel posé par `Prop::ContextMenu` (ouvert au clic droit).
    pub(crate) context: RefCell<Option<nativeui_platform::Menu>>,
}

impl CanvasState {
    /// Mesure la police et prévient le métier si les dimensions changent.
    fn measure(&self) {
        let desc = font_description(&self.font.borrow());
        let ctx = self.widget.pango_context();
        let m = ctx.metrics(Some(&desc), None);
        let s = pango::SCALE as f32;
        let ascent = m.ascent() as f32 / s;
        let descent = m.descent() as f32 / s;
        let height = (m.height() as f32 / s).max(ascent + descent);
        // Avance réelle d'un glyphe (plus fiable que la moyenne de la police).
        let layout = pango::Layout::new(&ctx);
        layout.set_font_description(Some(&desc));
        layout.set_text(&"M".repeat(64));
        let (_, logical) = layout.extents();
        let char_width = logical.width() as f32 / s / 64.0;
        let metrics = CanvasMetrics {
            char_width,
            line_height: height.ceil(),
            ascent,
        };
        *self.widget.imp().font.borrow_mut() = Some(desc);
        if metrics != self.metrics.get() {
            self.metrics.set(metrics);
            (self.emit)(UiEvent::CanvasMetrics(self.id, metrics));
        }
    }
}

fn font_description(font: &CanvasFont) -> pango::FontDescription {
    let family = match &font.family {
        FontFamily::Monospace => "Monospace".to_string(),
        FontFamily::Ui => gtk::Settings::default()
            .and_then(|s| s.gtk_font_name())
            .map(|n| {
                pango::FontDescription::from_string(&n)
                    .family()
                    .map(|f| f.to_string())
                    .unwrap_or_default()
            })
            .filter(|f| !f.is_empty())
            .unwrap_or_else(|| "Sans".into()),
        FontFamily::Named(n) => format!("{n},Monospace"),
        _ => "Monospace".to_string(),
    };
    let mut desc = pango::FontDescription::new();
    desc.set_family(&family);
    desc.set_absolute_size(font.size as f64 * pango::SCALE as f64);
    desc
}

fn modifiers(state: gdk::ModifierType) -> Modifiers {
    Modifiers {
        primary: state.contains(gdk::ModifierType::CONTROL_MASK),
        shift: state.contains(gdk::ModifierType::SHIFT_MASK),
        alt: state.contains(gdk::ModifierType::ALT_MASK),
    }
}

fn map_key(k: gdk::Key) -> Option<Key> {
    use gdk::Key as G;
    Some(match k {
        G::Left | G::KP_Left => Key::Left,
        G::Right | G::KP_Right => Key::Right,
        G::Up | G::KP_Up => Key::Up,
        G::Down | G::KP_Down => Key::Down,
        G::Home | G::KP_Home => Key::Home,
        G::End | G::KP_End => Key::End,
        G::Page_Up | G::KP_Page_Up => Key::PageUp,
        G::Page_Down | G::KP_Page_Down => Key::PageDown,
        G::Insert | G::KP_Insert => Key::Insert,
        G::Delete | G::KP_Delete => Key::Delete,
        G::BackSpace => Key::Backspace,
        G::Return | G::KP_Enter | G::ISO_Enter => Key::Enter,
        G::Tab | G::ISO_Left_Tab | G::KP_Tab => Key::Tab,
        G::Escape => Key::Escape,
        G::space | G::KP_Space => Key::Space,
        k => {
            let name = k.name().map(|n| n.to_string()).unwrap_or_default();
            if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()) {
                return Some(Key::F(n));
            }
            let c = k.to_lower().to_unicode()?;
            if c.is_control() {
                return None;
            }
            Key::Char(c)
        }
    })
}

pub(crate) fn canvas(id: WidgetId, emit: Emit) -> (gtk::Widget, Rc<CanvasState>) {
    let widget: NuiCanvas = glib::Object::new();
    widget.set_focusable(true);
    widget.set_can_focus(true);
    widget.set_hexpand(true);
    widget.set_vexpand(true);
    widget.set_overflow(gtk::Overflow::Hidden);

    let im = gtk::IMMulticontext::new();
    im.set_client_widget(Some(&widget));
    let state = Rc::new(CanvasState {
        widget: widget.clone(),
        im: im.clone(),
        captured: RefCell::new(Vec::new()),
        context: RefCell::new(None),
        font: RefCell::new(CanvasFont::default()),
        metrics: Cell::new(CanvasMetrics::default()),
        id,
        emit: emit.clone(),
    });

    {
        let e = emit.clone();
        *widget.imp().on_resize.borrow_mut() = Some(Box::new(move |w, h| {
            e(UiEvent::CanvasResized(id, w as f32, h as f32))
        }));
    }
    // L'échelle ou la police système peuvent changer les mesures.
    {
        let st = Rc::downgrade(&state);
        widget.connect_realize(move |_| {
            if let Some(s) = st.upgrade() {
                s.measure();
            }
        });
    }

    // Thème du système (sombre/clair) : à la réalisation puis à chaque changement.
    {
        let e = emit.clone();
        let send = move |sm: &adw::StyleManager| {
            e(UiEvent::CanvasAppearance(
                id,
                CanvasAppearance {
                    dark: sm.is_dark(),
                    ..Default::default()
                },
            ));
        };
        let sm = adw::StyleManager::default();
        let s2 = send.clone();
        widget.connect_realize(move |_| s2(&adw::StyleManager::default()));
        sm.connect_dark_notify(move |sm| send(sm));
    }

    // ── Saisie de texte ──
    {
        let e = emit.clone();
        im.connect_commit(move |_, text| {
            if !text.is_empty() {
                e(UiEvent::TextInput(id, text.to_string()));
            }
        });
    }
    // Composition (preedit) : texte provisoire et position du curseur.
    {
        let e = emit.clone();
        im.connect_preedit_changed(move |im| {
            let (text, _attrs, cursor_chars) = im.preedit_string();
            let text = text.to_string();
            let cursor = text
                .char_indices()
                .nth(cursor_chars.max(0) as usize)
                .map_or(text.len(), |(i, _)| i);
            e(UiEvent::TextPreedit(
                id,
                nativeui_platform::Preedit { text, cursor },
            ));
        });
        let e = emit.clone();
        im.connect_preedit_end(move |_| {
            e(UiEvent::TextPreedit(
                id,
                nativeui_platform::Preedit::default(),
            ))
        });
    }
    let keys = gtk::EventControllerKey::new();
    keys.set_im_context(Some(&im));
    {
        let (e, st) = (emit.clone(), Rc::downgrade(&state));
        keys.connect_key_pressed(move |_, keyval, _code, mods| {
            let Some(key) = map_key(keyval) else {
                return glib::Propagation::Proceed;
            };
            let modifiers = modifiers(mods);
            let shortcut = modifiers.primary || modifiers.alt;
            if shortcut {
                let captured = st.upgrade().map(|s| {
                    s.captured.borrow().iter().any(|c| {
                        c.key == key
                            && c.primary == modifiers.primary
                            && c.alt == modifiers.alt
                            && c.shift == modifiers.shift
                    })
                });
                if captured != Some(true) {
                    // Raccourci de menu : on le laisse filer.
                    return glib::Propagation::Proceed;
                }
            } else if matches!(key, Key::Char(_) | Key::Space) {
                // Texte : déjà transmis par la méthode de saisie.
                return glib::Propagation::Proceed;
            }
            e(UiEvent::KeyPressed(id, KeyEvent { key, modifiers }));
            glib::Propagation::Stop
        });
    }
    widget.add_controller(keys);

    let focus = gtk::EventControllerFocus::new();
    {
        let (e, im2) = (emit.clone(), im.clone());
        focus.connect_enter(move |_| {
            im2.focus_in();
            e(UiEvent::FocusChanged(id, true));
        });
    }
    {
        let (e, im2) = (emit.clone(), im.clone());
        focus.connect_leave(move |_| {
            im2.focus_out();
            e(UiEvent::FocusChanged(id, false));
        });
    }
    widget.add_controller(focus);

    // ── Souris ──
    let pressed = Rc::new(Cell::new(MouseButton::None));
    let last_click = Rc::new(Cell::new((0u32, 0.0f64, 0.0f64, 0u8)));
    let legacy = gtk::EventControllerLegacy::new();
    {
        let (e, w) = (emit.clone(), widget.clone());
        let st_ctx = Rc::downgrade(&state);
        legacy.connect_event(move |_, ev| {
            let Some((sx, sy)) = ev.position() else {
                return glib::Propagation::Proceed;
            };
            // Position relative à la surface : on la ramène au canvas.
            let Some((x, y)) = surface_to_widget(&w, sx, sy) else {
                return glib::Propagation::Proceed;
            };
            let modifiers = modifiers(ev.modifier_state());
            match ev.event_type() {
                gdk::EventType::ButtonPress | gdk::EventType::ButtonRelease => {
                    let Some(b) = ev.downcast_ref::<gdk::ButtonEvent>() else {
                        return glib::Propagation::Proceed;
                    };
                    let button = match b.button() {
                        1 => MouseButton::Primary,
                        2 => MouseButton::Middle,
                        3 => MouseButton::Secondary,
                        _ => return glib::Propagation::Proceed,
                    };
                    let down = ev.event_type() == gdk::EventType::ButtonPress;
                    let mut clicks = 1;
                    if down {
                        w.grab_focus();
                        let (t, lx, ly, n) = last_click.get();
                        let settings = gtk::Settings::default();
                        let delay = settings
                            .as_ref()
                            .map(|s| s.gtk_double_click_time())
                            .unwrap_or(400) as u32;
                        let dist = settings
                            .as_ref()
                            .map(|s| s.gtk_double_click_distance())
                            .unwrap_or(5) as f64;
                        if ev.time().wrapping_sub(t) <= delay
                            && (x - lx).abs() <= dist
                            && (y - ly).abs() <= dist
                        {
                            clicks = if n >= 3 { 1 } else { n + 1 };
                        }
                        last_click.set((ev.time(), x, y, clicks));
                        pressed.set(button);
                    } else {
                        pressed.set(MouseButton::None);
                    }
                    e(UiEvent::Pointer(
                        id,
                        PointerEvent {
                            phase: if down {
                                PointerPhase::Down
                            } else {
                                PointerPhase::Up
                            },
                            x: x as f32,
                            y: y as f32,
                            button,
                            clicks,
                            modifiers,
                        },
                    ));
                    if down && button == MouseButton::Secondary {
                        e(UiEvent::ContextMenuRequested {
                            id,
                            row: None,
                            x: x as f32,
                            y: y as f32,
                        });
                        let menu = st_ctx.upgrade().and_then(|s| s.context.borrow().clone());
                        if let Some(menu) = menu {
                            crate::system::popup_menu(
                                w.upcast_ref(),
                                id,
                                e.clone(),
                                &menu,
                                x as f32,
                                y as f32,
                            );
                        }
                    }
                    glib::Propagation::Stop
                }
                gdk::EventType::MotionNotify => {
                    e(UiEvent::Pointer(
                        id,
                        PointerEvent {
                            phase: PointerPhase::Move,
                            x: x as f32,
                            y: y as f32,
                            button: pressed.get(),
                            clicks: 0,
                            modifiers,
                        },
                    ));
                    glib::Propagation::Proceed
                }
                _ => glib::Propagation::Proceed,
            }
        });
    }
    widget.add_controller(legacy);

    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    {
        let (e, st) = (emit.clone(), Rc::downgrade(&state));
        scroll.connect_scroll(move |c, dx, dy| {
            // Molette : crans → 3 lignes ; pavé tactile : déjà en pixels.
            let factor = if c.unit() == gdk::ScrollUnit::Wheel {
                st.upgrade()
                    .map(|s| s.metrics.get().line_height.max(1.0) * 3.0)
                    .unwrap_or(48.0) as f64
            } else {
                1.0
            };
            e(UiEvent::Scroll(
                id,
                (dx * factor) as f32,
                (dy * factor) as f32,
            ));
            // Un dessin vectoriel (graphique, cadran) ne défile pas : la
            // molette fait défiler la page qui le contient.
            let vector = c
                .widget()
                .and_then(|w| w.downcast::<NuiCanvas>().ok())
                .is_some_and(|w| w.imp().ops.borrow().iter().any(crate::vector::is_vector));
            if vector {
                glib::Propagation::Proceed
            } else {
                glib::Propagation::Stop
            }
        });
    }
    widget.add_controller(scroll);

    // Survol : entrée et sortie du pointeur (cartes, bulles des graphiques).
    let motion = gtk::EventControllerMotion::new();
    {
        let e = emit.clone();
        motion.connect_enter(move |_, x, y| {
            e(UiEvent::Pointer(
                id,
                PointerEvent {
                    phase: PointerPhase::Enter,
                    x: x as f32,
                    y: y as f32,
                    button: MouseButton::None,
                    clicks: 0,
                    modifiers: Modifiers::default(),
                },
            ))
        });
        let e = emit.clone();
        motion.connect_leave(move |_| {
            e(UiEvent::Pointer(
                id,
                PointerEvent {
                    phase: PointerPhase::Leave,
                    x: -1.0,
                    y: -1.0,
                    button: MouseButton::None,
                    clicks: 0,
                    modifiers: Modifiers::default(),
                },
            ))
        });
    }
    widget.add_controller(motion);

    (widget.upcast(), state)
}

pub(crate) fn set_ops(s: &CanvasState, ops: Arc<Vec<DrawOp>>) {
    *s.widget.imp().ops.borrow_mut() = ops;
    s.widget.queue_draw();
}

pub(crate) fn set_font(s: &CanvasState, font: CanvasFont) {
    *s.font.borrow_mut() = font;
    s.measure();
    s.widget.queue_draw();
}

pub(crate) fn set_cursor(s: &CanvasState, shape: CursorShape) {
    s.widget.set_cursor_from_name(Some(match shape {
        CursorShape::Default => "default",
        CursorShape::Text => "text",
        CursorShape::Pointer => "pointer",
        _ => "default",
    }));
}

pub(crate) fn set_captured(s: &CanvasState, list: Vec<Shortcut>) {
    *s.captured.borrow_mut() = list;
}

/// Coordonnées d'un évènement (relatives à la surface de la fenêtre) →
/// coordonnées dans `w`.
fn surface_to_widget(w: &impl IsA<gtk::Widget>, x: f64, y: f64) -> Option<(f64, f64)> {
    let native = w.native()?;
    let (ox, oy) = native.surface_transform();
    let p = native.compute_point(w, &graphene::Point::new((x - ox) as f32, (y - oy) as f32))?;
    Some((p.x() as f64, p.y() as f64))
}

pub(crate) fn set_caret(s: &CanvasState, x: f32, y: f32, w: f32, h: f32) {
    s.im.set_cursor_location(&gdk::Rectangle::new(
        x as i32,
        y as i32,
        w.max(1.0) as i32,
        h as i32,
    ));
}

pub(crate) fn focus(s: &CanvasState) {
    s.widget.grab_focus();
}
