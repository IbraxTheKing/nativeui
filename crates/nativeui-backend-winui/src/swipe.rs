//! Geste de navigation du pavé tactile (`Prop::SwipePages`).
//!
//! WinUI n'a pas de geste « page précédente » : c'est Edge qui a fixé
//! l'usage. Une pastille fléchée sort du bord pendant le balayage ; elle se
//! remplit quand le geste est assez long, et la page change. Revenir sur ses
//! pas la fait rentrer.
//!
//! Un pavé de précision envoie une suite de petits `PointerWheelChanged`
//! horizontaux, sans dire quand les doigts se lèvent : le geste finit quand
//! ils cessent, ou un court instant après le seuil. La molette inclinée d'une
//! souris (crans entiers) ne compte pas.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use nativeui_platform::{StackTransition, SwipeDirection, SwipePages, UiEvent, WidgetId};
use windows_core::{EventRevoker, Interface, Result};

use crate::bindings::*;
use crate::{backend, xaml};

/// Cran de molette (`WHEEL_DELTA`).
const NOTCH: i32 = 120;
/// Course avant que la pastille paraisse, puis jusqu'au changement de page.
const SLACK: f32 = 16.0;
const TRAVEL: f32 = 220.0;
/// Silence qui termine le geste ; délai pour se raviser une fois le seuil
/// passé ; silence qui termine l'élan après un changement de page.
const QUIET: Duration = Duration::from_millis(140);
const SETTLE: Duration = Duration::from_millis(220);
const COAST: Duration = Duration::from_millis(180);
const CHIP: f32 = 44.0;

struct Chip {
    root: UIElement,
    accent: UIElement,
    accent_icon: UIElement,
}

#[derive(Default)]
struct Gesture {
    pages: SwipePages,
    hooked: bool,
    /// Somme des déplacements : négative vers la page précédente.
    sum: f32,
    active: Option<SwipeDirection>,
    /// Le seuil est passé depuis cet instant.
    armed: Option<Instant>,
    last: Option<Instant>,
    /// La page a changé : le reste de l'élan est ignoré.
    coasting: bool,
    /// Changement à annoncer une fois la page mise en place.
    announce: Option<(Instant, SwipeDirection)>,
    chip: Option<Chip>,
    timer: Option<(DispatcherQueueTimer, EventRevoker)>,
}

thread_local! {
    static GESTURES: RefCell<HashMap<WidgetId, Gesture>> = RefCell::default();
}

fn with<R>(id: WidgetId, f: impl FnOnce(&mut Gesture) -> R) -> Option<R> {
    GESTURES.with(|g| g.try_borrow_mut().ok()?.get_mut(&id).map(f))
}

/// Pages atteintes ; écoute le pavé tactile à la première utilisation.
pub(crate) fn set_pages(id: WidgetId, pages: SwipePages) {
    let hooked = GESTURES.with(|g| {
        let mut g = g.borrow_mut();
        let g = g.entry(id).or_default();
        g.pages = pages;
        g.hooked
    });
    if !hooked && pages != SwipePages::default() {
        // L'arbre des widgets est en cours de modification.
        backend::post(Box::new(move || {
            if with(id, |g| g.hooked) != Some(false) {
                return;
            }
            // Pas encore dans une fenêtre : au prochain appel.
            let Some(w) = backend::window_of(id) else { return };
            match listen(id, w.page_host()) {
                Ok(()) => {
                    with(id, |g| g.hooked = true);
                }
                Err(e) => eprintln!("NativeUI (WinUI) : geste de navigation : {e}"),
            }
        }));
    }
}

