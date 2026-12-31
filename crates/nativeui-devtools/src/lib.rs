//! # nativeui-devtools — essayer et observer une application NativeUI
//!
//! - [`simulator`] : l'application tourne sur le poste de développement et
//!   s'affiche dans une page web qui imite un iPhone, sans Xcode ni Mac ;
//! - [`inspector`] : un programme extérieur (Europa nUI) lit l'arbre de
//!   widgets d'une application en marche et en change les propriétés.
//!
//! Une application n'appelle rien d'ici : la feature `devtools` de `nativeui`
//! branche les deux, selon les variables `NATIVEUI_SIMULATOR` et
//! `NATIVEUI_INSPECT` ([`wrap`]). Sans cette feature, rien de ce crate n'est
//! compilé dans l'application.

pub mod inspector;
mod model;
pub mod simulator;

use std::hash::{BuildHasher, Hasher};
use std::rc::Rc;

use nativeui_platform::{Backend, PlatformResult};

/// Backend de l'application en développement : le simulateur si
/// `NATIVEUI_SIMULATOR` le demande, sinon celui du système (`native`) ;
/// observé par l'inspecteur si `NATIVEUI_INSPECT` est définie.
pub fn wrap(native: impl FnOnce() -> PlatformResult<Rc<dyn Backend>>) -> PlatformResult<Rc<dyn Backend>> {
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let backend: Rc<dyn Backend> = match set("NATIVEUI_SIMULATOR") {
        Some(device) => {
            let mut options = simulator::Options::for_device(&device).ok_or_else(|| {
                let known: Vec<_> = simulator::DEVICES.iter().map(|d| d.id).collect();
                format!("NATIVEUI_SIMULATOR={device} : appareil inconnu (connus : {})", known.join(", "))
            })?;
            options.port = set("NATIVEUI_SIMULATOR_PORT").and_then(|p| p.parse().ok()).unwrap_or(0);
            options.open = set("NATIVEUI_SIMULATOR_OPEN").as_deref() != Some("0");
            simulator::Simulator::start(options)?
        }
        None => native()?,
    };
    match set("NATIVEUI_INSPECT").or_else(android_setting) {
        Some(port) => Ok(inspector::Inspector::start(backend, &port)?),
        None => Ok(backend),
    }
}

/// Une application Android ne reçoit pas de variables : `adb shell setprop
/// debug.nativeui.inspect 8123/jeton` en tient lieu.
fn android_setting() -> Option<String> {
    if !cfg!(target_os = "android") {
        return None;
    }
    let out = std::process::Command::new("getprop").arg("debug.nativeui.inspect").output().ok()?;
    Some(String::from_utf8(out.stdout).ok()?.trim().to_string()).filter(|v| !v.is_empty())
}

/// 128 bits imprévisibles, sans dépendance : les clés de `RandomState` viennent
/// du générateur du système.
pub(crate) fn token() -> String {
    let word = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", word(), word() ^ word().rotate_left(17))
}
