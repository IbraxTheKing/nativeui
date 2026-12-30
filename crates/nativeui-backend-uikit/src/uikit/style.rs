//! Couleurs, polices et icônes du système.

use std::cell::Cell;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{AnyThread, Message};
use objc2_core_foundation::{CGPoint, CGSize};
use objc2_foundation::{NSAttributedString, NSDictionary, NSInteger, NSMutableAttributedString, NSNumber, NSString, NSURL};
use objc2_ui_kit::*;

use nativeui_platform::{Color, IconSet, Path, PathSeg, StandardIcon, TextSpan, TextStyle, Tone};

thread_local! {
    static ACCENT: Cell<Option<Color>> = const { Cell::new(None) };
    static GROUPED: Cell<bool> = const { Cell::new(false) };
}

pub fn set_accent(c: Option<Color>) {
    ACCENT.set(c);
}

pub fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

pub fn color(c: Color) -> Retained<UIColor> {
    let f = |v: u8| v as f64 / 255.0;
    UIColor::colorWithRed_green_blue_alpha(f(c.r), f(c.g), f(c.b), f(c.a))
}

/// Fond d'une carte : blanche sur gris dans une fenêtre `tabs`, comme les
/// réglages d'iOS ; grise sur blanc sinon.
pub fn card() -> Retained<UIColor> {
    if GROUPED.get() { UIColor::secondarySystemGroupedBackgroundColor() } else { UIColor::secondarySystemBackgroundColor() }
}

pub fn set_grouped() {
    GROUPED.set(true);
}

/// Accent de l'application, sinon celui du système.
pub fn accent() -> Retained<UIColor> {
    ACCENT.get().map_or_else(UIColor::systemBlueColor, color)
}

/// Texte posé sur l'accent : foncé sur un accent clair (thème sombre).
pub fn on_accent() -> Retained<UIColor> {
    if ACCENT.get().is_some_and(|c| c.luminance() > 0.45) { UIColor::colorWithWhite_alpha(0.07, 1.0) } else { UIColor::whiteColor() }
}

/// Couleur du système résolue en RVB, dans l'apparence du moment.
pub fn resolve(c: &UIColor) -> Option<Color> {
    let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
    // SAFETY: quatre pointeurs valides le temps de l'appel.
    let ok = unsafe { c.getRed_green_blue_alpha(&mut r, &mut g, &mut b, &mut a) };
    let to = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    ok.then(|| Color::rgba(to(r), to(g), to(b), to(a)))
}

pub fn dark(t: &UITraitCollection) -> bool {
    // SAFETY: simple lecture.
    unsafe { t.userInterfaceStyle() == UIUserInterfaceStyle::Dark }
}

pub fn tone(t: Tone) -> Retained<UIColor> {
    match t {
        Tone::Neutral => UIColor::labelColor(),
        Tone::Accent => accent(),
        Tone::Success => UIColor::systemGreenColor(),
        Tone::Warning => UIColor::systemOrangeColor(),
        Tone::Error => UIColor::systemRedColor(),
        Tone::Dim => UIColor::secondaryLabelColor(),
        _ => UIColor::labelColor(),
    }
}

// ── Polices ─────────────────────────────────────────────────────────────

/// Police d'un style de texte, à la taille choisie par l'utilisateur dans
/// les réglages d'iOS (Dynamic Type).
pub fn font(s: TextStyle) -> Retained<UIFont> {
    // SAFETY: constantes d'UIKit.
    unsafe {
        let (style, bold) = match s {
            TextStyle::LargeTitle => (UIFontTextStyleLargeTitle, true),
            TextStyle::Title => (UIFontTextStyleTitle2, true),
            TextStyle::Heading => (UIFontTextStyleHeadline, false),
            TextStyle::Body => (UIFontTextStyleBody, false),
            TextStyle::Caption => (UIFontTextStyleFootnote, false),
            TextStyle::Strong => (UIFontTextStyleBody, true),
            TextStyle::Numeric | TextStyle::Display | TextStyle::Monospace => {
                let base = match s {
                    TextStyle::Numeric => UIFont::monospacedDigitSystemFontOfSize_weight(26.0, UIFontWeightSemibold),
                    TextStyle::Display => UIFont::systemFontOfSize_weight(40.0, UIFontWeightSemibold),
                    _ => mono(14.0),
                };
                return UIFontMetrics::defaultMetrics().scaledFontForFont(&base);
            }
            _ => (UIFontTextStyleBody, false),
        };
        let base = UIFont::preferredFontForTextStyle(style);
        // Police de l'application : mêmes tailles que les styles du système.
        if let Some((family, _)) = nativeui_platform::look().ui_font {
            if let Some(f) = UIFont::fontWithName_size(&ns(&family), base.pointSize()) {
                return if bold { with_traits(&f, UIFontDescriptorSymbolicTraits::TraitBold) } else { f };
            }
        }
        if bold { with_traits(&base, UIFontDescriptorSymbolicTraits::TraitBold) } else { base }
    }
}

