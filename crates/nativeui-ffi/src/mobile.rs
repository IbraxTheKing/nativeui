//! Points d'entrée : `main` sur un ordinateur et sur iOS, activité sous Android.

use std::ffi::c_void;
use std::rc::Rc;

use nativeui::{MainWindow, Margins, Widget};
use nativeui_platform::{Capability, Prop, UiEvent};

use crate::registry;
use crate::status::{err, status, NuiStatus, Res, NUI_ERROR_NULL_ARGUMENT};

/// Fonction de l'application : la créer, montrer une fenêtre, appeler
/// `nui_application_run`. Aucune exception, aucun `longjmp` ne doit en sortir.
pub type NuiMain = Option<unsafe extern "C" fn(user_data: *mut c_void)>;

/// `function` et ses données, sous une forme que Rust sait appeler.
fn entry(function: NuiMain, user_data: *mut c_void) -> Res<impl FnOnce() + 'static> {
    let Some(f) = function else {
        return err(NUI_ERROR_NULL_ARGUMENT, "fonction de l'application : NULL");
    };
    // SAFETY: `f` et `user_data` viennent ensemble du programme.
    Ok(move || unsafe { f(user_data) })
}

/// Lance l'application depuis `main`, sur le thread principal. Sur un
/// ordinateur, appelle simplement `function`, puis rend la main. **Sur iOS, ne
/// rend jamais la main** : le système appelle `function` quand l'écran est
/// prêt, et `user_data` doit rester valable jusque-là.
///
/// Sous Android, il n'y a pas de `main` : `NUI_ERROR_INVALID_STATE`. `NUI_MAIN`
/// convient partout.
#[no_mangle]
pub unsafe extern "C" fn nui_launch(function: NuiMain, user_data: *mut c_void) -> NuiStatus {
    status(|| {
        let app = entry(function, user_data)?;
        launch(app)
    })
}

#[cfg(any(target_os = "android", feature = "android-hote"))]
fn launch(_: impl FnOnce() + 'static) -> Res<()> {
    err(crate::status::NUI_ERROR_INVALID_STATE, "sous Android, l'activité lance l'application : voir NUI_MAIN")
}

#[cfg(all(target_os = "ios", not(feature = "android-hote")))]
fn launch(app: impl FnOnce() + 'static) -> Res<()> {
    nativeui_backend_uikit::launch(app)
}

#[cfg(not(any(target_os = "android", target_os = "ios", feature = "android-hote")))]
fn launch(app: impl FnOnce() + 'static) -> Res<()> {
    app();
    Ok(())
}

/// Android : lance l'application dans l'activité. Écrit par `NUI_MAIN` ; à
/// appeler soi-même seulement depuis une autre liaison. `env` est le `JNIEnv *`
/// du thread principal, `host` l'objet reçu par `ax.ibr.nativeui.Native.start`.
/// Rend la main une fois `function` finie. `NUI_ERROR_UNSUPPORTED` ailleurs.
///
/// Appelée à chaque création de l'activité : Android garde souvent le processus
/// entre deux. L'application précédente est alors déjà détruite.
#[no_mangle]
pub unsafe extern "C" fn nui_android_start(env: *mut c_void, host: *mut c_void, function: NuiMain, user_data: *mut c_void) -> NuiStatus {
    status(|| {
        let app = entry(function, user_data)?;
        // SAFETY: garanties de l'appelant.
        unsafe { android(env, host, app) }
    })
}

#[cfg(any(target_os = "android", feature = "android-hote"))]
unsafe fn android(env: *mut c_void, host: *mut c_void, app: impl FnOnce() + 'static) -> Res<()> {
    use nativeui_backend_android::{jni, on_stop, start};
    if env.is_null() || host.is_null() {
        return err(NUI_ERROR_NULL_ARGUMENT, "env ou host : NULL");
    }
    // SAFETY: `env` est celui de ce thread, `host` une référence locale valable pendant l'appel.
    let (env, host) = unsafe { (jni::JNIEnv::from_raw(env.cast()), jni::objects::JObject::from_raw(host.cast())) };
    let env = env.or_else(|e| err(crate::status::NUI_ERROR_PLATFORM, format!("JNI : {e}")))?;
    start(env, host, move || {
        on_stop(registry::ended);
        app();
    });
    Ok(())
}

#[cfg(not(any(target_os = "android", feature = "android-hote")))]
unsafe fn android(_: *mut c_void, _: *mut c_void, _: impl FnOnce() + 'static) -> Res<()> {
    err(crate::status::NUI_ERROR_UNSUPPORTED, "réservé à Android")
}

/// Sur un téléphone, garde le contenu de la fenêtre hors des encoches et des
/// barres du système, et au-dessus du clavier virtuel.
pub(crate) fn keep_clear(window: &MainWindow) -> Res<()> {
    let c = registry::context()?;
    if c.capabilities().supports(Capability::ScreenMetrics) {
        let id = window.widget_id();
        c.add_handler(
            id,
            Rc::new(move |e| {
                if let (UiEvent::ScreenChanged { metrics, .. }, Ok(c)) = (e, registry::context()) {
                    let i = metrics.insets();
                    // Vers l'extérieur : jamais un pixel sous l'encoche.
                    let [top, right, bottom, left] = [i.top, i.right, i.bottom, i.left].map(|v| v.max(0.0).ceil() as i32);
                    c.set(id, Prop::Margins(Margins { top, right, bottom, left }));
                }
            }),
        );
    }
    Ok(())
}
