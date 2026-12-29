//! Petits utilitaires AppKit.

use objc2::rc::Retained;
use objc2_app_kit::{NSColor, NSImage, NSLayoutConstraint, NSView};
use objc2_foundation::{NSArray, NSProcessInfo, NSString};

use nativeui_platform::{Color, Tone};

pub fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

/// Image SF Symbols.
pub fn symbol(name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(name), None)
}

/// Version majeure de macOS (26 = Tahoe).
pub fn macos_major() -> u32 {
    NSProcessInfo::processInfo()
        .operatingSystemVersion()
        .majorVersion as u32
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

pub fn activate(
    constraints: Vec<Retained<NSLayoutConstraint>>,
) -> Vec<Retained<NSLayoutConstraint>> {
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
        child
            .leadingAnchor()
            .constraintEqualToAnchor(&parent.leadingAnchor()),
        child
            .trailingAnchor()
            .constraintEqualToAnchor(&parent.trailingAnchor()),
        child
            .topAnchor()
            .constraintEqualToAnchor(&parent.topAnchor()),
        child
            .bottomAnchor()
            .constraintEqualToAnchor(&parent.bottomAnchor()),
    ])
}

/// Objet AppKit transporté vers la file principale (`DispatchQueue::main`).
/// Il n'y est utilisé que sur le thread principal, où il a été créé.
pub(crate) struct MainOnly<T>(pub T);
// SAFETY : la valeur est créée sur le thread principal et seulement relue
// dans un bloc exécuté par la file principale, donc sur ce même thread.
unsafe impl<T> Send for MainOnly<T> {}
