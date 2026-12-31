//! Application, minuteurs, version, capacités.

use std::ffi::c_char;

use nativeui::{Application, StyleSheet, Support, Timer};

use crate::registry::{self, context, get, register, Object};
use crate::status::{err, invalid, pointer, run, status, NuiStatus, NUI_ERROR_INVALID_ARGUMENT};
use crate::text::{give, put, text};
use crate::types::*;

/// Version de l'ABI de la bibliothèque chargée : majeure × 65536 + mineure. À
/// comparer à `NUI_ABI_VERSION_MAJOR` et `NUI_ABI_VERSION_MINOR` de l'en-tête :
/// même majeure, et mineure au moins égale (en version 0 : exactement égale).
#[no_mangle]
pub extern "C" fn nui_abi_version() -> u32 {
    NUI_ABI_VERSION_MAJOR << 16 | NUI_ABI_VERSION_MINOR
}

/// Version de NativeUI, « 1.0.0 ». Ne pas libérer.
#[no_mangle]
pub extern "C" fn nui_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

/// Crée l'application avec l'interface du système. À faire avant tout le
/// reste, sur le thread qui fera tourner la boucle : le thread principal,
/// obligatoirement sous macOS. `app_id` : « org.exemple.bonjour ».
///
/// Une seule application par processus. NULL si l'interface est indisponible
/// (aucun affichage : `NUI_ERROR_PLATFORM`).
#[no_mangle]
pub unsafe extern "C" fn nui_application_create(app_id: *const c_char) -> *mut NuiApplication {
    pointer(|| {
        let id = text(app_id, "app_id")?;
        registry::start(|| {
            #[cfg(windows)]
            crate::windows::load_bootstrap();
            Ok((Application::try_new(&id)?, None))
        })
    })
}

/// Fait tourner la boucle d'événements. Rend la main après
/// `nui_application_quit`, ou à la fermeture de la dernière fenêtre.
///
/// **Sur Android et iOS**, le système tient déjà la boucle : la fonction rend
/// la main tout de suite et l'interface continue de vivre. Ce dont se servent
/// les rappels doit donc survivre à la fonction qui a appelé celle-ci. Voir
/// `nui_application_is_running`.
///
/// **Une seule fois** par application : ensuite, il ne reste qu'à la détruire.
/// Seule une application sans affichage (`nui_test_application_create`) se
/// relance ; pour une autre, `NUI_ERROR_INVALID_STATE`.
#[no_mangle]
pub unsafe extern "C" fn nui_application_run(app: *mut NuiApplication) -> NuiStatus {
    status(|| registry::run_loop(get(app)?))
}

/// La boucle tourne-t-elle ? Sur Android et iOS, oui aussi **après** le retour
/// de `nui_application_run`, et jusqu'à la fin de l'activité ou du processus.
/// Détruire l'application est alors sans effet : elle part avec eux.
#[no_mangle]
pub unsafe extern "C" fn nui_application_is_running(app: *mut NuiApplication, result: *mut NuiBool) -> NuiStatus {
    status(|| {
        get(app)?;
        put(result, || Ok(registry::is_running()?.into()))
    })
}

/// Demande l'arrêt de la boucle. Les objets restent jusqu'à la destruction de
/// l'application, mais ne montrent plus rien. Sur Android, ferme l'activité ;
/// sans effet sur iOS, où une application ne se ferme pas elle-même.
#[no_mangle]
pub unsafe extern "C" fn nui_application_quit(app: *mut NuiApplication) -> NuiStatus {
    status(|| {
        get(app)?.quit();
        Ok(())
    })
}

/// Arrêter la boucle à la fermeture de la dernière fenêtre ? Oui par défaut.
#[no_mangle]
pub unsafe extern "C" fn nui_application_set_quit_on_last_window(app: *mut NuiApplication, quit: NuiBool) -> NuiStatus {
    status(|| {
        get(app)?.set_quit_on_last_window_closed(quit != 0);
        Ok(())
    })
}

/// Suit le thème du système, ou en impose un.
#[no_mangle]
pub unsafe extern "C" fn nui_application_set_color_scheme(app: *mut NuiApplication, scheme: NuiColorScheme) -> NuiStatus {
    status(|| {
        get(app)?.set_color_scheme(color_scheme(scheme)?);
        Ok(())
    })
}

/// Couleur d'accent de l'application ; NULL : celle du système.
#[no_mangle]
pub unsafe extern "C" fn nui_application_set_accent_color(app: *mut NuiApplication, accent: *const NuiColor) -> NuiStatus {
    status(|| {
        get(app)?.set_accent_color(color(accent));
        Ok(())
    })
}

/// L'interface est-elle sombre en ce moment ?
#[no_mangle]
pub unsafe extern "C" fn nui_application_is_dark(app: *mut NuiApplication, result: *mut NuiBool) -> NuiStatus {
    status(|| {
        let app = get(app)?;
        put(result, || Ok(app.appearance().dark.into()))
    })
}

