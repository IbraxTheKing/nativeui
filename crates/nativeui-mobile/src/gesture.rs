//! Gestes reconnus à partir de contacts bruts.
//!
//! [`GestureRecognizer`] est pur (ni widget, ni horloge) ; [`GestureDetector`]
//! le relie à un widget. Un défilement natif garde ses propres gestes : ne pas
//! en poser un sur une `ScrollArea`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Instant;

use nativeui::{Signal, Timer, Widget};
use nativeui_core::Context;
use nativeui_platform::{
    Capability, MouseButton, PointerPhase, Prop, TouchEvent, TouchPhase, UiEvent,
};

/// Étape d'un geste continu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GesturePhase {
    /// Le geste commence.
    Began,
    /// Le geste continue.
    Changed,
    /// Les doigts se lèvent.
    Ended,
    /// Interrompu : revenir à l'état d'avant le geste.
    Cancelled,
}

/// Sens d'un balayage.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    /// Vers la gauche.
    Left,
    /// Vers la droite.
    Right,
    /// Vers le haut.
    Up,
    /// Vers le bas.
    Down,
}

/// Geste reconnu. Coordonnées dans le widget, en pixels logiques.
#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub enum Gesture {
    /// `count` : 2 pour un double toucher. Le premier toucher a déjà été
    /// annoncé avec `count` à 1, sans attendre.
    #[allow(missing_docs)]
    Tap { x: f32, y: f32, count: u32 },
    /// Équivalent tactile du clic droit.
    #[allow(missing_docs)]
    LongPress { x: f32, y: f32 },
    /// Glissement d'un doigt ; `dx`, `dy` : distance depuis le début.
    #[allow(missing_docs)]
    Pan {
        phase: GesturePhase,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
    },
    /// Balayage : suit un `Pan` terminé assez vite (vitesse en pixels par
    /// seconde).
    #[allow(missing_docs)]
    Swipe { direction: Direction, velocity: f32 },
    /// Pincement à deux doigts, autour de `(x, y)` ; `scale` : 1 au début.
    #[allow(missing_docs)]
    Pinch {
        phase: GesturePhase,
        x: f32,
        y: f32,
        scale: f32,
    },
}

/// Seuils de reconnaissance.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GestureSettings {
    /// Distance en deçà de laquelle un doigt est immobile.
    pub slop: f32,
    /// Durée d'un appui long.
    pub long_press_ms: u64,
    /// Délai et distance au plus entre deux touchers d'un double toucher.
    pub double_tap_ms: u64,
    /// Distance au plus entre deux touchers d'un double toucher.
    pub double_tap_distance: f32,
    /// Vitesse au moins d'un balayage, en pixels par seconde.
    pub swipe_velocity: f32,
}

