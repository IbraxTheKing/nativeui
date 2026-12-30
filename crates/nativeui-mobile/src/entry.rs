//! Point d'entrée d'une application mobile.
//!
//! Sur desktop, l'application a un `main`. Android charge une bibliothèque et
//! l'appelle depuis son activité ; iOS n'accepte des vues qu'une fois
//! `UIApplicationMain` lancé. Une même fonction sert partout :
//!
//! ```ignore
//! // src/lib.rs, avec crate-type = ["cdylib", "rlib"]
//! pub fn app() {
//!     let app = Application::new("com.exemple.notes");
//!     // … fenêtre, widgets …
//!     app.exec();
//! }
//! nativeui_mobile::entry_point!(app);
//!
//! // src/main.rs (desktop, iOS)
//! fn main() { nativeui_mobile::launch(notes::app) }
//! ```
//!
//! Sur mobile, `exec` rend la main tout de suite, et la fonction peut être
//! appelée **plusieurs fois** dans le même processus : Android garde le
//! processus quand il détruit l'activité.

/// Lance l'application depuis un `main` (desktop, iOS). Sur iOS, ne rend
/// jamais la main.
pub fn launch(app: fn()) {
    #[cfg(any(target_os = "android", feature = "android-hote"))]
    {
        let _ = app;
        panic!("NativeUI : sur Android, l'activité lance l'application (nativeui_mobile::entry_point!)");
    }
    #[cfg(all(target_os = "ios", not(feature = "android-hote")))]
    nativeui_backend_uikit::launch(app);
    #[cfg(not(any(target_os = "android", target_os = "ios", feature = "android-hote")))]
    app();
}

/// Déclare l'application au système. Sans effet sur desktop. Voir
/// [`entry`](crate::entry).
#[cfg(not(any(target_os = "android", feature = "android-hote")))]
#[macro_export]
macro_rules! entry_point {
    ($app:path) => {
        const _: fn() = $app;
    };
}

/// Déclare l'application au système : écrit la méthode native appelée par
/// `ax.ibr.nativeui.NativeUiActivity`. Voir [`entry`](crate::entry).
#[cfg(any(target_os = "android", feature = "android-hote"))]
#[macro_export]
macro_rules! entry_point {
    ($app:path) => {
        #[no_mangle]
        pub extern "system" fn Java_ax_ibr_nativeui_Native_start<'a>(
            env: $crate::entry::android::jni::JNIEnv<'a>,
            _class: $crate::entry::android::jni::objects::JClass<'a>,
            host: $crate::entry::android::jni::objects::JObject<'a>,
        ) {
            $crate::entry::android::start(env, host, $app)
        }
    };
}

/// Utilisé par [`entry_point!`](crate::entry_point).
#[doc(hidden)]
#[cfg(any(target_os = "android", feature = "android-hote"))]
pub mod android {
    pub use nativeui_backend_android::{jni, start};
}
