//! Relevé des mesures d'UIKit, dont le simulateur d'iPhone de
//! `nativeui-devtools` se sert : tailles des contrôles, polices, couleurs,
//! bords de l'écran. Écrit une ligne `RELEVE nom json` par sujet.
//!
//! ```sh
//! cargo test -p nativeui-backend-uikit --target aarch64-apple-ios-sim --test releve
//! ```

#[cfg(target_os = "ios")]
#[path = "../../nativeui-devtools/releve/galerie.rs"]
mod galerie;

#[cfg(target_os = "ios")]
fn main() {
    std::panic::set_hook(Box::new(|info| {
        println!("{info}\nNATIVEUI_SORTIE=1");
        std::process::exit(1)
    }));
    nativeui_backend_uikit::launch(ios::run)
}

#[cfg(target_os = "ios")]
mod ios {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use nativeui_backend_uikit::objc2::rc::Retained;
    use nativeui_backend_uikit::objc2::runtime::AnyObject;
    use nativeui_backend_uikit::objc2::{class, msg_send, MainThreadMarker};
    use nativeui_backend_uikit::objc2_foundation::{NSDictionary, NSProcessInfo, NSSize, NSString};
    use nativeui_backend_uikit::objc2_ui_kit::{NSFontAttributeName, UIColor, UIDevice, UIFont, UILabel, UIScreen, UIView};
    use nativeui_backend_uikit::UiKitBackend;
    use nativeui_platform::*;

    use super::galerie;

    fn say(name: &str, json: String) {
        println!("RELEVE {name} {json}");
    }

    fn list(v: impl IntoIterator<Item = String>) -> String {
        format!("[{}]", v.into_iter().collect::<Vec<_>>().join(","))
    }

    /// Au centième. JSON n'écrit pas l'infini, qu'UIKit donne pour un arrondi
    /// en gélule.
    fn n(v: f64) -> String {
        if !v.is_finite() {
            return "null".into();
        }
        format!("{}", (v * 100.0).round() / 100.0)
    }

    fn width(font: &UIFont, text: &str) -> f64 {
        let key = unsafe { NSFontAttributeName };
        let attrs = NSDictionary::from_slices(&[key], &[AsRef::<AnyObject>::as_ref(font)]);
        let s: NSSize = unsafe { msg_send![&*NSString::from_str(text), sizeWithAttributes: &*attrs] };
        s.width
    }

    /// Avances en centièmes de point : U+0020-7E, U+00A0-17F, ponctuation.
    fn font(name: &str, f: &UIFont) {
        let chars = (0x20..0x7Fu32).chain(0xA0..0x180).filter_map(char::from_u32).chain("–—‘’“”•…€−→".chars());
        // Une avance isolée est arrondie au pixel : dix lettres à la suite.
        let advances = chars.map(|c| format!("{}", (width(f, &c.to_string().repeat(10)) * 10.0).round()));
        let (size, line, ascender): (f64, f64, f64) = unsafe { (msg_send![f, pointSize], msg_send![f, lineHeight], msg_send![f, ascender]) };
        let sample = width(f, "Voyage à Lisbonne 128");
        say(&format!("police-{name}"), format!("{{\"size\":{},\"line\":{},\"ascender\":{},\"sample\":{},\"advances\":{}}}", n(size), n(line), n(ascender), n(sample), list(advances)));
    }

