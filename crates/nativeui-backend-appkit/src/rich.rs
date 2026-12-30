//! Texte riche (`WidgetKind::RichText`) : `NSTextField` en lecture seule,
//! sélectionnable, à texte attribué (gras, italique, code, liens).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, Message};
use objc2_app_kit::{
    NSBackgroundColorAttributeName, NSColor, NSFont, NSFontAttributeName, NSFontManager, NSFontTraitMask,
    NSForegroundColorAttributeName, NSLayoutConstraintOrientation, NSLineBreakMode, NSLinkAttributeName,
    NSStrikethroughStyleAttributeName, NSTextField,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSMutableAttributedString, NSNumber, NSString, NSURL};

use nativeui_platform::TextSpan;

use crate::util::ns;

pub(crate) fn field(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let l = NSTextField::labelWithString(&ns(""), mtm);
    l.setSelectable(true);
    // Liens cliquables dans un texte attribué.
    l.setAllowsEditingTextAttributes(true);
    l.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    l.setUsesSingleLineMode(false);
    l.setMaximumNumberOfLines(0);
    l.setContentCompressionResistancePriority_forOrientation(250.0, NSLayoutConstraintOrientation::Horizontal);
    l
}

fn mono(size: f64) -> Retained<NSFont> {
    // SAFETY: constante du système, toujours définie.
    nativeui_platform::look()
        .mono_font
        .and_then(|f| NSFont::fontWithName_size(&ns(&f), size))
        .unwrap_or_else(|| NSFont::monospacedSystemFontOfSize_weight(size, unsafe { objc2_app_kit::NSFontWeightRegular }))
}

/// Texte attribué des morceaux, dans la police et la couleur du champ.
pub(crate) fn attributed(spans: &[TextSpan], base: &NSFont, color: &NSColor) -> Retained<NSAttributedString> {
    let out = NSMutableAttributedString::new();
    let fm = MainThreadMarker::new().map(NSFontManager::sharedFontManager);
    for s in spans {
        let mut font = if s.code { mono(base.pointSize() * 0.95) } else { base.retain() };
        if let Some(fm) = &fm {
            if s.bold {
                font = fm.convertFont_toHaveTrait(&font, NSFontTraitMask::BoldFontMask);
            }
            if s.italic {
                font = fm.convertFont_toHaveTrait(&font, NSFontTraitMask::ItalicFontMask);
            }
        }
        let bg = s.code.then(NSColor::quaternaryLabelColor);
        let strike = s.strike.then(|| NSNumber::new_isize(1));
        let url = s.link.as_deref().and_then(|h| NSURL::URLWithString(&ns(h)));
        // SAFETY: constante du système, toujours définie.
        let mut keys: Vec<&NSString> = vec![unsafe { NSFontAttributeName }, unsafe { NSForegroundColorAttributeName }];
        let mut vals: Vec<&AnyObject> = vec![&font, color];
        if let Some(bg) = &bg {
            // SAFETY: constante du système, toujours définie.
            keys.push(unsafe { NSBackgroundColorAttributeName });
            vals.push(bg);
        }
        if let Some(n) = &strike {
            // SAFETY: constante du système, toujours définie.
            keys.push(unsafe { NSStrikethroughStyleAttributeName });
            vals.push(n);
        }
        if let Some(u) = &url {
            // SAFETY: constante du système, toujours définie.
            keys.push(unsafe { NSLinkAttributeName });
            vals.push(u);
        }
        let attrs = NSDictionary::from_slices(&keys, &vals);
        // SAFETY: chaque valeur a le type attendu par son attribut.
        let part = unsafe { NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &ns(&s.text), Some(&attrs)) };
        out.appendAttributedString(&part);
    }
    Retained::into_super(out)
}
