//! Place `Microsoft.WindowsAppRuntime.Bootstrap.dll` à côté des exécutables.
//!
//! Cette petite DLL (fournie par Microsoft pour être livrée avec les
//! applications non empaquetées) trouve le Windows App Runtime installé sur la
//! machine. Elle vient du paquet NuGet `Microsoft.WindowsAppSDK.Foundation` :
//!
//! - `NATIVEUI_WINAPPSDK_BOOTSTRAP_DLL=chemin\vers\la.dll` : utilise ce fichier ;
//! - sinon le paquet est téléchargé une fois (curl.exe + tar.exe, présents
//!   dans Windows 10 1803+) et mis en cache dans `target/winappsdk/<version>` ;
//! - `NATIVEUI_WINUI_NO_DOWNLOAD=1` désactive le téléchargement (hors ligne) :
//!   copiez alors la DLL vous-même à côté de l'exécutable.
//!
//! Rien n'est fait quand la machine qui compile n'est pas Windows (simple
//! vérification croisée `cargo check --target x86_64-pc-windows-msvc`).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SDK_VERSION: &str = "2.7.2";
const DLL: &str = "Microsoft.WindowsAppRuntime.Bootstrap.dll";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=NATIVEUI_WINAPPSDK_BOOTSTRAP_DLL");
    println!("cargo:rerun-if-env-changed=NATIVEUI_WINUI_NO_DOWNLOAD");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || !cfg!(windows) {
        return;
    }
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "win-x64",
        Ok("aarch64") => "win-arm64",
        Ok("x86") => "win-x86",
        other => {
            println!("cargo:warning=NativeUI WinUI : architecture non prise en charge ({other:?})");
            return;
        }
    };

    let source = match env::var_os("NATIVEUI_WINAPPSDK_BOOTSTRAP_DLL") {
        Some(p) => PathBuf::from(p),
        None => match fetch(arch) {
            Ok(p) => p,
            Err(e) => {
                println!("cargo:warning=NativeUI WinUI : {DLL} non obtenue ({e}). Copiez-la à côté de l'exécutable.");
                return;
            }
        },
    };

    // Pour les tests (dont l'exécutable n'est pas toujours dans le dossier
    // du profil) : chemin de la DLL, recopiée à côté de l'exécutable.
    println!(
        "cargo:rustc-env=NATIVEUI_WINUI_BOOTSTRAP_DLL={}",
        source.display()
    );

    // OUT_DIR = target/<triple?>/<profil>/build/<crate>-<hash>/out, ou
    // target/<triple?>/<profil>/build/<crate>/<hash>/out (nouvelle
    // disposition de Cargo) : le profil est le parent du dossier « build ».
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let Some(profile_dir) = out
        .ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == "build"))
        .and_then(|b| b.parent())
    else {
        return;
    };
    for dir in [
        profile_dir.to_path_buf(),
        profile_dir.join("examples"),
        profile_dir.join("deps"),
    ] {
        let _ = fs::create_dir_all(&dir);
        if let Err(e) = fs::copy(&source, dir.join(DLL)) {
            println!(
                "cargo:warning=NativeUI WinUI : copie de {DLL} vers {} impossible : {e}",
                dir.display()
            );
        }
    }
}

/// Télécharge et extrait la DLL du paquet NuGet, avec cache.
fn fetch(arch: &str) -> Result<PathBuf, String> {
    let target_dir = target_dir();
    let cache = target_dir.join("winappsdk").join(SDK_VERSION);
    let dll = cache.join("runtimes").join(arch).join("native").join(DLL);
    if dll.exists() {
        return Ok(dll);
    }
    if env::var_os("NATIVEUI_WINUI_NO_DOWNLOAD").is_some() {
        return Err("téléchargement désactivé par NATIVEUI_WINUI_NO_DOWNLOAD".into());
    }
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let pkg = "microsoft.windowsappsdk.foundation";
    let url = format!(
        "https://api.nuget.org/v3-flatcontainer/{pkg}/{SDK_VERSION}/{pkg}.{SDK_VERSION}.nupkg"
    );
    let archive = cache.join("foundation.zip");
    run(Command::new("curl.exe")
        .args(["-sSfL", "-o"])
        .arg(&archive)
        .arg(&url))?;
    let member = format!("runtimes/{arch}/native/{DLL}");
    run(Command::new("tar.exe")
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(&cache)
        .arg(&member))?;
    let _ = fs::remove_file(&archive);
    if dll.exists() {
        Ok(dll)
    } else {
        Err(format!("{member} absent du paquet"))
    }
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("{cmd:?} : {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?} a échoué ({status})"))
    }
}

fn target_dir() -> PathBuf {
    if let Some(dir) = env::var_os("CARGO_TARGET_DIR") {
        return PathBuf::from(dir);
    }
    // OUT_DIR est sous target/ : on remonte jusqu'au dossier qui contient « build ».
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    out.ancestors()
        .find(|p| p.file_name().map(|n| n == "target").unwrap_or(false))
        .map(Path::to_path_buf)
        .unwrap_or_else(|| out.ancestors().nth(4).unwrap().to_path_buf())
}
