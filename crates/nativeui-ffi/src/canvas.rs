//! Surface dessinée : de quoi écrire un widget depuis un autre langage.
//!
//! Le composant ne rend jamais de valeur à NativeUI : il reçoit des événements
//! (taille, souris, clavier) et répond, quand il veut, par un dessin et une
//! taille. Voir `docs/ffi/composants.md`.

use std::cell::RefCell;
use std::ffi::c_char;
use std::fmt::Write;
use std::rc::Rc;

use nativeui::{Canvas, Color, DrawOp};
use nativeui_platform::{
    Drawing, FontWeight, Key, KeyEvent, Modifiers, MouseButton, Paint, Path, PathSeg, PointerEvent, PointerPhase, Rect, Shortcut, Stroke, TextAlign,
    TextBaseline, UiEvent,
};

use crate::event::*;
use crate::registry::{self, get, register, Object};
use crate::status::{err, invalid, pointer, status, NuiStatus, Res, NUI_ERROR_INVALID_STATE, NUI_ERROR_NULL_ARGUMENT};
use crate::text::{give, put, text};
use crate::types::*;

/// Dessin en cours : opérations finies, et tracé pas encore peint.
#[derive(Default)]
pub(crate) struct Sketch {
    drawing: Drawing,
    path: Path,
    clips: usize,
}
pub(crate) type SketchCell = Rc<RefCell<Sketch>>;

// ── Surface ───────────────────────────────────────────────────────────────

/// Crée une surface vide. Elle émet `NUI_EVENT_RESIZED`, les événements
/// `NUI_EVENT_POINTER_…`, `NUI_EVENT_SCROLLED`, `NUI_EVENT_KEY_PRESSED`,
/// `NUI_EVENT_TEXT_INPUT` et `NUI_EVENT_APPEARANCE_CHANGED`.
///
/// Lui donner un rôle et un nom accessibles : un lecteur d'écran ne voit pas un
/// dessin.
#[no_mangle]
pub unsafe extern "C" fn nui_canvas_create() -> *mut NuiCanvas {
    pointer(|| {
        registry::ready()?;
        register(Object::Canvas(Canvas::new()))
    })
}

/// Remplace ce que montre la surface par une copie de `drawing`. À refaire
/// quand la taille ou le contenu change. Un tracé que rien n'a peint est ignoré.
#[no_mangle]
pub unsafe extern "C" fn nui_canvas_set_drawing(canvas: *mut NuiCanvas, drawing: *mut NuiDrawing) -> NuiStatus {
    status(|| {
        let (canvas, sketch) = (get(canvas)?, get(drawing)?);
        let ops = {
            let s = sketch.borrow();
            let mut ops = s.drawing.ops.clone();
            ops.extend((0..s.clips).map(|_| DrawOp::PopClip));
            ops
        };
        canvas.draw(ops);
        Ok(())
    })
}

/// Taille actuelle, en pixels logiques ; 0 tant que la surface n'est pas à
/// l'écran.
#[no_mangle]
pub unsafe extern "C" fn nui_canvas_size(canvas: *mut NuiCanvas, width: *mut i32, height: *mut i32) -> NuiStatus {
    status(|| {
        let (w, h) = pixels(get(canvas)?.size());
        put(width, || Ok(w))?;
        put(height, || Ok(h))
    })
}

/// Sans dépasser la surface.
pub(crate) fn pixels((w, h): (f32, f32)) -> (i32, i32) {
    (w as i32, h as i32)
}

// ── Dessin ────────────────────────────────────────────────────────────────

/// Crée un dessin vide, à donner à `nui_canvas_set_drawing`. Il peut resservir :
/// voir `nui_drawing_clear`.
///
/// Un tracé se compose (`move_to`, `line_to`, `rect`, `circle`…), puis
/// `nui_drawing_paint` le peint et en commence un autre. Coordonnées en pixels
/// logiques, depuis le coin haut gauche.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_create() -> *mut NuiDrawing {
    pointer(|| {
        registry::ready()?;
        register(Object::Drawing(Rc::default()))
    })
}

unsafe fn change(drawing: *mut NuiDrawing, numbers: &[f64], f: impl FnOnce(&mut Sketch) -> Res<()>) -> NuiStatus {
    status(|| {
        let sketch = get(drawing)?;
        if numbers.iter().any(|n| !n.is_finite()) {
            return invalid("coordonnée infinie ou qui n'est pas un nombre");
        }
        let mut s = sketch.borrow_mut();
        f(&mut s)
    })
}

