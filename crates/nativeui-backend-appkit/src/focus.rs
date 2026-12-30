//! Focus clavier (`UiEvent::KeyboardFocus`).
//!
//! AppKit ne prévient pas d'un changement de premier répondeur. Il se relit
//! après chaque événement traité (`NSWindowDidUpdateNotification`) et après
//! les mutations qui peuvent le déplacer.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSResponder, NSView, NSWindow, NSWindowDidUpdateNotification};
use objc2_foundation::{NSNotification, NSNotificationCenter};

use nativeui_platform::{UiEvent, WidgetId};

use crate::{AppKitBackend, Entry};

#[derive(Default)]
pub(crate) struct Focus {
    asked: Cell<bool>,
    last: RefCell<HashMap<WidgetId, WidgetId>>,
}

type Entries = Rc<RefCell<HashMap<WidgetId, Entry>>>;

impl AppKitBackend {
    /// À appeler une fois : suit le premier répondeur de toutes les fenêtres.
    pub(crate) fn watch_focus(&self) {
        let (entries, focus, emit, app) = (Rc::downgrade(&self.entries), self.focus.clone(), self.emitter(), self.app.clone());
        let block = RcBlock::new(move |_n: NonNull<NSNotification>| {
            if let Some(entries) = entries.upgrade() {
                ask(&entries, &focus, &emit, &app);
            }
        });
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: le bloc est appelé sur le thread qui envoie : AppKit n'envoie
        // cette notification que du thread principal.
        let token = unsafe { center.addObserverForName_object_queue_usingBlock(Some(NSWindowDidUpdateNotification), None, None, &block) };
        // L'observateur vit aussi longtemps que l'application.
        std::mem::forget(token);
    }

    pub(crate) fn focus_may_move(&self) {
        ask(&self.entries, &self.focus, &self.emitter(), &self.app);
    }
}

/// Relit le focus au tour suivant : jamais au milieu d'une mutation.
fn ask(entries: &Entries, focus: &Rc<Focus>, emit: &Rc<dyn Fn(UiEvent)>, app: &Retained<NSApplication>) {
    if focus.asked.replace(true) {
        return;
    }
    let (entries, focus, emit, app) = (Rc::downgrade(entries), focus.clone(), emit.clone(), app.clone());
    crate::system::later(move || {
        focus.asked.set(false);
        let Some(entries) = entries.upgrade() else { return };
        for e in changes(&entries.borrow(), &focus, &app) {
            emit(e);
        }
    });
}

fn changes(entries: &HashMap<WidgetId, Entry>, focus: &Focus, app: &NSApplication) -> Vec<UiEvent> {
    let mut out = Vec::new();
    let mut last = focus.last.borrow_mut();
    last.retain(|w, _| entries.contains_key(w));
    let key = app.keyWindow();
    for (id, e) in entries {
        let Some(w) = &e.window else { continue };
        // Dialogue ou bulle au premier plan de cette fenêtre : c'est là qu'est le clavier.
        let inside = key.clone().filter(|k| attached(k, &w.window));
        let responder = inside.as_ref().unwrap_or(&w.window).firstResponder();
        let widget = responder.and_then(|r| owner_of(entries, r)).filter(|o| o != id);
        let old = match widget {
            Some(o) => last.insert(*id, o),
            None => last.remove(id),
        };
        if old != widget {
            out.push(UiEvent::KeyboardFocus { window: *id, widget });
        }
    }
    out
}

fn attached(w: &Retained<NSWindow>, to: &NSWindow) -> bool {
    let mut cur = Some(w.clone());
    while let Some(w) = cur {
        if std::ptr::eq(&*w, to) {
            return true;
        }
        cur = w.sheetParent().or_else(|| w.parentWindow());
    }
    false
}

/// Widget NativeUI le plus proche qui contient la vue (l'éditeur de champ
/// d'un `NSTextField` est placé dedans).
fn owner_of(entries: &HashMap<WidgetId, Entry>, r: Retained<NSResponder>) -> Option<WidgetId> {
    let mut cur = r.downcast::<NSView>().ok();
    while let Some(v) = cur {
        if let Some((id, _)) = entries.iter().find(|(_, e)| std::ptr::eq(&*e.view, &*v)) {
            return Some(*id);
        }
        // SAFETY: simple lecture du parent.
        cur = unsafe { v.superview() };
    }
    None
}