/// Écoute toute la surface de la page : un élément sans fond ne reçoit rien
/// là où il est vide, d'où le fond transparent.
fn listen(id: WidgetId, host: &Grid) -> Result<()> {
    host.cast::<IPanel>()?.SetBackground(&xaml::transparent()?)?;
    let ui = host.cast::<IUIElement>()?;
    // Même traité par une zone défilante, qui n'a que faire de l'horizontal.
    let wheel = PointerEventHandler::new(move |sender, args| {
        let (Ok(s), Ok(a)) = (sender.ok(), args.ok()) else { return };
        let _ = s.cast::<UIElement>().and_then(|el| on_wheel(id, &el, a));
    });
    std::mem::forget(ui.PointerWheelChanged(move |_, _| eprintln!("DBG plain wheel"))?);
    std::mem::forget(ui.PointerMoved(move |_, _| eprintln!("DBG moved"))?);
    eprintln!("DBG hook");
    ui.AddHandler(&UIElement::PointerWheelChangedEvent()?, &boxed(wheel)?, true)?;
    // Boutons « précédent » et « suivant » d'une souris.
    let released = PointerEventHandler::new(move |sender, args| {
        let (Ok(s), Ok(a)) = (sender.ok(), args.ok()) else { return };
        let _ = s.cast::<UIElement>().and_then(|el| {
            let d = match kind(&el, a)? {
                PointerUpdateKind::XButton1Released => SwipeDirection::Back,
                PointerUpdateKind::XButton2Released => SwipeDirection::Forward,
                _ => return Ok(()),
            };
            a.cast::<IPointerRoutedEventArgs>()?.SetHandled(true)?;
            commit(id, d);
            run_timer(id)
        });
    });
    ui.AddHandler(&UIElement::PointerReleasedEvent()?, &boxed(released)?, true)
}

/// Délégué tel que WinRT le désigne dans une boîte `IReference<T>` :
/// `delegate({IID})`. Les liaisons le signent comme une interface ; XAML ne
/// reconnaît alors pas la boîte, et `AddHandler` n'appelle jamais personne.
#[repr(transparent)]
#[derive(Clone)]
struct Delegate(PointerEventHandler);

// SAFETY : même représentation que le délégué, qui ne contient qu'un
// identifiant de widget et que XAML n'appelle que sur le fil de l'interface.
unsafe impl Send for Delegate {}
unsafe impl Sync for Delegate {}
unsafe impl Interface for Delegate {
    type Vtable = <PointerEventHandler as Interface>::Vtable;
    const IID: windows_core::GUID = <PointerEventHandler as Interface>::IID;
}
impl windows_core::RuntimeType for Delegate {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::new().push_slice(b"delegate({a48a71e1-8bb4-5597-9e31-903a3f6a04fb})");
}

/// `AddHandler` attend un objet WinRT : un délégué seul n'en est pas un.
fn boxed(h: PointerEventHandler) -> Result<windows_core::IInspectable> {
    windows_reference::IReference::<Delegate>::from(Delegate(h)).cast()
}

/// Widget détruit.
pub(crate) fn forget(id: WidgetId) {
    let gone = GESTURES.with(|g| g.try_borrow_mut().ok().and_then(|mut g| g.remove(&id)));
    if let Some(g) = gone {
        stop_timer(g.timer);
    }
}

fn properties(el: &UIElement, a: &PointerRoutedEventArgs) -> Result<IPointerPointProperties> {
    a.cast::<IPointerRoutedEventArgs>()?.GetCurrentPoint(el)?.cast::<IPointerPoint>()?.Properties()?.cast()
}

fn kind(el: &UIElement, a: &PointerRoutedEventArgs) -> Result<PointerUpdateKind> {
    properties(el, a)?.PointerUpdateKind()
}

fn on_wheel(id: WidgetId, el: &UIElement, a: &PointerRoutedEventArgs) -> Result<()> {
    let p = properties(el, a)?;
    let delta = p.MouseWheelDelta()?;
    let horizontal = p.IsHorizontalMouseWheel()?;
    eprintln!("DBG wheel {delta} h={horizontal}");
    let rtl = el.cast::<IFrameworkElement>()?.FlowDirection()? == FlowDirection::RightToLeft;
    enum Do {
        Nothing,
        Follow,
        Start(SwipeDirection),
    }
    let now = Instant::now();
    let step = with(id, |g| {
        if g.coasting {
            // Tout l'élan, vertical compris, prolonge l'attente.
            g.last = Some(now);
            return Do::Follow;
        }
        if !horizontal {
            // Un défilement vertical qui dérive n'est pas un geste.
            if g.active.is_none() {
                g.sum = 0.0;
            }
            return Do::Nothing;
        }
        if g.active.is_none() && delta % NOTCH == 0 {
            return Do::Nothing;
        }
        if g.active.is_none() && g.last.is_some_and(|l| now - l > QUIET) {
            g.sum = 0.0;
        }
        g.last = Some(now);
        g.sum += delta as f32;
        if g.active.is_some() {
            return Do::Follow;
        }
        if g.sum.abs() < SLACK {
            return Do::Nothing;
        }
        let d = if (g.sum < 0.0) != rtl { SwipeDirection::Back } else { SwipeDirection::Forward };
        if g.pages.target(d).is_none() {
            return Do::Nothing;
        }
        Do::Start(d)
    });
    match step.unwrap_or(Do::Nothing) {
        Do::Nothing => return Ok(()),
        Do::Start(d) => {
            // Le bord d'où sort la pastille : celui dont les doigts s'éloignent.
            let left = (d == SwipeDirection::Back) != rtl;
            let chip = show_chip(id, left).ok();
            with(id, |g| {
                g.active = Some(d);
                g.chip = chip;
            });
        }
        Do::Follow => {}
    }
    follow(id, rtl)?;
    a.cast::<IPointerRoutedEventArgs>()?.SetHandled(true)?;
    run_timer(id)
}

