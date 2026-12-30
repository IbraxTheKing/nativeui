//! Compile les programmes C et C++ du dépôt avec le compilateur du système et les
//! relie à la vraie bibliothèque, comme le ferait une application. Lance ceux des
//! autres langages sur cette même bibliothèque.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const CRATE: &str = env!("CARGO_MANIFEST_DIR");

/// Dossier de la bibliothèque partagée que Cargo vient de construire : celui de
/// ce test, celui du profil, ou un dossier voisin (Cargo récent en donne un par
/// unité de construction, `build/nativeui-ffi/<empreinte>/out`). La plus récente
/// l'emporte.
fn library_dir() -> PathBuf {
    let name = format!("{}nativeui_c{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
    let exe = std::env::current_exe().unwrap();
    let mut dirs: Vec<PathBuf> = exe.ancestors().skip(1).take(2).map(Path::to_path_buf).collect();
    if let Some(units) = exe.ancestors().nth(3).and_then(|d| std::fs::read_dir(d).ok()) {
        dirs.extend(units.flatten().map(|e| e.path().join("out")));
    }
    let date = |d: &PathBuf| std::fs::metadata(d.join(&name)).and_then(|m| m.modified()).ok();
    dirs.into_iter().filter(|d| date(d).is_some()).max_by_key(date).unwrap_or_else(|| panic!("{name} introuvable près de {}", exe.display()))
}

/// Compile `source` ; rend l'exécutable.
fn compile(source: &Path, cpp: bool) -> PathBuf {
    let lib = library_dir();
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{}{}", source.file_stem().unwrap().to_str().unwrap(), if cpp { "-cpp" } else { "" }));
    std::fs::create_dir_all(&out).unwrap();
    let triple = format!(
        "{}-{}",
        std::env::consts::ARCH,
        if cfg!(windows) { "pc-windows-msvc" } else if cfg!(target_os = "macos") { "apple-darwin" } else { "unknown-linux-gnu" }
    );
    let compiler = cc::Build::new().cpp(cpp).target(&triple).host(&triple).opt_level(0).debug(true).warnings(false).cargo_metadata(false).get_compiler();
    let exe = out.join(format!("programme{}", std::env::consts::EXE_SUFFIX));
    let mut c = compiler.to_command();
    c.current_dir(&out).arg(source);
    if compiler.is_like_msvc() {
        // Le fichier d'importation porte le nom que lui donne Cargo.
        c.args(["/nologo", "/utf-8", "/W3", "/WX", "/D_CRT_SECURE_NO_WARNINGS"]).arg(if cpp { "/std:c++17" } else { "/std:c11" });
        if cpp {
            c.args(["/EHsc", "/permissive-"]);
        }
        c.arg(format!("/I{CRATE}/include")).arg(format!("/I{CRATE}/../../bindings/cpp/include")).arg(format!("/Fe{}", exe.display())).arg(lib.join("nativeui_c.dll.lib"));
    } else {
        c.args(["-Wall", "-Wextra", "-Werror", "-pthread"]).arg(if cpp { "-std=c++17" } else { "-std=c99" });
        if !cpp {
            c.arg("-pedantic");
        }
        c.arg(format!("-I{CRATE}/include")).arg(format!("-I{CRATE}/../../bindings/cpp/include")).arg("-o").arg(&exe).arg(format!("-L{}", lib.display())).arg("-lnativeui_c");
        c.arg(format!("-Wl,-rpath,{}", out.display()));
        // Le nom que demande l'exécutable porte la version de l'ABI.
        let abi = nativeui_c::NUI_ABI_VERSION_MAJOR;
        let (file, versioned) =
            if cfg!(target_os = "macos") { ("libnativeui_c.dylib".into(), format!("libnativeui_c.{abi}.dylib")) } else { (String::from("libnativeui_c.so"), format!("libnativeui_c.so.{abi}")) };
        let link = out.join(versioned);
        let _ = std::fs::remove_file(&link);
        #[cfg(unix)]
        std::os::unix::fs::symlink(lib.join(file), link).unwrap();
        #[cfg(not(unix))]
        let _ = (file, link);
    }
    let r = c.output().expect("compilateur C");
    assert!(r.status.success(), "compilation de {} :\n{}{}", source.display(), String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
    exe
}

/// Lance un programme, qui doit réussir. Il écrit directement, pour qu'on sache où
/// il s'est arrêté s'il se bloque.
fn passes(mut c: Command) {
    if cfg!(windows) {
        // Les dossiers parents : la DLL du Windows App Runtime est dans celui du profil.
        let (path, lib) = (std::env::var_os("PATH").unwrap_or_default(), library_dir());
        let dirs = lib.ancestors().take(5).map(Path::to_path_buf).chain(std::env::split_paths(&path));
        c.env("PATH", std::env::join_paths(dirs).unwrap());
    }
    let mut child = c.spawn().unwrap_or_else(|e| panic!("{c:?} : {e}"));
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "{c:?} : {status}");
            return;
        }
        if start.elapsed() > Duration::from_secs(120) {
            child.kill().unwrap();
            panic!("{c:?} : bloqué");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

const C: &str = "tests/c/conformite.c";
const CPP: &str = "../../bindings/cpp/tests/conformite.cpp";

fn conforms(source: &str, args: &[&str]) {
    let source = Path::new(CRATE).join(source);
    let cpp = source.extension().is_some_and(|e| e == "cpp");
    if args.is_empty() {
        return passes(Command::new(compile(&source, cpp)));
    }
    if std::env::var_os("NATIVEUI_CONFORMANCE").is_none() {
        println!("NATIVEUI_CONFORMANCE=1 pour lancer ce test (écran nécessaire)");
        return;
    }
    // Son propre dossier : les tests tournent en même temps.
    let copy = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(if cpp { "conformite_native.cpp" } else { "conformite_native.c" });
    std::fs::copy(source, &copy).unwrap();
    let mut c = Command::new(compile(&copy, cpp));
    c.args(args);
    passes(c);
}

/// Les scénarios de docs/ffi/conformite.md, sans affichage.
#[test]
fn scenarios_en_c() {
    conforms(C, &[]);
}

#[test]
fn scenarios_en_cpp() {
    conforms(CPP, &[]);
}

/// Les mêmes avec l'interface du système. Sur demande : il faut un écran.
#[test]
fn natifs_en_c() {
    conforms(C, &["natif"]);
}

#[test]
fn natifs_en_cpp() {
    conforms(CPP, &["natif"]);
}

/// Python 3.9 ou plus récent (`PYTHON` pour en choisir un), par ses sources ; le paquet est essayé par `tools/empaqueter_python.py`.
fn python(native: bool) {
    if native && std::env::var_os("NATIVEUI_CONFORMANCE").is_none() {
        println!("NATIVEUI_CONFORMANCE=1 pour lancer ce test (écran nécessaire)");
        return;
    }
    let program = std::env::var_os("PYTHON").unwrap_or_else(|| if cfg!(windows) { "python".into() } else { "python3".into() });
    let sources = Path::new(CRATE).join("../../bindings/python");
    let library = library_dir().join(format!("{}nativeui_c{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX));
    let mut c = Command::new(program);
    c.args(["-B", "-X", "dev"]).arg(sources.join("tests/conformite.py")).args(native.then_some("natif"));
    c.env("PYTHONPATH", sources.join("src")).env("NATIVEUI_LIBRARY", library).env("PYTHONUTF8", "1");
    passes(c);
}

#[test]
fn scenarios_en_python() {
    python(false);
}

#[test]
fn natifs_en_python() {
    python(true);
}

/// Les exemples compilent sans avertissement.
#[test]
fn exemples() {
    for (dir, ext) in [("c", "c"), ("cpp", "cpp")] {
        let dir = Path::new(CRATE).join("../../examples").join(dir);
        let mut sources: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == ext)).collect();
        sources.sort();
        assert!(!sources.is_empty());
        for s in sources {
            compile(&s, ext == "cpp");
        }
    }
}
