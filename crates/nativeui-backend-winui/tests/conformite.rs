//! Suite de conformité commune sur le vrai backend WinUI.
//!
//! Il faut un écran (session Windows) et le Windows App Runtime : le test ne tourne qu'avec
//! `NATIVEUI_CONFORMANCE=1`, par exemple en CI :
//!
//! ```sh
//! NATIVEUI_CONFORMANCE=1 cargo test -p nativeui-backend-winui --test conformite -- --nocapture
//! ```
//!
//! Sans le harnais de test (`harness = false`) : le backend doit tourner sur
//! le thread principal, ce qu'exige AppKit.

#[cfg(windows)]
fn main() {
    if !nativeui_conformance::requested() {
        eprintln!("conformité WinUI ignorée (NATIVEUI_CONFORMANCE=1 pour la lancer)");
        return;
    }
    // La DLL d'amorçage du Windows App Runtime doit être à côté de
    // l'exécutable du test.
    if let (Some(dll), Ok(exe)) = (
        option_env!("NATIVEUI_WINUI_BOOTSTRAP_DLL"),
        std::env::current_exe(),
    ) {
        if let Some(dir) = exe.parent() {
            let _ = std::fs::copy(dll, dir.join("Microsoft.WindowsAppRuntime.Bootstrap.dll"));
        }
    }
    let backend = nativeui_backend_winui::WinUiBackend::new().expect("WinUI ne démarre pas");
    let report = nativeui_conformance::run(backend);
    println!("{}", report.to_markdown());
    report.write_if_requested();
    if !report.failures().is_empty() {
        eprintln!(
            "conformité WinUI : {} cas en échec",
            report.failures().len()
        );
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {}
