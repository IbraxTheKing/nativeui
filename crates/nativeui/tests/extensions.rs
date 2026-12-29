//! Extensions natives (fiche d'évolution, phase 4, § 10).

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};

#[test]
fn recording_backend_has_no_native_extension() {
    let b = RecordingBackend::new(presets::linux_gtk());
    let _app = Application::with_backend("test.natif", b);
    assert!(!nativeui::native::available());
    #[cfg(target_os = "linux")]
    {
        let label = Label::new("x");
        match nativeui::native::gtk::widget(&label) {
            Err(PlatformError::Unsupported(u)) => {
                assert_eq!(u.capability, Some(Capability::NativeHandles))
            }
            other => panic!("attendu Unsupported, reçu {:?}", other.map(|_| ())),
        }
    }
}