/// Oublie tout : le dessin est de nouveau vide.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_clear(drawing: *mut NuiDrawing) -> NuiStatus {
    change(drawing, &[], |s| {
        *s = Sketch::default();
        Ok(())
    })
}

/// Commence une ligne au point donné.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_move_to(drawing: *mut NuiDrawing, x: f64, y: f64) -> NuiStatus {
    change(drawing, &[x, y], |s| {
        s.path.move_to(x, y);
        Ok(())
    })
}

fn started(s: &Sketch) -> Res<()> {
    if s.path.is_empty() { err(NUI_ERROR_INVALID_STATE, "aucun tracé commencé : appeler nui_drawing_move_to d'abord") } else { Ok(()) }
}

/// Droite jusqu'au point donné.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_line_to(drawing: *mut NuiDrawing, x: f64, y: f64) -> NuiStatus {
    change(drawing, &[x, y], |s| {
        started(s)?;
        s.path.line_to(x, y);
        Ok(())
    })
}

/// Courbe de Bézier jusqu'à `(x, y)`, par deux points de contrôle.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_cubic_to(drawing: *mut NuiDrawing, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) -> NuiStatus {
    change(drawing, &[x1, y1, x2, y2, x, y], |s| {
        started(s)?;
        s.path.segs.push(PathSeg::CubicTo(point(x1, y1), point(x2, y2), point(x, y)));
        Ok(())
    })
}

/// Arc de cercle, relié par une droite à ce qui précède. Angles en radians : 0
/// à droite, dans le sens des aiguilles d'une montre.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_arc(drawing: *mut NuiDrawing, center_x: f64, center_y: f64, radius: f64, start: f64, sweep: f64) -> NuiStatus {
    change(drawing, &[center_x, center_y, radius, start, sweep], |s| {
        // Au-delà d'un tour, on repasse au même endroit.
        let turn = std::f64::consts::TAU;
        s.path.arc(center_x, center_y, positive(radius)?, start, sweep.clamp(-turn, turn));
        Ok(())
    })
}

/// Relie le dernier point au premier.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_close_path(drawing: *mut NuiDrawing) -> NuiStatus {
    change(drawing, &[], |s| {
        started(s)?;
        s.path.close();
        Ok(())
    })
}

/// Ajoute un rectangle au tracé ; `radius` : rayon des coins, 0 pour des
/// angles droits.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_rect(drawing: *mut NuiDrawing, x: f64, y: f64, width: f64, height: f64, radius: f64) -> NuiStatus {
    change(drawing, &[x, y, width, height, radius], |s| {
        let r = Rect::new(x, y, positive(width)?, positive(height)?);
        s.path.segs.extend(Path::rounded_rect(r, positive(radius)?).segs);
        Ok(())
    })
}

/// Ajoute un cercle au tracé.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_circle(drawing: *mut NuiDrawing, center_x: f64, center_y: f64, radius: f64) -> NuiStatus {
    change(drawing, &[center_x, center_y, radius], |s| {
        s.path.segs.extend(Path::circle(center_x, center_y, positive(radius)?).segs);
        Ok(())
    })
}

/// Peint le tracé, puis en commence un autre. `fill` : couleur de l'intérieur ;
/// `stroke` : couleur du trait, épais de `stroke_width` ; NULL : sans.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_paint(drawing: *mut NuiDrawing, fill: *const NuiColor, stroke: *const NuiColor, stroke_width: f64) -> NuiStatus {
    let (fill, stroke) = (color(fill), color(stroke));
    change(drawing, &[stroke_width], |s| {
        started(s)?;
        let stroke = match stroke {
            Some(c) => Some(Stroke::new(positive(stroke_width)?, c)),
            None => None,
        };
        let path = std::mem::take(&mut s.path);
        if fill.is_some() || stroke.is_some() {
            s.drawing.ops.push(DrawOp::Path { path, fill: fill.map(Paint::Solid), stroke });
        }
        Ok(())
    })
}

