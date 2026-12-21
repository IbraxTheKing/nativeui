#![cfg(target_os = "macos")]
//! Suite de conformité commune sur le vrai backend AppKit.
//!
//! Il faut un écran (session macOS) : le test ne tourne qu'avec
//! `NATIVEUI_CONFORMANCE=1`, par exemple en CI :
//!
//! ```sh
//! NATIVEUI_CONFORMANCE=1 cargo test -p nativeui-backend-appkit --test conformite -- --nocapture
//! ```

#[test]
fn conformite() {
    if !nativeui_conformance::requested() {
        eprintln!("conformité AppKit ignorée (NATIVEUI_CONFORMANCE=1 pour la lancer)");
        return;
    }
    let backend = nativeui_backend_appkit::AppKitBackend::new().expect("AppKit ne démarre pas (écran disponible ?)");
    let report = nativeui_conformance::run(backend);
    println!("{}", report.to_markdown());
    report.write_if_requested();
    assert!(report.failures().is_empty(), "{}", report.to_markdown());
}