/// Avancée du geste (0 à 1, seuil atteint) dans son propre sens.
fn progress(g: &Gesture, rtl: bool) -> f32 {
    let Some(d) = g.active else { return 0.0 };
    let forward = (d == SwipeDirection::Forward) != rtl;
    let course = if forward { g.sum } else { -g.sum };
    ((course - SLACK) / (TRAVEL - SLACK)).clamp(0.0, 1.0)
}

/// Place la pastille selon l'avancée.
fn follow(id: WidgetId, rtl: bool) -> Result<()> {
    with(id, |g| {
        let p = progress(g, rtl);
        let full = p >= 1.0;
        g.armed = if full { g.armed.or_else(|| Some(Instant::now())) } else { None };
        // La course au-delà du seuil ne s'accumule pas : se raviser reste
        // immédiat.
        g.sum = g.sum.clamp(-TRAVEL * 1.15, TRAVEL * 1.15);
        let (Some(c), Some(d)) = (&g.chip, g.active) else { return Ok(()) };
        let left = (d == SwipeDirection::Back) != rtl;
        let x = (CHIP + 20.0) * p - CHIP;
        let root = c.root.cast::<IUIElement>()?;
        root.SetTranslation(windows_numerics::Vector3 { x: if left { x } else { -x }, y: 0.0, z: 0.0 })?;
        root.SetOpacity((p * 2.0).min(1.0) as f64)?;
        for e in [&c.accent, &c.accent_icon] {
            e.cast::<IUIElement>()?.SetOpacity(if full { 1.0 } else { 0.0 })?;
        }
        Ok(())
    })
    .unwrap_or(Ok(()))
}

fn show_chip(id: WidgetId, left: bool) -> Result<Chip> {
    let side = if left { "Left" } else { "Right" };
    let round = format!("Width=\"{CHIP}\" Height=\"{CHIP}\" CornerRadius=\"{}\"", CHIP / 2.0);
    let root = crate::extra::load(
        "Border",
        &format!(
            "{round} HorizontalAlignment=\"{side}\" VerticalAlignment=\"Center\" IsHitTestVisible=\"False\" Opacity=\"0\" BorderThickness=\"1\" \
             Background=\"{{ThemeResource SolidBackgroundFillColorQuarternaryBrush}}\" BorderBrush=\"{{ThemeResource ControlStrokeColorDefaultBrush}}\""
        ),
    )?;
    let accent = crate::extra::load("Border", "Opacity=\"0\" CornerRadius=\"21\" Background=\"{ThemeResource AccentFillColorDefaultBrush}\"")?;
    let glyph = if left { "&#xE72B;" } else { "&#xE72A;" };
    let icon = |brush: &str, opacity: u8| {
        crate::extra::load("FontIcon", &format!("Glyph=\"{glyph}\" FontSize=\"16\" Opacity=\"{opacity}\" Foreground=\"{{ThemeResource {brush}}}\""))
    };
    let (plain, accent_icon) = (icon("TextFillColorPrimaryBrush", 1)?, icon("TextOnAccentFillColorPrimaryBrush", 0)?);
    let layers = Grid::new()?;
    for l in [&plain, &accent, &accent_icon] {
        xaml::append(&layers, l)?;
    }
    for e in [&root, &accent, &accent_icon] {
        e.cast::<IUIElement>()?.SetOpacityTransition(&crate::extra::load_as::<ScalarTransition>("ScalarTransition", "Duration=\"0:0:0.12\"")?)?;
    }
    root.cast::<IBorder>()?.SetChild(&layers)?;
    let window = backend::window_of(id).ok_or_else(windows_core::Error::empty)?;
    window.add_page_overlay(&root)?;
    Ok(Chip { root, accent, accent_icon })
}

