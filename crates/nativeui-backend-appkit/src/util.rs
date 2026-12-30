//! Petits utilitaires AppKit.

use std::ptr::NonNull;

use block2::DynBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{NSColor, NSEvent, NSEventMask, NSImage, NSLayoutConstraint, NSView};
use objc2_foundation::{NSArray, NSNotification, NSNotificationCenter, NSNotificationName, NSProcessInfo, NSString};

use nativeui_platform::{Color, Tone};

/// Abonnement à une notification, retiré avec sa valeur. Le centre de
/// notifications garde le bloc, donc tout ce qu'il capture : sans retrait,
/// une vue détruite resterait en mémoire.
pub struct Observer(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl Observer {
    pub fn new(name: &NSNotificationName, from: &AnyObject, block: &DynBlock<dyn Fn(NonNull<NSNotification>)>) -> Self {
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: sans file demandée, le bloc est appelé sur le thread qui
        // envoie, et `from` est une vue ou un popover : le thread principal.
        Self(unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), Some(from), None, block) })
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        // SAFETY: le jeton vient de `addObserverForName…`.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver((*self.0).as_ref()) };
    }
}

/// Moniteur local des touches, retiré avec sa valeur.
pub struct KeyMonitor(Retained<AnyObject>);

impl KeyMonitor {
    pub fn new(block: &DynBlock<dyn Fn(NonNull<NSEvent>) -> *mut NSEvent>) -> Option<Self> {
        // SAFETY: le bloc rend l'événement reçu ou un pointeur nul, comme
        // AppKit le demande.
        unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, block) }.map(Self)
    }
}

impl Drop for KeyMonitor {
    fn drop(&mut self) {
        // SAFETY: le jeton vient de `addLocalMonitor…` et n'est retiré qu'ici.
        unsafe { NSEvent::removeMonitor(&self.0) };
    }
}

pub fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

/// Image SF Symbols.
pub fn symbol(name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(name), None)
}

/// Version majeure de macOS (26 = Tahoe).
pub fn macos_major() -> u32 {
    NSProcessInfo::processInfo().operatingSystemVersion().majorVersion as u32
}

pub fn color(c: Color) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        c.r as f64 / 255.0,
        c.g as f64 / 255.0,
        c.b as f64 / 255.0,
        c.a as f64 / 255.0,
    )
}

/// Couleur système correspondant à un ton (vert/orange/rouge Apple).
pub fn tone_color(t: Tone) -> Retained<NSColor> {
    match t {
        Tone::Neutral => NSColor::labelColor(),
        Tone::Accent => NSColor::controlAccentColor(),
        Tone::Success => NSColor::systemGreenColor(),
        Tone::Warning => NSColor::systemOrangeColor(),
        Tone::Error => NSColor::systemRedColor(),
        Tone::Dim => NSColor::secondaryLabelColor(),
        _ => NSColor::labelColor(),
    }
}

pub fn activate(constraints: Vec<Retained<NSLayoutConstraint>>) -> Vec<Retained<NSLayoutConstraint>> {
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&constraints));
    constraints
}

pub fn deactivate(constraints: &[Retained<NSLayoutConstraint>]) {
    if !constraints.is_empty() {
        NSLayoutConstraint::deactivateConstraints(&NSArray::from_retained_slice(constraints));
    }
}

/// Épingle `child` sur les quatre bords de `parent`.
pub fn pin_edges(child: &NSView, parent: &NSView) -> Vec<Retained<NSLayoutConstraint>> {
    child.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(vec![
        child.leadingAnchor().constraintEqualToAnchor(&parent.leadingAnchor()),
        child.trailingAnchor().constraintEqualToAnchor(&parent.trailingAnchor()),
        child.topAnchor().constraintEqualToAnchor(&parent.topAnchor()),
        child.bottomAnchor().constraintEqualToAnchor(&parent.bottomAnchor()),
    ])
}

/// Objet AppKit transporté vers la file principale (`DispatchQueue::main`).
/// Il n'y est utilisé que sur le thread principal, où il a été créé.
pub(crate) struct MainOnly<T>(pub T);
// SAFETY: la valeur est créée sur le thread principal et seulement relue
// dans un bloc exécuté par la file principale, donc sur ce même thread.
unsafe impl<T> Send for MainOnly<T> {}
