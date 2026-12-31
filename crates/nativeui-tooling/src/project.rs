//! Projets NativeUI, d'après Cargo : applications, vues, styles et modules.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

use crate::registry::Registry;

/// Dépôt des sources de NativeUI, où un nouveau projet le prend par défaut.
pub const REPOSITORY: &str = "https://github.com/IbraxTheKing/nativeui";

/// Crates de NativeUI qui ne sont pas des modules.
const FRAMEWORK: &[&str] = &["nativeui", "nativeui-core", "nativeui-platform", "nativeui-editor", "nativeui-conformance", "nativeui-tooling", "nativeui-mobile", "nativeui-devtools"];

/// Crate du projet qui se sert de NativeUI.
#[derive(Clone, Debug)]
pub struct Application {
    /// Nom.
    pub name: String,
    /// Son `Cargo.toml`.
    pub manifest: PathBuf,
    /// Programmes à lancer (`cargo run --bin …`).
    pub binaries: Vec<String>,
    /// Vues `.nuiv`.
    pub views: Vec<PathBuf>,
    /// Styles `.nuis`.
    pub styles: Vec<PathBuf>,
}

/// Module NativeUI dont dépend le projet.
#[derive(Clone, Debug)]
pub struct Module {
    /// Nom de la crate.
    pub name: String,
    /// Version choisie par Cargo.
    pub version: String,
    /// Dossier de ses sources.
    pub root: PathBuf,
    /// Composants qu'il ajoute aux vues.
    pub components: Vec<String>,
    /// Pourquoi ses composants n'ont pas pu être lus.
    pub error: Option<String>,
}

/// Projet : l'espace de travail Cargo d'un dossier.
#[derive(Clone, Debug)]
pub struct Project {
    /// Racine de l'espace de travail.
    pub root: PathBuf,
    /// Version de NativeUI, si elle est connue.
    pub nativeui: Option<String>,
    /// Fonctions de la crate `nativeui` du projet (`devtools`…) : ce qu'un
    /// éditeur peut demander avec `cargo run --features nativeui/devtools`.
    pub features: Vec<String>,
    /// Applications et bibliothèques qui se servent de NativeUI.
    pub applications: Vec<Application>,
    /// Modules, directs ou non.
    pub modules: Vec<Module>,
    /// Composants de NativeUI, des modules et du projet.
    pub registry: Registry,
    /// Pourquoi les dépendances n'ont pas pu être lues : les modules manquent.
    pub warning: Option<String>,
}

impl Project {
    /// Lit le projet du dossier `dir`. `None` s'il n'y a pas de `Cargo.toml`
    /// ou si rien n'y dépend de NativeUI.
    pub fn open(dir: &Path) -> Result<Option<Project>, String> {
        if !dir.ancestors().any(|d| d.join("Cargo.toml").is_file()) {
            return Ok(None);
        }
        // Sans réseau d'abord : tout est là dès la première compilation.
        let mut warning = None;
        let full = cargo_metadata(dir, &["--offline"]).or_else(|_| cargo_metadata(dir, &[]));
        let meta = match full {
            Ok(m) => m,
            Err(e) => {
                warning = Some(e);
                cargo_metadata(dir, &["--no-deps"])?
            }
        };
        Ok(Self::from_metadata(&meta, warning))
    }

