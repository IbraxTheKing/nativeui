//! Suite de conformité commune sur le vrai backend GTK.
//!
//! Il faut un écran (réel, Wayland ou Xvfb) : le test ne tourne qu'avec
//! `NATIVEUI_CONFORMANCE=1`, par exemple en CI :
//!
//! ```sh
//! NATIVEUI_CONFORMANCE=1 xvfb-run -a cargo test -p nativeui-backend-gtk --test conformite -- --nocapture
//! ```

#[test]
fn conformite() {
    if !nativeui_conformance::requested() {
        eprintln!("conformité GTK ignorée (NATIVEUI_CONFORMANCE=1 pour la lancer)");
        return;
    }
    let backend = nativeui_backend_gtk::GtkBackend::new().expect("GTK ne démarre pas (écran disponible ?)");
    let report = nativeui_conformance::run(backend);
    println!("{}", report.to_markdown());
    report.write_if_requested();
    assert!(report.failures().is_empty(), "{}", report.to_markdown());
}