/// Écrit une ligne dans la police de l'interface. `horizontal` et `vertical` :
/// ce que `(x, y)` désigne dans le texte, son début, son milieu ou sa fin. Un
/// texte n'interrompt pas le tracé en cours.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_text(
    drawing: *mut NuiDrawing,
    x: f64,
    y: f64,
    content: *const c_char,
    size: f64,
    bold: NuiBool,
    foreground: *const NuiColor,
    horizontal: NuiAlign,
    vertical: NuiAlign,
) -> NuiStatus {
    let foreground = color(foreground);
    change(drawing, &[x, y, size], |s| {
        let Some(color) = foreground else { return err(NUI_ERROR_NULL_ARGUMENT, "foreground : NULL") };
        let align = match horizontal {
            NUI_ALIGN_START => TextAlign::Start,
            NUI_ALIGN_CENTER => TextAlign::Center,
            NUI_ALIGN_END => TextAlign::End,
            _ => return invalid("un texte se place par son début, son milieu ou sa fin"),
        };
        let baseline = match vertical {
            NUI_ALIGN_START => TextBaseline::Top,
            NUI_ALIGN_CENTER => TextBaseline::Middle,
            NUI_ALIGN_END => TextBaseline::Bottom,
            _ => return invalid("un texte se place par son haut, son milieu ou son bas"),
        };
        let weight = if bold != 0 { FontWeight::Bold } else { FontWeight::Regular };
        s.drawing.ops.push(DrawOp::TextAt { x, y, text: text(content, "content")?, size: positive(size)?, weight, color, align, baseline, tabular: true });
        Ok(())
    })
}

/// Limite la suite du dessin à un rectangle, jusqu'à `nui_drawing_pop_clip`.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_push_clip(drawing: *mut NuiDrawing, x: f64, y: f64, width: f64, height: f64) -> NuiStatus {
    change(drawing, &[x, y, width, height], |s| {
        s.drawing.ops.push(DrawOp::PushClip(Rect::new(x, y, positive(width)?, positive(height)?)));
        s.clips += 1;
        Ok(())
    })
}

/// Lève la dernière limite.
#[no_mangle]
pub unsafe extern "C" fn nui_drawing_pop_clip(drawing: *mut NuiDrawing) -> NuiStatus {
    change(drawing, &[], |s| {
        if s.clips == 0 {
            return err(NUI_ERROR_INVALID_STATE, "aucun nui_drawing_push_clip à lever");
        }
        s.clips -= 1;
        s.drawing.ops.push(DrawOp::PopClip);
        Ok(())
    })
}

fn point(x: f64, y: f64) -> nativeui_platform::Point {
    nativeui_platform::Point::new(x, y)
}

fn positive(n: f64) -> Res<f64> {
    if n >= 0.0 { Ok(n) } else { invalid(format!("dimension négative : {n}")) }
}

// ── Événements ────────────────────────────────────────────────────────────

pub(crate) fn pointer_kind(p: PointerPhase) -> i32 {
    match p {
        PointerPhase::Down => NUI_EVENT_POINTER_DOWN,
        PointerPhase::Move => NUI_EVENT_POINTER_MOVED,
        PointerPhase::Up => NUI_EVENT_POINTER_UP,
        PointerPhase::Enter => NUI_EVENT_POINTER_ENTERED,
        PointerPhase::Leave => NUI_EVENT_POINTER_LEFT,
        PointerPhase::Cancel => NUI_EVENT_POINTER_CANCELLED,
    }
}

pub(crate) fn pointer_data(p: &PointerEvent) -> Data {
    let button = match p.button {
        MouseButton::Primary => NUI_POINTER_BUTTON_PRIMARY,
        MouseButton::Middle => NUI_POINTER_BUTTON_MIDDLE,
        MouseButton::Secondary => NUI_POINTER_BUTTON_SECONDARY,
        _ => NUI_POINTER_BUTTON_NONE,
    };
    Data { at: (p.x.into(), p.y.into()), button, clicks: p.clicks.into(), ..Data::default() }
}

/// « Primary+Shift+S », comme dans un menu.
pub(crate) fn key_name(k: &KeyEvent) -> String {
    let m = k.modifiers;
    let mut s = String::new();
    for (on, name) in [(m.primary, "Primary+"), (m.shift, "Shift+"), (m.alt, "Alt+")] {
        if on {
            s += name;
        }
    }
    match k.key {
        Key::Char(c) => s.extend(c.to_uppercase()),
        Key::F(n) => s += &format!("F{n}"),
        other => s += &format!("{other:?}"),
    }
    s
}

// ── Essais ────────────────────────────────────────────────────────────────