    /// Lit la réponse de `cargo metadata`.
    pub fn from_metadata(meta: &Value, warning: Option<String>) -> Option<Project> {
        let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        let empty = Vec::new();
        let packages = meta["packages"].as_array().unwrap_or(&empty);
        let members: Vec<&str> = meta["workspace_members"].as_array().unwrap_or(&empty).iter().filter_map(Value::as_str).collect();
        let is_member = |p: &Value| members.contains(&p["id"].as_str().unwrap_or_default());
        let uses_nativeui = |p: &Value| p["dependencies"].as_array().unwrap_or(&empty).iter().any(|d| text(d, "name") == "nativeui");
        let target = PathBuf::from(text(meta, "target_directory"));

        let mut registry = Registry::builtin();
        let (mut applications, mut modules) = (Vec::new(), Vec::new());
        for p in packages {
            let (name, manifest) = (text(p, "name"), PathBuf::from(text(p, "manifest_path")));
            let root = manifest.parent().unwrap_or(Path::new("")).to_path_buf();
            if FRAMEWORK.contains(&name.as_str()) || name.starts_with("nativeui-backend-") {
                continue;
            }
            let declared = p["metadata"]["nativeui"]["components"].as_str();
            let member = is_member(p);
            if member && uses_nativeui(p) {
                let binaries = p["targets"]
                    .as_array()
                    .unwrap_or(&empty)
                    .iter()
                    .filter(|t| t["kind"].as_array().is_some_and(|k| k.iter().any(|k| k == "bin")))
                    .map(|t| text(t, "name"))
                    .collect();
                let mut files = Vec::new();
                find(&root, &target, 0, &mut files);
                files.sort();
                let with = |ext: &str| files.iter().filter(|f| f.extension() == Some(OsStr::new(ext))).cloned().collect();
                applications.push(Application { name: name.clone(), manifest: manifest.clone(), binaries, views: with("nuiv"), styles: with("nuis") });
            }
            if declared.is_none() && (member || !uses_nativeui(p)) {
                continue;
            }
            let before = registry.components.len();
            let error = declared.and_then(|file| {
                let path = root.join(file);
                let text = std::fs::read_to_string(&path).map_err(|e| format!("{} : {e}", path.display()));
                text.and_then(|t| registry.add_module(&name, &t)).err()
            });
            let components = registry.components[before..].iter().map(|c| c.name.clone()).collect();
            modules.push(Module { name, version: text(p, "version"), root, components, error });
        }
        if applications.is_empty() {
            return None;
        }
        let framework = packages.iter().find(|p| p["name"] == "nativeui");
        let nativeui = framework.map(|p| text(p, "version"));
        let features = framework.and_then(|p| p["features"].as_object()).map(|f| f.keys().cloned().collect()).unwrap_or_default();
        Some(Project { root: text(meta, "workspace_root").into(), nativeui, features, applications, modules, registry, warning })
    }

    /// Le projet en JSON, sans le registre.
    pub fn to_json(&self) -> Value {
        json!({
            "root": self.root,
            "nativeui": self.nativeui,
            "features": self.features,
            "applications": self.applications.iter().map(|a| json!({
                "name": a.name, "manifest": a.manifest, "binaries": a.binaries, "views": a.views, "styles": a.styles,
            })).collect::<Vec<_>>(),
            "modules": self.modules.iter().map(|m| json!({
                "name": m.name, "version": m.version, "root": m.root, "components": m.components, "error": m.error,
            })).collect::<Vec<_>>(),
            "warning": self.warning,
        })
    }
}

/// Cargo : `CARGO`, le `PATH`, puis les dossiers où il s'installe. Un éditeur
/// lancé depuis le bureau n'a souvent pas le `PATH` du terminal.
fn cargo_program() -> PathBuf {
    if let Some(cargo) = std::env::var_os("CARGO") {
        return cargo.into();
    }
    let exe = format!("cargo{}", std::env::consts::EXE_SUFFIX);
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|h| Path::new(&h).join(".cargo"));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let known = std::env::var_os("CARGO_HOME").map(PathBuf::from).or(home).map(|d| d.join("bin"));
    let known = known.into_iter().chain(["/opt/homebrew/bin".into(), "/usr/local/bin".into()]);
    std::env::split_paths(&path).chain(known).map(|d| d.join(&exe)).find(|p| p.is_file()).unwrap_or_else(|| exe.into())
}