pub fn mono(size: f64) -> Retained<UIFont> {
    // SAFETY: constante du système, toujours définie.
    nativeui_platform::look()
        .mono_font
        .and_then(|f| UIFont::fontWithName_size(&ns(&f), size))
        .unwrap_or_else(|| UIFont::monospacedSystemFontOfSize_weight(size, unsafe { UIFontWeightRegular }))
}

pub fn with_traits(f: &UIFont, traits: UIFontDescriptorSymbolicTraits) -> Retained<UIFont> {
    // SAFETY: simples lectures.
    let (d, own) = unsafe { (f.fontDescriptor(), f.fontDescriptor().symbolicTraits()) };
    match d.fontDescriptorWithSymbolicTraits(own | traits) {
        // Taille 0 : celle du descripteur.
        Some(d) => UIFont::fontWithDescriptor_size(&d, 0.0),
        None => f.retain(),
    }
}

pub fn attributed(text: &str, font: &UIFont, c: &UIColor) -> Retained<NSAttributedString> {
    // SAFETY: constante du système, toujours définie.
    let keys = [unsafe { NSFontAttributeName }, unsafe { NSForegroundColorAttributeName }];
    let values: [&AnyObject; 2] = [font.as_ref(), c.as_ref()];
    let attrs = NSDictionary::from_slices(&keys, &values);
    // SAFETY: les valeurs ont le type attendu par chaque attribut.
    unsafe { NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &ns(text), Some(&attrs)) }
}

/// Texte riche : gras, italique, code, barré, liens.
pub fn rich(spans: &[TextSpan], base: &UIFont, c: &UIColor) -> Retained<NSAttributedString> {
    let out = NSMutableAttributedString::new();
    // SAFETY: simple lecture.
    let size = unsafe { base.pointSize() };
    for s in spans {
        let mut font = if s.code { mono(size * 0.95) } else { base.retain() };
        if s.bold {
            font = with_traits(&font, UIFontDescriptorSymbolicTraits::TraitBold);
        }
        if s.italic {
            font = with_traits(&font, UIFontDescriptorSymbolicTraits::TraitItalic);
        }
        let background = s.code.then(UIColor::quaternarySystemFillColor);
        let strike = s.strike.then(|| NSNumber::new_isize(1));
        let url = s.link.as_deref().and_then(|h| NSURL::URLWithString(&ns(h)));
        // SAFETY: constantes d'UIKit, valeurs du type attendu.
        unsafe {
            let mut keys: Vec<&NSString> = vec![NSFontAttributeName, NSForegroundColorAttributeName];
            let mut values: Vec<&AnyObject> = vec![&font, c];
            if let Some(b) = &background {
                keys.push(NSBackgroundColorAttributeName);
                values.push(b);
            }
            if let Some(n) = &strike {
                keys.push(NSStrikethroughStyleAttributeName);
                values.push(n);
            }
            if let Some(u) = &url {
                keys.push(NSLinkAttributeName);
                values.push(u);
            }
            let attrs = NSDictionary::from_slices(&keys, &values);
            out.appendAttributedString(&NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &ns(&s.text), Some(&attrs)));
        }
    }
    Retained::into_super(out)
}

// ── Icônes ──────────────────────────────────────────────────────────────