    fn colors() {
        let names = [
            "labelColor", "secondaryLabelColor", "tertiaryLabelColor", "placeholderTextColor", "linkColor", "systemBackgroundColor", "secondarySystemBackgroundColor",
            "tertiarySystemBackgroundColor", "systemGroupedBackgroundColor", "secondarySystemGroupedBackgroundColor", "separatorColor", "opaqueSeparatorColor",
            "systemFillColor", "secondarySystemFillColor", "tertiarySystemFillColor", "quaternarySystemFillColor", "systemBlueColor", "systemGreenColor",
            "systemOrangeColor", "systemRedColor", "systemGrayColor", "systemGray2Color", "systemGray3Color", "systemGray4Color", "systemGray5Color", "systemGray6Color",
        ];
        let mut out = Vec::new();
        for name in names {
            let sel = nativeui_backend_uikit::objc2::runtime::Sel::register(&std::ffi::CString::new(name).unwrap());
            let mut both = Vec::new();
            for style in [1isize, 2] {
                let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
                unsafe {
                    let c: Retained<UIColor> = msg_send![class!(UIColor), performSelector: sel];
                    let traits: Retained<AnyObject> = msg_send![class!(UITraitCollection), traitCollectionWithUserInterfaceStyle: style];
                    let c: Retained<UIColor> = msg_send![&c, resolvedColorWithTraitCollection: &*traits];
                    c.getRed_green_blue_alpha(&mut r, &mut g, &mut b, &mut a);
                }
                let to = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                both.push(format!("\"#{:02x}{:02x}{:02x}{:02x}\"", to(r), to(g), to(b), to(a)));
            }
            out.push(format!("\"{name}\":{}", list(both)));
        }
        say("couleurs", format!("{{{}}}", out.join(",")));
    }

    /// Vues d'un contrôle, à deux niveaux : classe et cadre.
    fn inside(v: &UIView, depth: usize) -> String {
        let f = v.frame();
        let below = if depth == 0 { String::new() } else { format!(",\"in\":{}", list(v.subviews().iter().map(|s| inside(&s, depth - 1)))) };
        let radius: f64 = v.layer().cornerRadius();
        format!("{{\"c\":\"{}\",\"r\":[{},{},{},{}],\"radius\":{}{below}}}", v.class().name().to_string_lossy(), n(f.origin.x), n(f.origin.y), n(f.size.width), n(f.size.height), n(radius))
    }

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("thread principal");
        let backend = UiKitBackend::new().expect("UIKit ne démarre pas");
        let metrics: Rc<Cell<Option<ScreenMetrics>>> = Rc::default();
        let m = metrics.clone();
        backend.set_event_sink(Rc::new(move |e| {
            if let UiEvent::ScreenChanged { metrics, .. } = e {
                m.set(Some(metrics));
            }
        }));
        let widgets = galerie::build(&*backend);
        backend.apply(Mutation::Present { window: galerie::WINDOW });

        let v = NSProcessInfo::processInfo().operatingSystemVersion();
        #[allow(deprecated)]
        let screen = UIScreen::mainScreen(mtm).bounds().size;
        let device = UIDevice::currentDevice(mtm);
        let model = NSProcessInfo::processInfo().environment().objectForKey(&NSString::from_str("SIMULATOR_DEVICE_NAME")).map_or_else(|| device.model().to_string(), |s| s.to_string());
        say("appareil", format!("{{\"ios\":\"{}.{}.{}\",\"model\":\"{model}\",\"width\":{},\"height\":{}}}", v.majorVersion, v.minorVersion, v.patchVersion, n(screen.width), n(screen.height)));
        colors();

