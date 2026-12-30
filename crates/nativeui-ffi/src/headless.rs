//! Backend sans affichage, avec une vraie boucle d'événements : les essais des
//! autres langages tournent ainsi sur une machine sans écran.
//!
//! (`nativeui_core::testing::RecordingBackend` n'a pas de boucle : un essai en
//! Rust l'avance à la main.)

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use nativeui_platform::{
    Appearance, Backend, Capabilities, Capability, Color, ColorScheme, Dialog, DialogResponse, Dispatcher, EventSink, FileDialog, Mutation, OsVersion,
    Platform, PlatformResult, Support, TimerToken, UiEvent, WidgetId,
};

type Job = Box<dyn FnOnce() + Send + 'static>;

#[derive(Default)]
struct Queue {
    jobs: Mutex<Vec<Job>>,
    wake: Condvar,
}

impl Dispatcher for Queue {
    fn invoke(&self, f: Job) {
        self.jobs.lock().unwrap_or_else(|e| e.into_inner()).push(f);
        self.wake.notify_one();
    }
}

struct Timer {
    token: u64,
    due: Instant,
    every: Duration,
    /// Absente pendant son propre appel.
    call: Option<Box<dyn FnMut() -> bool>>,
}

/// Réponse attendue par un dialogue simulé.
enum Question {
    Message(Box<dyn FnOnce(DialogResponse)>),
    Files(Box<dyn FnOnce(Vec<PathBuf>)>),
}

pub(crate) struct Headless {
    queue: Arc<Queue>,
    sink: RefCell<Option<EventSink>>,
    timers: RefCell<Vec<Timer>>,
    next: Cell<u64>,
    quit: Cell<bool>,
    clipboard: RefCell<Option<String>>,
    questions: RefCell<Vec<Question>>,
    scheme: Cell<ColorScheme>,
}

impl Headless {
    pub fn new() -> Rc<Self> {
        Rc::new(Self {
            queue: Arc::default(),
            sink: RefCell::default(),
            timers: RefCell::default(),
            next: Cell::new(1),
            quit: Cell::new(false),
            clipboard: RefCell::default(),
            questions: RefCell::default(),
            scheme: Cell::default(),
        })
    }

    /// Répond à la plus ancienne question, si elle est de cette sorte.
    fn answer(&self, files: bool) -> Option<Question> {
        let mut q = self.questions.borrow_mut();
        let first = matches!(q.first()?, Question::Files(_));
        (first == files).then(|| q.remove(0))
    }

    pub fn answer_dialog(&self, response: DialogResponse) -> bool {
        match self.answer(false) {
            Some(Question::Message(done)) => {
                done(response);
                true
            }
            _ => false,
        }
    }

    pub fn answer_files(&self, paths: Vec<PathBuf>) -> bool {
        match self.answer(true) {
            Some(Question::Files(done)) => {
                done(paths);
                true
            }
            _ => false,
        }
    }

    /// Fait battre les minuteurs échus ; rend l'échéance suivante.
    fn beat(&self) -> Option<Instant> {
        let now = Instant::now();
        let due: Vec<u64> = self.timers.borrow().iter().filter(|t| t.due <= now).map(|t| t.token).collect();
        for token in due {
            if self.quit.get() {
                break;
            }
            // Un minuteur précédent a pu arrêter celui-ci.
            let call = self.timers.borrow_mut().iter_mut().find(|t| t.token == token).and_then(|t| t.call.take());
            let Some(mut call) = call else { continue };
            let again = call();
            let mut timers = self.timers.borrow_mut();
            if let Some(i) = timers.iter().position(|t| t.token == token) {
                if again {
                    timers[i].due = Instant::now() + timers[i].every;
                    timers[i].call = Some(call);
                    continue;
                }
                timers.remove(i);
            }
            // Ce que possède la fonction est libéré hors de l'emprunt.
            drop(timers);
            drop(call);
        }
        self.timers.borrow().iter().map(|t| t.due).min()
    }
}

impl Backend for Headless {
    fn capabilities(&self) -> Capabilities {
        use Capability::*;
        let all = [Widgets, Windows, MessageDialogs, FileDialogs, ClipboardWrite, ClipboardRead, OpenUri, SystemAppearance, Timers, Canvas];
        all.into_iter().fold(Capabilities::new(Platform::Headless, OsVersion::default(), "sans affichage"), |c, x| c.with(x, Support::partial("simulé")))
    }
    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
    }
    fn apply(&self, _: Mutation) {}
    fn set_color_scheme(&self, scheme: ColorScheme) {
        if self.scheme.replace(scheme) != scheme {
            let (sink, appearance) = (self.sink.borrow().clone(), self.appearance());
            // Comme un vrai système : l'événement vient au tour suivant.
            self.start_timer(
                0,
                Box::new(move || {
                    if let Some(s) = &sink {
                        s(UiEvent::Appearance(appearance));
                    }
                    false
                }),
            );
        }
    }
    fn set_accent_color(&self, _: Option<Color>) {}
    fn run(&self) {
        self.quit.set(false);
        while !self.quit.get() {
            let jobs = std::mem::take(&mut *self.queue.jobs.lock().unwrap_or_else(|e| e.into_inner()));
            for j in jobs {
                j();
            }
            let next = self.beat();
            if self.quit.get() {
                break;
            }
            let jobs = self.queue.jobs.lock().unwrap_or_else(|e| e.into_inner());
            if !jobs.is_empty() {
                continue;
            }
            // Un réveil sans raison refait un tour pour rien, sans plus.
            match next {
                Some(t) => drop(self.queue.wake.wait_timeout(jobs, t.saturating_duration_since(Instant::now()))),
                None => drop(self.queue.wake.wait(jobs)),
            }
        }
    }
    fn quit(&self) {
        self.quit.set(true);
    }
    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        let token = self.next.replace(self.next.get() + 1);
        let every = Duration::from_millis(interval_ms);
        self.timers.borrow_mut().push(Timer { token, due: Instant::now() + every, every, call: Some(callback) });
        TimerToken(token)
    }
    fn stop_timer(&self, token: TimerToken) {
        let removed = {
            let mut t = self.timers.borrow_mut();
            t.iter().position(|t| t.token == token.0).map(|i| t.remove(i))
        };
        drop(removed);
    }
    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        self.queue.clone()
    }
    fn appearance(&self) -> Appearance {
        Appearance { dark: self.scheme.get() == ColorScheme::Dark, ..Appearance::default() }
    }
    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        *self.clipboard.borrow_mut() = Some(text.into());
        Ok(())
    }
    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        let text = self.clipboard.borrow().clone();
        callback(text);
        Ok(())
    }
    fn show_dialog(&self, _: Option<WidgetId>, _: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        self.questions.borrow_mut().push(Question::Message(done));
        Ok(())
    }
    fn show_file_dialog(&self, _: Option<WidgetId>, _: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        self.questions.borrow_mut().push(Question::Files(done));
        Ok(())
    }
    fn open_uri(&self, _: &str) -> PlatformResult<()> {
        Ok(())
    }
}
