//! La suite tourne sur le backend d'enregistrement (sans écran) : elle doit
//! y passer entièrement, ce qui vérifie aussi la suite elle-même.

use nativeui_conformance::{Outcome, Runner};
use nativeui_core::testing::{presets, RecordingBackend};

#[test]
fn suite_passes_on_recording_backend() {
    // Le backend d'enregistrement n'émet pas d'événements de défilement de
    // lui-même : les tests les simulent.
    // Préréglage de l'OS qui exécute le test (la suite vérifie la plateforme).
    let mut caps = if cfg!(windows) {
        presets::windows11()
    } else if cfg!(target_os = "macos") {
        presets::macos26()
    } else {
        presets::linux_gtk()
    };
    caps.features
        .remove(&nativeui_platform::Capability::ViewportEvents);
    let b = RecordingBackend::new(caps);
    let runner = Runner::new(b.clone());
    let mut guard = 0;
    while runner.tick() {
        b.run_pending();
        b.fire_timers();
        std::thread::sleep(std::time::Duration::from_millis(1));
        guard += 1;
        assert!(guard < 10_000, "la suite ne termine pas");
    }
    let report = runner.report();
    println!("{}", report.to_markdown());
    assert!(report.failures().is_empty(), "{}", report.to_markdown());
    assert!(report
        .results
        .iter()
        .any(|r| r.name == "minuteurs" && r.outcome == Outcome::Passed));
}
