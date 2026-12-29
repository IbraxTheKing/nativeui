//! Animations : opacité, décalage et échelle d'un widget, ou valeur libre.
//!
//! Le métier interpole et pousse `Prop::Opacity`, `Prop::Translation` et
//! `Prop::Scale` à chaque image (≈ 60 par seconde) ; chaque backend les
//! applique à l'élément natif (`UIElement.Opacity` / `Translation` / `Scale`
//! sous WinUI, `gtk_widget_set_opacity` et une transformation GSK sous GTK,
//! `CALayer` sous AppKit). Les courbes sont celles des systèmes
//! ([`Easing`]) et les durées sont fixées par l'appelant d'après les HIG de
//! chaque plateforme.
//!
//! Quand le système demande moins d'animations (réglage d'accessibilité),
//! chaque animation saute directement à sa fin.
//!
//! Une nouvelle animation d'une même propriété d'un même widget remplace la
//! précédente (pas de conflit d'images).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use nativeui_platform::{Easing, Prop, WidgetId};

use crate::widget::{ctx, Widget};

/// Durées de référence (millisecondes).
pub mod durations {
    /// Petit changement d'état (survol, sélection).
    pub const FAST: u64 = 167;
    /// Entrée d'un élément / d'une page (Frame WinUI, AdwNavigationView).
    pub const NORMAL: u64 = 333;
    /// Déplacement d'un élément déjà visible, transformation d'une carte.
    pub const SLOW: u64 = 500;
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Channel {
    Opacity,
    Translation,
    Scale,
    Custom(u64),
}

thread_local! {
    static GENERATIONS: RefCell<HashMap<(WidgetId, Channel), u64>> = RefCell::new(HashMap::new());
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

fn next_generation() -> u64 {
    NEXT.with(|n| {
        let v = n.get();
        n.set(v + 1);
        v
    })
}

enum Track {
    Opacity(f64, f64),
    Translation((f64, f64), (f64, f64)),
    Scale((f64, f64), (f64, f64)),
    Custom(Box<dyn FnMut(f64)>),
}

impl Track {
    fn channel(&self, custom: u64) -> Channel {
        match self {
            Track::Opacity(..) => Channel::Opacity,
            Track::Translation(..) => Channel::Translation,
            Track::Scale(..) => Channel::Scale,
            Track::Custom(_) => Channel::Custom(custom),
        }
    }
}

/// Animation d'un widget (`QPropertyAnimation`).
///
/// ```no_run
/// # use nativeui::prelude::*;
/// # let page = Label::new("");
/// Animation::new(&page)
///     .duration(durations::NORMAL)
///     .easing(Easing::Decelerate)
///     .opacity(0.0, 1.0)
///     .translate((0.0, 24.0), (0.0, 0.0))
///     .start();
/// ```
pub struct Animation {
    target: WidgetId,
    duration: u64,
    delay: u64,
    easing: Easing,
    tracks: Vec<Track>,
    done: Option<Box<dyn FnOnce()>>,
}

/// Animation en cours ; [`AnimationHandle::cancel`] l'arrête où elle en est.
#[derive(Clone)]
pub struct AnimationHandle {
    stopped: Rc<Cell<bool>>,
}

impl AnimationHandle {
    /// Arrête l'animation où elle en est.
    pub fn cancel(&self) {
        self.stopped.set(true);
    }
    /// L'animation est-elle en cours ?
    pub fn is_running(&self) -> bool {
        !self.stopped.get()
    }
}

impl Animation {
    /// Animation d'un widget ; ajouter des effets, puis [`Animation::start`].
    pub fn new(w: &impl Widget) -> Self {
        Self {
            target: w.widget_id(),
            duration: durations::NORMAL,
            delay: 0,
            easing: Easing::Decelerate,
            tracks: Vec::new(),
            done: None,
        }
    }

    /// Animation d'une valeur sans widget (cadran, compteur…).
    pub fn value(from: f64, to: f64, mut f: impl FnMut(f64) + 'static) -> Self {
        let mut a = Self {
            target: WidgetId(0),
            duration: durations::NORMAL,
            delay: 0,
            easing: Easing::Standard,
            tracks: Vec::new(),
            done: None,
        };
        a.tracks
            .push(Track::Custom(Box::new(move |t| f(from + (to - from) * t))));
        a
    }

    /// Durée en millisecondes.
    pub fn duration(mut self, ms: u64) -> Self {
        self.duration = ms;
        self
    }
    /// Attente avant le départ, en millisecondes.
    pub fn delay(mut self, ms: u64) -> Self {
        self.delay = ms;
        self
    }
    /// Courbe d'accélération.
    pub fn easing(mut self, e: Easing) -> Self {
        self.easing = e;
        self
    }
    /// Anime l'opacité, de 0 à 1.
    pub fn opacity(mut self, from: f64, to: f64) -> Self {
        self.tracks.push(Track::Opacity(from, to));
        self
    }
    /// Anime le décalage, en pixels.
    pub fn translate(mut self, from: (f64, f64), to: (f64, f64)) -> Self {
        self.tracks.push(Track::Translation(from, to));
        self
    }
    /// Anime l'échelle.
    pub fn scale(mut self, from: (f64, f64), to: (f64, f64)) -> Self {
        self.tracks.push(Track::Scale(from, to));
        self
    }
    /// Valeur libre interpolée 0…1 (après la courbe).
    pub fn custom(mut self, f: impl FnMut(f64) + 'static) -> Self {
        self.tracks.push(Track::Custom(Box::new(f)));
        self
    }
    /// Appelé à la fin.
    pub fn on_finished(mut self, f: impl FnOnce() + 'static) -> Self {
        self.done = Some(Box::new(f));
        self
    }

    /// Lance l'animation.
    pub fn start(self) -> AnimationHandle {
        let c = ctx();
        let stopped = Rc::new(Cell::new(false));
        let handle = AnimationHandle {
            stopped: stopped.clone(),
        };
        let target = self.target;
        let custom_key = next_generation();
        // Prend les canaux : une animation plus ancienne des mêmes canaux s'arrête.
        let gens: Vec<((WidgetId, Channel), u64)> = self
            .tracks
            .iter()
            .map(|t| {
                let key = (target, t.channel(custom_key));
                let g = next_generation();
                GENERATIONS.with(|m| m.borrow_mut().insert(key, g));
                (key, g)
            })
            .collect();
        let mut tracks = self.tracks;
        let easing = self.easing;
        let duration = self.duration.max(1) as f64;
        let mut done = self.done;

        let apply = move |tracks: &mut Vec<Track>, t: f64| {
            let c = ctx();
            let v = easing.apply(t);
            for (i, tr) in tracks.iter_mut().enumerate() {
                let (key, g) = gens[i];
                if GENERATIONS.with(|m| m.borrow().get(&key).copied()) != Some(g) {
                    continue;
                }
                match tr {
                    Track::Opacity(a, b) => c.set(target, Prop::Opacity(*a + (*b - *a) * v)),
                    Track::Translation(a, b) => c.set(
                        target,
                        Prop::Translation {
                            x: a.0 + (b.0 - a.0) * v,
                            y: a.1 + (b.1 - a.1) * v,
                        },
                    ),
                    Track::Scale(a, b) => c.set(
                        target,
                        Prop::Scale {
                            x: a.0 + (b.0 - a.0) * v,
                            y: a.1 + (b.1 - a.1) * v,
                        },
                    ),
                    Track::Custom(f) => f(v),
                }
            }
        };

        if c.appearance().reduced_motion || self.duration == 0 {
            let mut tracks = tracks;
            apply(&mut tracks, 1.0);
            stopped.set(true);
            if let Some(d) = done.take() {
                d();
            }
            return handle;
        }

        // Première image tout de suite (pas de saut visible avant le minuteur).
        if self.delay == 0 {
            apply(&mut tracks, 0.0);
        }
        let start = Instant::now() + std::time::Duration::from_millis(self.delay);
        let mut first = self.delay > 0;
        c.start_timer(
            16,
            Box::new(move || {
                if stopped.get() {
                    return false;
                }
                if target != WidgetId(0) && !ctx().exists(target) {
                    stopped.set(true);
                    return false;
                }
                let now = Instant::now();
                if now < start {
                    return true;
                }
                if first {
                    first = false;
                    apply(&mut tracks, 0.0);
                }
                let t = (now - start).as_secs_f64() * 1000.0 / duration;
                apply(&mut tracks, t.min(1.0));
                if t >= 1.0 {
                    stopped.set(true);
                    if let Some(d) = done.take() {
                        d();
                    }
                    return false;
                }
                true
            }),
        );
        handle
    }
}