/// Affiche la page visée ; l'annonce suit, la transition une fois lancée.
fn commit(id: WidgetId, d: SwipeDirection) {
    let Some(Some(page)) = with(id, |g| g.pages.target(d)) else { return };
    let transition = if d == SwipeDirection::Back { StackTransition::SlideBack } else { StackTransition::SlideForward };
    if let Err(e) = backend::show_page(id, page, transition) {
        eprintln!("NativeUI (WinUI) : changement de page : {e}");
    }
    with(id, |g| {
        g.coasting = true;
        g.last = Some(Instant::now());
        g.announce = Some((Instant::now() + Duration::from_millis(50), d));
    });
    finish(id);
}

/// Le geste est fini, mené à son terme ou non : la pastille s'efface.
fn finish(id: WidgetId) {
    with(id, |g| {
        g.active = None;
        g.armed = None;
        g.sum = 0.0;
        if let Some(c) = &g.chip {
            let _ = c.root.cast::<IUIElement>().and_then(|u| u.SetOpacity(0.0));
        }
    });
}

/// Suit le temps qui passe, tant qu'il se passe quelque chose.
fn run_timer(id: WidgetId) -> Result<()> {
    if with(id, |g| g.timer.is_some()) != Some(false) {
        return Ok(());
    }
    let t = DispatcherQueue::GetForCurrentThread()?.cast::<IDispatcherQueue>()?.CreateTimer()?;
    let it = t.cast::<IDispatcherQueueTimer>()?;
    it.SetInterval(windows_time::TimeSpan { duration: 20 * 10_000 })?;
    it.SetIsRepeating(true)?;
    let tick = it.Tick(move |_, _| on_tick(id))?;
    it.Start()?;
    with(id, |g| g.timer = Some((t, tick)));
    Ok(())
}

fn stop_timer(t: Option<(DispatcherQueueTimer, EventRevoker)>) {
    if let Some((t, _)) = t {
        let _ = t.cast::<IDispatcherQueueTimer>().and_then(|t| t.Stop());
    }
}

fn on_tick(id: WidgetId) {
    let now = Instant::now();
    let announce = with(id, |g| g.announce.take_if(|(at, _)| now >= *at).map(|(_, d)| d)).flatten();
    if let Some(d) = announce {
        backend::emit(UiEvent::PageSwiped(id, d));
    }
    let done = with(id, |g| {
        let quiet = g.last.map_or(Duration::MAX, |l| now - l);
        let armed = g.armed.is_some_and(|a| quiet > QUIET || now - a > SETTLE);
        (g.active.filter(|_| armed), g.active.is_some() && quiet > QUIET)
    });
    match done {
        Some((Some(d), _)) => commit(id, d),
        Some((None, true)) => finish(id),
        _ => {}
    }
    // Plus rien en cours : la pastille effacée est retirée, le minuteur aussi.
    let idle = with(id, |g| {
        let quiet = g.last.map_or(Duration::MAX, |l| now - l);
        if g.active.is_some() || g.announce.is_some() || quiet <= QUIET + COAST {
            return None;
        }
        g.coasting = false;
        Some((g.chip.take(), g.timer.take()))
    });
    if let Some(Some((chip, timer))) = idle {
        if let (Some(c), Some(w)) = (chip, backend::window_of(id)) {
            let _ = w.remove_page_overlay(&c.root);
        }
        // Pas depuis son propre appel : il est encore en cours.
        let _ = timer.as_ref().map(|(t, _)| t.cast::<IDispatcherQueueTimer>().and_then(|t| t.Stop()));
        RETIRED.with(|r| *r.borrow_mut() = timer);
    }
}

thread_local! {
    /// Dernier minuteur arrêté, gardé jusqu'au suivant.
    static RETIRED: RefCell<Option<(DispatcherQueueTimer, EventRevoker)>> = const { RefCell::new(None) };
}