unsafe fn act(canvas: *mut NuiCanvas, event: impl FnOnce(nativeui::WidgetId) -> Res<UiEvent>) -> NuiStatus {
    status(|| {
        let id = nativeui::Widget::widget_id(&get(canvas)?);
        registry::context()?.dispatch(event(id)?);
        Ok(())
    })
}

/// Fait comme si la disposition donnait cette taille à la surface.
#[no_mangle]
pub unsafe extern "C" fn nui_test_canvas_resize(canvas: *mut NuiCanvas, width: i32, height: i32) -> NuiStatus {
    act(canvas, |w| Ok(UiEvent::CanvasResized(w, width as f32, height as f32)))
}

/// Souris : `kind` est l'un des `NUI_EVENT_POINTER_…`. Bouton principal, un
/// clic.
#[no_mangle]
pub unsafe extern "C" fn nui_test_canvas_pointer(canvas: *mut NuiCanvas, kind: NuiEventType, x: f64, y: f64) -> NuiStatus {
    act(canvas, |w| {
        use PointerPhase::*;
        let Some(phase) = [Down, Move, Up, Enter, Leave, Cancel].into_iter().find(|p| pointer_kind(*p) == kind) else {
            return invalid(format!("{kind} n'est pas un événement de souris"));
        };
        let (button, clicks) = if matches!(phase, Down | Up) { (MouseButton::Primary, 1) } else { (MouseButton::None, 0) };
        Ok(UiEvent::Pointer(w, PointerEvent { phase, x: x as f32, y: y as f32, button, clicks, modifiers: Modifiers::default() }))
    })
}

/// Touche, écrite comme un raccourci : « Left », « Primary+S ».
#[no_mangle]
pub unsafe extern "C" fn nui_test_canvas_key(canvas: *mut NuiCanvas, key: *const c_char) -> NuiStatus {
    act(canvas, |w| {
        let name = text(key, "key")?;
        let Some(s) = Shortcut::parse(&name) else { return invalid(format!("touche inconnue : {name:?}")) };
        Ok(UiEvent::KeyPressed(w, KeyEvent { key: s.key, modifiers: Modifiers { primary: s.primary, shift: s.shift, alt: s.alt } }))
    })
}

/// Ce que montre la surface, une opération par ligne : le même dessin donne le
/// même texte dans tous les langages.
#[no_mangle]
pub unsafe extern "C" fn nui_test_canvas_drawing(canvas: *mut NuiCanvas) -> *mut c_char {
    pointer(|| Ok(give(&describe(&get(canvas)?.ops()))))
}

fn describe(ops: &[DrawOp]) -> String {
    let n = |v: f64| {
        let v = (v * 100.0).round() / 100.0;
        // Pas de « -0 ».
        if v == 0.0 { "0".into() } else { v.to_string() }
    };
    let c = |c: &Color| format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a);
    let paint = |p: &Paint| match p {
        Paint::Solid(p) => c(p),
        _ => "?".into(),
    };
    let mut out = String::new();
    for op in ops {
        let line = match op {
            DrawOp::Path { path, fill, stroke } => {
                let mut l = String::from("path");
                for s in &path.segs {
                    let _ = match s {
                        PathSeg::MoveTo(p) => write!(l, " M {} {}", n(p.x), n(p.y)),
                        PathSeg::LineTo(p) => write!(l, " L {} {}", n(p.x), n(p.y)),
                        PathSeg::CubicTo(a, b, p) => write!(l, " C {} {} {} {} {} {}", n(a.x), n(a.y), n(b.x), n(b.y), n(p.x), n(p.y)),
                        PathSeg::Close => write!(l, " Z"),
                    };
                }
                if let Some(f) = fill {
                    l += &format!(" fill {}", paint(f));
                }
                if let Some(s) = stroke {
                    l += &format!(" stroke {} {}", paint(&s.paint), n(s.width));
                }
                l
            }
            DrawOp::TextAt { x, y, text, size, weight, color, align, baseline, .. } => {
                format!("text {} {} {text:?} {} {weight:?} {} {align:?} {baseline:?}", n(*x), n(*y), n(*size), c(color))
            }
            DrawOp::PushClip(r) => format!("clip {} {} {} {}", n(r.x), n(r.y), n(r.width), n(r.height)),
            DrawOp::PopClip => "unclip".into(),
            _ => "?".into(),
        };
        out += &line;
        out.push('\n');
    }
    out
}