/// SF Symbol, ou tracé embarqué si l'application a choisi les icônes
/// communes. Toujours une image « modèle », teintée par la vue.
pub fn icon(i: StandardIcon, size: f64) -> Option<Retained<UIImage>> {
    if nativeui_platform::icon_set() == IconSet::System {
        let config = UIImageSymbolConfiguration::configurationWithPointSize(size);
        if let Some(image) = UIImage::systemImageNamed_withConfiguration(&ns(i.sf_symbol()), Some(&config)) {
            return Some(image);
        }
    }
    Some(draw(CGSize::new(size, size), move || {
        let mut shape = i.bundled_shape();
        for s in &mut shape.segs {
            let k = size / 256.0;
            let f = |p: &mut nativeui_platform::Point| {
                p.x *= k;
                p.y *= k;
            };
            match s {
                PathSeg::MoveTo(a) | PathSeg::LineTo(a) => f(a),
                PathSeg::CubicTo(a, b, c) => [a, b, c].into_iter().for_each(f),
                PathSeg::Close => {}
            }
        }
        UIColor::blackColor().setFill();
        bezier(&shape).fill();
    })
    .imageWithRenderingMode(UIImageRenderingMode::AlwaysTemplate))
}

/// Icône tenant dans un carré de côté `side`. À corps égal, les SF Symbols
/// ont des dimensions très différentes, souvent plus grandes que le corps.
pub fn boxed_icon(i: StandardIcon, side: f64) -> Option<Retained<UIImage>> {
    let image = icon(i, side)?;
    // SAFETY: simple lecture.
    let s = unsafe { image.size() };
    let longest = s.width.max(s.height);
    if longest <= side { Some(image) } else { icon(i, side * side / longest) }
}

pub fn symbol(name: &str) -> Option<Retained<UIImage>> {
    UIImage::systemImageNamed(&ns(name))
}

pub fn draw(size: CGSize, f: impl Fn() + 'static) -> Retained<UIImage> {
    let r = UIGraphicsImageRenderer::initWithSize(UIGraphicsImageRenderer::alloc(), size);
    let block = RcBlock::new(move |_: NonNull<UIGraphicsImageRendererContext>| f());
    // SAFETY: le bloc est appelé pendant cet appel.
    unsafe { r.imageWithActions(RcBlock::as_ptr(&block)) }
}

pub fn bezier(p: &Path) -> Retained<UIBezierPath> {
    let b = UIBezierPath::bezierPath();
    let at = |p: &nativeui_platform::Point| CGPoint::new(p.x, p.y);
    for s in &p.segs {
        match s {
            PathSeg::MoveTo(a) => b.moveToPoint(at(a)),
            PathSeg::LineTo(a) => b.addLineToPoint(at(a)),
            PathSeg::CubicTo(c1, c2, a) => b.addCurveToPoint_controlPoint1_controlPoint2(at(a), at(c1), at(c2)),
            PathSeg::Close => b.closePath(),
        }
    }
    b
}

/// Police et couleur d'une étiquette.
pub fn ink(l: &UILabel, font: &UIFont, color: &UIColor) {
    // SAFETY: valeurs non nulles.
    unsafe {
        l.setFont(Some(font));
        l.setTextColor(Some(color));
    }
}

pub fn tint(v: &UIView, color: &UIColor) {
    // SAFETY: valeur non nulle.
    unsafe { v.setTintColor(Some(color)) }
}

/// Appelle un réglage de `UITextInputTraits` (clavier, touche retour…).
///
/// `UITextField` ne définit pas ces méthodes : il les transmet à l'exécution à
/// un objet interne. `objc2` ne les trouve donc pas dans la classe et
/// s'arrête dans les versions de mise au point ; l'envoi se fait ici sans
/// cette vérification.
pub fn input_trait(f: &UITextField, setter: Sel, value: NSInteger) {
    let send: unsafe extern "C-unwind" fn(*const UITextField, Sel, NSInteger) =
        // SAFETY: `objc_msgSend` s'appelle avec la signature de la méthode visée.
        unsafe { std::mem::transmute(objc2::ffi::objc_msgSend as unsafe extern "C-unwind" fn()) };
    // SAFETY: tous ces réglages prennent un entier de type `NSInteger` et ne
    // renvoient rien ; `UITextField` adopte `UITextInputTraits`.
    unsafe { send(f, setter, value) }
}