fn cargo_metadata(dir: &Path, extra: &[&str]) -> Result<Value, String> {
    let mut command = Command::new(cargo_program());
    #[cfg(windows)]
    {
        // Pas de console qui apparaît quand un éditeur lance les outils.
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let out = command
        .args(["metadata", "--format-version", "1"])
        .args(extra)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cargo ne se lance pas : {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("cargo metadata : {}", err.trim().trim_start_matches("error: ")));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata : {e}"))
}

/// Vues et styles d'un dossier, sans les sorties de compilation, les
/// dossiers cachés ni les autres crates.
fn find(dir: &Path, target: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 12 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            let name = e.file_name();
            let skipped = path == target || name == "target" || name == "node_modules" || name.to_string_lossy().starts_with('.');
            if !skipped && !path.join("Cargo.toml").is_file() {
                find(&path, target, depth + 1, out);
            }
        } else if kind.is_file() && path.extension().is_some_and(|x| x == "nuiv" || x == "nuis") {
            out.push(path);
        }
    }
}

// ── Nouveau projet ──────────────────────────────────────────────────────

/// D'où vient NativeUI dans un nouveau projet.
#[derive(Clone, Debug, PartialEq)]
pub enum Dependency {
    /// Dépôt git ; `None` : [`REPOSITORY`], branche principale.
    Git {
        /// Adresse.
        url: Option<String>,
        /// Étiquette.
        tag: Option<String>,
    },
    /// Version publiée sur crates.io.
    Version(String),
    /// Dossier de la crate `nativeui` sur ce poste.
    Path(PathBuf),
}

impl Default for Dependency {
    fn default() -> Self {
        Dependency::Git { url: None, tag: None }
    }
}

impl Dependency {
    fn toml(&self) -> String {
        let quoted = |s: &str| format!("'{s}'");
        match self {
            Dependency::Git { url, tag } => {
                let tag = tag.as_ref().map(|t| format!(", tag = {}", quoted(t))).unwrap_or_default();
                format!("{{ git = {}{tag} }}", quoted(url.as_deref().unwrap_or(REPOSITORY)))
            }
            Dependency::Version(v) => quoted(v),
            Dependency::Path(p) => format!("{{ path = {} }}", quoted(&p.display().to_string())),
        }
    }
}

/// Fichiers d'un nouveau projet : chemin relatif, contenu.
pub fn new_project_files(name: &str, dependency: &Dependency) -> Result<Vec<(&'static str, String)>, String> {
    let valid = name.starts_with(|c: char| c.is_ascii_lowercase()) && name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_');
    if !valid {
        return Err(format!("« {name} » : un nom de projet commence par une lettre et ne contient que des minuscules sans accent, des chiffres, « - » et « _ »"));
    }
    if ["nativeui", "test", "core", "std", "alloc", "proc-macro"].contains(&name) || name.starts_with("nativeui-") {
        return Err(format!("« {name} » est un nom réservé"));
    }
    if dependency.toml().matches('\'').count() % 2 != 0 || dependency.toml().contains('\n') {
        return Err("la source de NativeUI contient une apostrophe ou un retour à la ligne".into());
    }
    let mut title: String = name.replace(['-', '_'], " ");
    title[..1].make_ascii_uppercase();
    let fill = |t: &str| t.replace("{{name}}", name).replace("{{title}}", &title).replace("{{nativeui}}", &dependency.toml());
    Ok(vec![
        ("Cargo.toml", fill(include_str!("../modele/Cargo.toml.txt"))),
        (".gitignore", "/target\n".into()),
        ("src/main.rs", fill(include_str!("../modele/main.rs.txt"))),
        ("ui/main_window.nuiv", fill(include_str!("../modele/main_window.nuiv"))),
        ("ui/app.nuis", fill(include_str!("../modele/app.nuis"))),
    ])
}

