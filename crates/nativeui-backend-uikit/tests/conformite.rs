//! Suite de conformité commune sur le vrai backend UIKit, dans le simulateur :
//!
//! ```sh
//! NATIVEUI_CONFORMANCE=1 cargo test -p nativeui-backend-uikit --target aarch64-apple-ios-sim --test conformite
//! ```
//!
//! `UIApplicationMain` ne rend jamais la main : le programme s'arrête
//! lui-même, et donne son résultat à `tools/ios/simulateur.sh`.

#[cfg(target_os = "ios")]
fn main() {
    if !nativeui_conformance::requested() {
        finish(
            "conformité UIKit ignorée (NATIVEUI_CONFORMANCE=1 pour la lancer)",
            0,
        );
    }
    nativeui_backend_uikit::launch(|| {
        let backend = nativeui_backend_uikit::UiKitBackend::new().expect("UIKit ne démarre pas");
        nativeui_conformance::start(backend, |report| {
            report.write_if_requested();
            finish(
                &report.to_markdown(),
                i32::from(!report.failures().is_empty()),
            );
        });
    })
}

#[cfg(target_os = "ios")]
fn finish(text: &str, code: i32) -> ! {
    println!("{text}\nNATIVEUI_SORTIE={code}");
    std::process::exit(code)
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("conformité UIKit ignorée : iOS seulement");
}
