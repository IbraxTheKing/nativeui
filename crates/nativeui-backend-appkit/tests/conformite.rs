//! Suite de conformité commune sur le vrai backend AppKit.
//!
//! Il faut un écran (session macOS) : le test ne tourne qu'avec
//! `NATIVEUI_CONFORMANCE=1`, par exemple en CI :
//!
//! ```sh
//! NATIVEUI_CONFORMANCE=1 cargo test -p nativeui-backend-appkit --test conformite -- --nocapture
//! ```
//!
//! Sans le harnais de test (`harness = false`) : le backend doit tourner sur
//! le thread principal, ce qu'exige AppKit.

#[cfg(target_os = "macos")]
fn main() {
    if !nativeui_conformance::requested() {
        eprintln!("conformité AppKit ignorée (NATIVEUI_CONFORMANCE=1 pour la lancer)");
        return;
    }
    let backend = nativeui_backend_appkit::AppKitBackend::new().expect("AppKit ne démarre pas");
    let report = nativeui_conformance::run(backend);
    println!("{}", report.to_markdown());
    report.write_if_requested();
    if !report.failures().is_empty() {
        eprintln!(
            "conformité AppKit : {} cas en échec",
            report.failures().len()
        );
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}