/// Langue du système, « fr-FR ». À libérer par `nui_string_free`.
#[no_mangle]
pub unsafe extern "C" fn nui_application_locale(app: *mut NuiApplication) -> *mut c_char {
    pointer(|| Ok(give(&get(app)?.locale())))
}

/// Ajoute une feuille de style `.nuis`, ou remplace celle du même nom. Une
/// erreur de syntaxe laisse l'ancienne en place.
#[no_mangle]
pub unsafe extern "C" fn nui_application_set_style_sheet(app: *mut NuiApplication, name: *const c_char, source: *const c_char) -> NuiStatus {
    status(|| {
        get(app)?;
        let (name, source) = (text(name, "name")?, text(source, "source")?);
        match StyleSheet::parse(&source) {
            Ok(s) => context()?.set_style_sheet(&name, s),
            Err(e) => return err(NUI_ERROR_INVALID_ARGUMENT, format!("feuille {name:?} : {e}")),
        }
        Ok(())
    })
}

/// Retire une feuille de style.
#[no_mangle]
pub unsafe extern "C" fn nui_application_remove_style_sheet(app: *mut NuiApplication, name: *const c_char) -> NuiStatus {
    status(|| {
        get(app)?;
        context()?.remove_style_sheet(&text(name, "name")?);
        Ok(())
    })
}

/// Fait lire un texte par le lecteur d'écran.
#[no_mangle]
pub unsafe extern "C" fn nui_application_announce(app: *mut NuiApplication, message: *const c_char, when: NuiPoliteness) -> NuiStatus {
    status(|| Ok(get(app)?.announce(&text(message, "message")?, politeness(when)?)?))
}

/// L'appel vient-il du thread de l'interface ? 0 sans application. Depuis
/// n'importe quel thread.
#[no_mangle]
pub extern "C" fn nui_is_ui_thread() -> NuiBool {
    run(|| Ok(registry::is_ui_thread())).is_ok_and(|v| v).into()
}

/// Système sur lequel tourne l'application.
#[no_mangle]
pub unsafe extern "C" fn nui_application_platform(app: *mut NuiApplication, result: *mut NuiPlatform) -> NuiStatus {
    status(|| {
        let app = get(app)?;
        put(result, || Ok(platform(app.capabilities().platform)))
    })
}

/// Bibliothèque graphique du système, « GTK 4.14 / libadwaita 1.5 ». À libérer
/// par `nui_string_free`.
#[no_mangle]
pub unsafe extern "C" fn nui_application_toolkit(app: *mut NuiApplication) -> *mut c_char {
    pointer(|| Ok(give(&get(app)?.capabilities().toolkit)))
}

/// Ce système fournit-il cette fonctionnalité ?
#[no_mangle]
pub unsafe extern "C" fn nui_application_support(app: *mut NuiApplication, feature: NuiCapability, result: *mut NuiSupport) -> NuiStatus {
    status(|| {
        let (app, c) = (get(app)?, capability(feature)?);
        put(result, || {
            Ok(match app.capabilities().support(c) {
                Support::Supported => NUI_SUPPORT_FULL,
                Support::Partial { .. } => NUI_SUPPORT_PARTIAL,
                _ => NUI_SUPPORT_NONE,
            })
        })
    })
}

// ── Minuteurs ───────────────────────────────────────────────────────────

/// Crée un minuteur arrêté, qui émettra `NUI_EVENT_TIMEOUT` toutes les
/// `interval_ms` millisecondes. L'arrêter dans son rappel en fait un minuteur
/// à un seul battement.
#[no_mangle]
pub extern "C" fn nui_timer_create(interval_ms: u32) -> *mut NuiTimer {
    pointer(|| {
        registry::ready()?;
        register(Object::Timer(Timer::with_interval(interval_ms.into())))
    })
}

/// Démarre, ou repart de zéro.
#[no_mangle]
pub unsafe extern "C" fn nui_timer_start(timer: *mut NuiTimer) -> NuiStatus {
    status(|| {
        get(timer)?.start();
        Ok(())
    })
}

/// Arrête.
#[no_mangle]
pub unsafe extern "C" fn nui_timer_stop(timer: *mut NuiTimer) -> NuiStatus {
    status(|| {
        get(timer)?.stop();
        registry::timer_stopped(timer as usize)
    })
}

/// Change le délai ; un minuteur en marche repart de zéro.
#[no_mangle]
pub unsafe extern "C" fn nui_timer_set_interval(timer: *mut NuiTimer, interval_ms: u32) -> NuiStatus {
    status(|| {
        if interval_ms == 0 {
            return invalid("délai nul");
        }
        get(timer)?.set_interval(interval_ms.into());
        Ok(())
    })
}