/// Écrit un nouveau projet dans `dir`, dont le nom devient celui du projet.
/// Un dossier qui contient déjà quelque chose est refusé.
pub fn create(dir: &Path, dependency: &Dependency) -> Result<Vec<PathBuf>, String> {
    let name = dir.file_name().and_then(OsStr::to_str).ok_or("nom de dossier attendu")?;
    let files = new_project_files(name, dependency)?;
    let fail = |p: &Path, e: std::io::Error| format!("{} : {e}", p.display());
    if dir.exists() && std::fs::read_dir(dir).map_err(|e| fail(dir, e))?.next().is_some() {
        return Err(format!("{} n'est pas vide", dir.display()));
    }
    let mut written = Vec::new();
    for (path, text) in files {
        let path = dir.join(path);
        let parent = path.parent().expect("dans le projet");
        std::fs::create_dir_all(parent).map_err(|e| fail(parent, e))?;
        std::fs::write(&path, text).map_err(|e| fail(&path, e))?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{check_style, check_view};
    use crate::document::Document;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nativeui-tooling-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_new_project_is_correct_and_never_overwrites() {
        let dir = scratch("nouveau").join("mon-appli");
        let files = create(&dir, &Dependency::default()).unwrap();
        assert_eq!(files.len(), 5);
        let read = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap();
        assert!(read("Cargo.toml").contains(REPOSITORY) && !read("Cargo.toml").contains("{{"));
        assert_eq!(check_view(&Document::parse(&read("ui/main_window.nuiv")), &Registry::builtin()), []);
        assert_eq!(check_style(&read("ui/app.nuis")), []);
        assert!(read("ui/main_window.nuiv").contains("Mon appli"));
        assert!(create(&dir, &Dependency::default()).unwrap_err().contains("vide"));
        for bad in ["Majuscule", "é", "a b", "1a", "", "nativeui", "../x"] {
            assert!(new_project_files(bad, &Dependency::default()).is_err(), "{bad}");
        }
        assert!(new_project_files("a", &Dependency::Version("1' }\n[x]".into())).is_err());
    }

    #[test]
    fn modules_and_views_come_from_cargo() {
        let dir = scratch("projet");
        for d in ["app/ui/old", "app/target", "charts"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for f in ["app/ui/main.nuiv", "app/ui/app.nuis", "app/ui/old/b.nuiv", "app/target/no.nuiv"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        std::fs::write(dir.join("charts/c.json"), r#"{"formatVersion": 1, "components": [{"name": "Chart"}]}"#).unwrap();
        let package = |name: &str, deps: &[&str], metadata: Value| {
            json!({"id": name, "name": name, "version": "1.2.0", "manifest_path": dir.join(name).join("Cargo.toml"), "metadata": metadata,
                "dependencies": deps.iter().map(|d| json!({"name": d})).collect::<Vec<_>>(), "targets": [{"kind": ["bin"], "name": name}]})
        };
        let meta = |packages: Vec<Value>| json!({"packages": packages, "workspace_members": ["app"], "workspace_root": dir, "target_directory": dir.join("target")});
        let p = Project::from_metadata(
            &meta(vec![
                package("app", &["nativeui", "charts"], Value::Null),
                package("charts", &["nativeui"], json!({"nativeui": {"components": "c.json"}})),
                package("broken", &["nativeui"], json!({"nativeui": {"components": "absent.json"}})),
                package("nativeui", &["nativeui-core"], Value::Null),
                package("serde", &[], Value::Null),
            ]),
            None,
        )
        .unwrap();
        assert_eq!(p.applications.len(), 1);
        assert_eq!((p.applications[0].views.len(), p.applications[0].styles.len()), (2, 1));
        assert_eq!(p.nativeui.as_deref(), Some("1.2.0"));
        let found: Vec<_> = p.modules.iter().map(|m| (m.name.as_str(), m.components.len(), m.error.is_some())).collect();
        assert_eq!(found, [("charts", 1, false), ("broken", 0, true)]);
        assert_eq!(p.registry.get("Chart").unwrap().module, "charts");
        assert!(Project::from_metadata(&meta(vec![package("app", &["serde"], Value::Null)]), None).is_none());
    }
}
