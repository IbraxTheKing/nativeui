use super::*;

fn simulator(device: &str) -> Rc<Simulator> {
    Simulator::start(Options { open: false, ..Options::for_device(device).expect("appareil") }).expect("simulateur")
}

/// La suite commune à tous les backends. Le focus et le défilement viennent de
/// la page : avec `NATIVEUI_CHROME=chemin`, ce navigateur l'ouvre, sinon ces
/// cas sont laissés de côté.
#[test]
fn conformity() {
    let s = simulator("iphone-17");
    let chrome = std::env::var_os("NATIVEUI_CHROME").map(|c| {
        let dir = std::env::temp_dir().join(format!("nativeui-chrome-{}", std::process::id()));
        let child = std::process::Command::new(c)
            .args(["--headless", "--no-sandbox", "--no-first-run", "--window-size=900,1000", &format!("--user-data-dir={}", dir.display()), s.url()])
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("navigateur");
        (child, dir)
    });
    let runner = nativeui_conformance::Runner::new(s.clone());
    if chrome.is_some() {
        // La page arrive et s'installe.
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            s.turn(Duration::from_millis(50));
        }
    }
    while runner.tick() {
        let next = Instant::now() + Duration::from_millis(if chrome.is_some() { 30 } else { 1 });
        while Instant::now() < next {
            s.turn(Duration::from_millis(5));
        }
    }
    let report = runner.report();
    // Ce backend se dit iOS sur un ordinateur : c'est tout son rôle.
    let mut allowed = vec!["capacites.coherentes"];
    if let Some((mut child, dir)) = chrome {
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(dir);
    } else {
        allowed.extend(["focus.canvas", "focus.clavier", "evenements.defilement"]);
    }
    let failures: Vec<_> = report.failures().into_iter().filter(|f| !allowed.contains(&f.name)).collect();
    assert!(failures.is_empty(), "{}", report.to_markdown());
}