        let b = backend.clone();
        let screens: RefCell<Vec<String>> = RefCell::default();
        let (mut step, mut wait) = (0, 0);
        let edges = move |name: &str| {
            let Some(m) = metrics.get() else { return format!("\"{name}\":null") };
            let s = m.safe_area;
            format!("\"{name}\":[{},{},{},{},{},{},{}]", n(m.width as f64), n(m.height as f64), n(s.top as f64), n(s.right as f64), n(s.bottom as f64), n(s.left as f64), n(m.keyboard as f64))
        };
        let set = move |id, prop| b.apply(Mutation::Set { id, prop });
        let b = backend.clone();
        backend.start_timer(1500, Box::new(move || {
            // Le temps que l'ordinateur prenne sa photo.
            if wait > 0 {
                wait -= 1;
                return true;
            }
            step += 1;
            let mut pose = |name: &str| {
                println!("POSE {name}");
                wait = 2;
            };
            let scroll = |y| Prop::ScrollOffset(y);
            match step {
                2 => {
                    for (name, id) in &widgets {
                        if let Some(l) = name.strip_prefix("label").and_then(|_| b.view(*id)).and_then(|v| v.downcast::<UILabel>().ok()) {
                            if *name != "label-wrap" {
                                font(name, &l.font().expect("police"));
                            }
                        }
                    }
                    let sizes = widgets.iter().map(|(name, id)| {
                        let r = b.bounds(*id).ok().flatten().unwrap_or_default();
                        format!("\"{name}\":[{},{}]", n(r.width), n(r.height))
                    });
                    say("tailles", format!("{{{}}}", sizes.collect::<Vec<_>>().join(",")));
                    let names = ["button", "checkbox", "switch", "slider", "progress", "number", "combo", "segmented", "date", "info", "list-two"];
                    let shown = widgets.iter().filter(|w| names.contains(&w.0)).filter_map(|(name, id)| Some(format!("\"{name}\":{}", inside(&*b.view(*id)?, 3))));
                    say("vues", format!("{{{}}}", shown.collect::<Vec<_>>().join(",")));
                    screens.borrow_mut().push(edges("nue"));
                    pose("haut");
                }
                3 => {
                    set(galerie::SCROLL, scroll(640.0));
                    pose("milieu");
                }
                4 => {
                    set(galerie::SCROLL, scroll(1280.0));
                    pose("bas");
                }
                5 => {
                    set(galerie::SCROLL, scroll(0.0));
                    set(galerie::WINDOW, Prop::Title("Galerie".into()));
                }
                6 => {
                    screens.borrow_mut().push(edges("titre"));
                    set(galerie::WINDOW, Prop::Search(Some("Rechercher".into())));
                }
                7 => {
                    screens.borrow_mut().push(edges("recherche"));
                    set(galerie::WINDOW, Prop::Search(None));
                    let field = widgets.iter().find(|w| w.0 == "line-edit").expect("champ").1;
                    set(field, Prop::Focus);
                }
                9 => pose("clavier"),
                10 => {
                    screens.borrow_mut().push(edges("clavier"));
                    let (d, inner) = (WidgetId(500), WidgetId(501));
                    b.apply(Mutation::Create { id: d, kind: WidgetKind::Dialog });
                    b.apply(Mutation::Create { id: inner, kind: WidgetKind::Box(Orientation::Vertical) });
                    b.apply(Mutation::Insert { parent: d, child: inner, index: 0 });
                    set(d, Prop::Title("Dialogue".into()));
                    b.apply(Mutation::Present { window: d });
                }
                12 => pose("dialogue"),
                13 => {
                    let r = b.bounds(WidgetId(501)).ok().flatten().unwrap_or_default();
                    screens.borrow_mut().push(format!("\"dialogue\":[{},{},{},{}]", n(r.x), n(r.y), n(r.width), n(r.height)));
                    b.apply(Mutation::Close { window: WidgetId(500) });
                }
                15 => {
                    set(galerie::WINDOW, Prop::StyleClass("tabs".into()));
                    let items = ["Notes", "Dessin", "Réglages"].map(|t| NavItem::new(t, t, StandardIcon::Star)).to_vec();
                    set(galerie::WINDOW, Prop::Navigation { items, footer: Vec::new() });
                }
                17 => pose("onglets"),
                18 => {
                    screens.borrow_mut().push(edges("onglets"));
                    say("ecran", format!("{{{}}}", screens.borrow().join(",")));
                    let window = b.window(Some(galerie::WINDOW)).expect("fenêtre");
                    say("onglets", inside(&window, 6));
                    println!("NATIVEUI_SORTIE=0");
                    std::process::exit(0)
                }
                _ => {}
            }
            true
        }));
    }
}

#[cfg(not(target_os = "ios"))]
fn main() {}
