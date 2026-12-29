//! Apparence commune ([`nativeui_platform::Look`]) sous AppKit : icônes
//! embarquées dessinées en images « modèle » (teintées comme les SF
//! Symbols), polices de l'application enregistrées pour le processus.

use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSControl, NSFont, NSFontManager, NSFontTraitMask, NSImage, NSView,
};
use objc2_foundation::{NSAffineTransform, NSPoint, NSSize};

use nativeui_platform::{IconSet, PathSeg, StandardIcon};

use crate::util::{ns, symbol};

/// Image d'une icône standard : SF Symbol, ou tracé embarqué.
pub(crate) fn icon_image(icon: StandardIcon) -> Option<Retained<NSImage>> {
    if nativeui_platform::icon_set() == IconSet::Bundled {
        Some(bundled_image(icon))
    } else {
        symbol(icon.sf_symbol())
    }
}

fn bundled_image(icon: StandardIcon) -> Retained<NSImage> {
    let size = 16.0;
    let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(size, size));
    let path = NSBezierPath::bezierPath();
    for s in &icon.bundled_shape().segs {
        match s {
            PathSeg::MoveTo(a) => path.moveToPoint(NSPoint::new(a.x, a.y)),
            PathSeg::LineTo(a) => path.lineToPoint(NSPoint::new(a.x, a.y)),
            PathSeg::CubicTo(c1, c2, a) => path.curveToPoint_controlPoint1_controlPoint2(
                NSPoint::new(a.x, a.y),
                NSPoint::new(c1.x, c1.y),
                NSPoint::new(c2.x, c2.y),
            ),
            PathSeg::Close => path.closePath(),
        }
    }
    let t = NSAffineTransform::transform();
    t.scaleBy(size / 256.0);
    path.transformUsingAffineTransform(&t);
    // Tracés SVG : y vers le bas, d'où le contexte retourné.
    #[allow(deprecated)]
    {
        image.lockFocusFlipped(true);
        NSColor::blackColor().setFill();
        path.fill();
        image.unlockFocus();
    }
    image.setTemplate(true);
    image
}

/// Enregistre les polices de l'application pour ce processus.
pub(crate) fn register_fonts() {
    #[cfg(target_os = "macos")]
    for file in nativeui_platform::look().font_files {
        #[link(name = "CoreText", kind = "framework")]
        extern "C" {
            fn CTFontManagerRegisterFontsForURL(
                url: *const std::ffi::c_void,
                scope: u32,
                error: *mut *mut std::ffi::c_void,
            ) -> bool;
        }
        let url = objc2_foundation::NSURL::fileURLWithPath(&ns(&file.to_string_lossy()));
        // SAFETY : NSURL est interchangeable avec CFURLRef ; portée 1 = processus.
        let ok = unsafe {
            CTFontManagerRegisterFontsForURL(Retained::as_ptr(&url).cast(), 1, std::ptr::null_mut())
        };
        if !ok {
            eprintln!("nativeui : police non chargée : {}", file.display());
        }
    }
}

/// Police de l'interface choisie par l'application, à la taille `size`.
pub(crate) fn ui_font(size: f64, bold: bool) -> Option<Retained<NSFont>> {
    let (family, _) = nativeui_platform::look().ui_font?;
    let font = NSFont::fontWithName_size(&ns(&family), size)?;
    if !bold {
        return Some(font);
    }
    let mtm = MainThreadMarker::new()?;
    Some(
        NSFontManager::sharedFontManager(mtm)
            .convertFont_toHaveTrait(&font, NSFontTraitMask::BoldFontMask),
    )
}

/// Donne la police de l'interface à un contrôle qui vient d'être créé.
pub(crate) fn apply_ui_font(view: &NSView) {
    let Some(c) = view.downcast_ref::<NSControl>() else {
        return;
    };
    let Some(current) = c.font() else { return };
    if let Some(f) = ui_font(current.pointSize(), false) {
        c.setFont(Some(&f));
    }
}
