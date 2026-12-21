#![cfg(windows)]
//! Suite de conformité commune sur le vrai backend WinUI.
//!
//! Il faut un écran (session Windows) et le Windows App Runtime : le test ne tourne qu'avec
//! `NATIVEUI_CONFORMANCE=1`, par exemple en CI :
//!
//! ```sh
//! NATIVEUI_CONFORMANCE=1 cargo test -p nativeui-backend-winui --test conformite -- --nocapture
//! ```

#[test]
fn conformite() {
    if !nativeui_conformance::requested() {
        eprintln!("conformité WinUI ignorée (NATIVEUI_CONFORMANCE=1 pour la lancer)");
        return;
    }
    let backend = nativeui_backend_winui::WinUiBackend::new().expect("WinUI ne démarre pas (écran disponible ?)");
    let report = nativeui_conformance::run(backend);
    println!("{}", report.to_markdown());
    report.write_if_requested();
    assert!(report.failures().is_empty(), "{}", report.to_markdown());
}