impl Default for GestureSettings {
    fn default() -> Self {
        Self {
            slop: 10.0,
            long_press_ms: 500,
            double_tap_ms: 300,
            double_tap_distance: 40.0,
            swipe_velocity: 500.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    start: (f32, f32),
    at: (f32, f32),
    since: u64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Idle,
    /// Un doigt posé, immobile : toucher, appui long ou glissement.
    Pressed,
    Panning,
    /// Deux doigts ; distance de départ, dernière échelle.
    Pinching {
        distance: f32,
        scale: f32,
    },
    /// Geste fini mais des doigts restent posés.
    Done,
}

/// Machine à états des gestes d'un widget.
#[derive(Debug)]
pub struct GestureRecognizer {
    settings: GestureSettings,
    state: State,
    fingers: Vec<Finger>,
    /// Positions récentes, pour la vitesse.
    samples: VecDeque<(u64, f32, f32)>,
    last_tap: Option<(u64, f32, f32, u32)>,
}

/// Durée sur laquelle se mesure la vitesse de fin.
const VELOCITY_WINDOW_MS: u64 = 100;

impl GestureRecognizer {
    /// Aucun doigt posé.
    pub fn new(settings: GestureSettings) -> Self {
        Self {
            settings,
            state: State::Idle,
            fingers: Vec::new(),
            samples: VecDeque::new(),
            last_tap: None,
        }
    }

    /// Prend un contact en compte et renvoie les gestes qui en résultent.
    pub fn touch(&mut self, e: &TouchEvent) -> Vec<Gesture> {
        let mut out = Vec::new();
        match e.phase {
            TouchPhase::Began => self.began(e, &mut out),
            TouchPhase::Moved => self.moved(e, &mut out),
            TouchPhase::Ended => {
                self.moved(e, &mut out);
                self.lifted(e, &mut out);
            }
            TouchPhase::Cancelled => {
                self.finish(GesturePhase::Cancelled, &mut out);
                self.last_tap = None;
                self.remove(e.finger);
            }
        }
        out
    }

    /// Instant où l'appui en cours devient long, s'il y en a un.
    pub fn deadline(&self) -> Option<u64> {
        (self.state == State::Pressed).then(|| self.fingers[0].since + self.settings.long_press_ms)
    }

    /// À appeler à l'échéance donnée par [`deadline`](Self::deadline) ; sans
    /// effet si l'appui a changé entre-temps.
    pub fn tick(&mut self, now_ms: u64) -> Option<Gesture> {
        if self.deadline().is_none_or(|d| now_ms < d) {
            return None;
        }
        self.state = State::Done;
        self.last_tap = None;
        let (x, y) = self.fingers[0].at;
        Some(Gesture::LongPress { x, y })
    }

    fn began(&mut self, e: &TouchEvent, out: &mut Vec<Gesture>) {
        // Un `Ended` perdu ne doit pas laisser de doigt fantôme.
        self.fingers.retain(|f| f.id != e.finger);
        self.fingers.push(Finger {
            id: e.finger,
            start: (e.x, e.y),
            at: (e.x, e.y),
            since: e.time_ms,
        });
        match (self.fingers.len(), self.state) {
            (1, _) => {
                self.state = State::Pressed;
                self.samples.clear();
                self.sample(e);
            }
            (2, State::Pressed | State::Panning) => {
                self.finish(GesturePhase::Ended, out);
                let (x, y, distance) = self.spread();
                self.state = State::Pinching {
                    distance: distance.max(1.0),
                    scale: 1.0,
                };
                out.push(Gesture::Pinch {
                    phase: GesturePhase::Began,
                    x,
                    y,
                    scale: 1.0,
                });
            }
            // Un troisième doigt ne change rien au pincement.
            _ => {}
        }
    }

    fn moved(&mut self, e: &TouchEvent, out: &mut Vec<Gesture>) {
        let Some(f) = self.fingers.iter_mut().find(|f| f.id == e.finger) else {
            return;
        };
        if f.at == (e.x, e.y) && e.phase == TouchPhase::Moved {
            return;
        }
        let changed = f.at != (e.x, e.y);
        f.at = (e.x, e.y);
        let (dx, dy) = (e.x - f.start.0, e.y - f.start.1);
        match self.state {
            State::Pressed if dx.hypot(dy) > self.settings.slop => {
                self.sample(e);
                self.state = State::Panning;
                let (x, y) = self.fingers[0].start;
                out.push(Gesture::Pan {
                    phase: GesturePhase::Began,
                    x,
                    y,
                    dx: 0.0,
                    dy: 0.0,
                });
                out.push(Gesture::Pan {
                    phase: GesturePhase::Changed,
                    x: e.x,
                    y: e.y,
                    dx,
                    dy,
                });
            }
            State::Panning => {
                self.sample(e);
                if changed {
                    out.push(Gesture::Pan {
                        phase: GesturePhase::Changed,
                        x: e.x,
                        y: e.y,
                        dx,
                        dy,
                    });
                }
            }
            State::Pinching {
                distance,
                scale: before,
            } => {
                let (x, y, now) = self.spread();
                let scale = now / distance;
                if scale != before {
                    self.state = State::Pinching { distance, scale };
                    out.push(Gesture::Pinch {
                        phase: GesturePhase::Changed,
                        x,
                        y,
                        scale,
                    });
                }
            }
            _ => {}
        }
    }

    fn lifted(&mut self, e: &TouchEvent, out: &mut Vec<Gesture>) {
        if !self.fingers.iter().any(|f| f.id == e.finger) {
            return;
        }
        if self.state == State::Pressed {
            let s = self.settings;
            let count = match self.last_tap {
                Some((t, x, y, n))
                    if e.time_ms.saturating_sub(t) <= s.double_tap_ms
                        && (e.x - x).hypot(e.y - y) <= s.double_tap_distance =>
                {
                    n + 1
                }
                _ => 1,
            };
            self.last_tap = Some((e.time_ms, e.x, e.y, count));
            out.push(Gesture::Tap {
                x: e.x,
                y: e.y,
                count,
            });
        } else {
            self.last_tap = None;
            let pinched_with_other = matches!(self.state, State::Pinching { .. })
                && self.fingers.iter().skip(2).any(|f| f.id == e.finger);
            if !pinched_with_other {
                self.finish(GesturePhase::Ended, out);
            }
        }
        self.remove(e.finger);
    }

    /// Termine le geste continu en cours.
    fn finish(&mut self, phase: GesturePhase, out: &mut Vec<Gesture>) {
        match self.state {
            State::Panning => {
                let f = self.fingers[0];
                let ((x, y), (sx, sy)) = (f.at, f.start);
                out.push(Gesture::Pan {
                    phase,
                    x,
                    y,
                    dx: x - sx,
                    dy: y - sy,
                });
                // Un second doigt posé n'est pas un lâcher : pas de balayage.
                if phase == GesturePhase::Ended && self.fingers.len() == 1 {
                    out.extend(self.swipe());
                }
            }
            State::Pinching { scale, .. } => {
                let (x, y, _) = self.spread();
                out.push(Gesture::Pinch { phase, x, y, scale });
            }
            _ => {}
        }
        self.state = State::Done;
    }

    fn swipe(&self) -> Option<Gesture> {
        let (&(t0, x0, y0), &(t1, x1, y1)) = (self.samples.front()?, self.samples.back()?);
        let seconds = t1.saturating_sub(t0) as f32 / 1000.0;
        if seconds <= 0.0 {
            return None;
        }
        let (vx, vy) = ((x1 - x0) / seconds, (y1 - y0) / seconds);
        let (velocity, direction) = if vx.abs() >= vy.abs() {
            (
                vx.abs(),
                if vx < 0.0 {
                    Direction::Left
                } else {
                    Direction::Right
                },
            )
        } else {
            (
                vy.abs(),
                if vy < 0.0 {
                    Direction::Up
                } else {
                    Direction::Down
                },
            )
        };
        (velocity >= self.settings.swipe_velocity).then_some(Gesture::Swipe {
            direction,
            velocity,
        })
    }

    fn sample(&mut self, e: &TouchEvent) {
        self.samples.push_back((e.time_ms, e.x, e.y));
        // Garde toujours deux points, sans quoi il n'y a pas de vitesse.
        while self.samples.len() > 2
            && e.time_ms.saturating_sub(self.samples[0].0) > VELOCITY_WINDOW_MS
        {
            self.samples.pop_front();
        }
    }

    /// Milieu et écart des deux premiers doigts.
    fn spread(&self) -> (f32, f32, f32) {
        let (a, b) = (self.fingers[0].at, self.fingers[1].at);
        (
            (a.0 + b.0) / 2.0,
            (a.1 + b.1) / 2.0,
            (a.0 - b.0).hypot(a.1 - b.1),
        )
    }

    fn remove(&mut self, finger: u64) {
        self.fingers.retain(|f| f.id != finger);
        if self.fingers.is_empty() {
            self.state = State::Idle;
        }
    }
}

struct DetectorState {
    recognizer: RefCell<GestureRecognizer>,
    recognized: Signal<Gesture>,
    started: Instant,
}

impl DetectorState {
    fn feed(self: &Rc<Self>, e: &TouchEvent) {
        let (gestures, deadline) = {
            let mut r = self.recognizer.borrow_mut();
            (r.touch(e), r.deadline())
        };
        for g in gestures {
            self.recognized.emit(&g);
        }
        if let Some(d) = deadline.filter(|_| e.phase == TouchPhase::Began) {
            let weak = Rc::downgrade(self);
            Timer::single_shot(d.saturating_sub(e.time_ms), move || {
                let Some(s) = weak.upgrade() else { return };
                let g = s.recognizer.borrow_mut().tick(d);
                if let Some(g) = g {
                    s.recognized.emit(&g);
                }
            });
        }
    }
}

/// Reconnaît les gestes faits sur un widget ; vit autant que lui.
///
/// Avec la capacité `Touch`, il écoute les doigts sur n'importe quel widget.
/// Sans elle (desktop), il suit le bouton principal de la souris sur un
/// `Canvas`.
#[derive(Clone)]
pub struct GestureDetector {
    state: Rc<DetectorState>,
}

impl GestureDetector {
    /// Écoute les contacts du widget, avec les seuils par défaut.
    pub fn attach(widget: &dyn Widget) -> Self {
        Self::with_settings(widget, GestureSettings::default())
    }

    /// Écoute les contacts du widget, avec ces seuils.
    pub fn with_settings(widget: &dyn Widget, settings: GestureSettings) -> Self {
        let c = Context::current();
        let state = Rc::new(DetectorState {
            recognizer: RefCell::new(GestureRecognizer::new(settings)),
            recognized: Signal::new(),
            started: Instant::now(),
        });
        let touch = c.capabilities().supports(Capability::Touch);
        if touch {
            c.set(widget.widget_id(), Prop::ReportTouch(true));
        }
        let s = state.clone();
        c.add_handler(
            widget.widget_id(),
            Rc::new(move |e| match e {
                UiEvent::Touch(_, t) => s.feed(t),
                UiEvent::Pointer(_, p) if !touch => {
                    let phase = match p.phase {
                        PointerPhase::Down if p.button == MouseButton::Primary => TouchPhase::Began,
                        PointerPhase::Move => TouchPhase::Moved,
                        PointerPhase::Up => TouchPhase::Ended,
                        PointerPhase::Cancel => TouchPhase::Cancelled,
                        _ => return,
                    };
                    s.feed(&TouchEvent {
                        finger: 0,
                        phase,
                        x: p.x,
                        y: p.y,
                        time_ms: s.started.elapsed().as_millis() as u64,
                    });
                }
                _ => {}
            }),
        );
        Self { state }
    }

    /// Un geste est reconnu.
    pub fn recognized(&self) -> &Signal<Gesture> {
        &self.state.recognized
    }
}
