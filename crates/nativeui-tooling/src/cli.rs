//! Le programme `nativeui-tools` : les outils de NativeUI pour un éditeur, un
//! script ou une CI. Les réponses sont en JSON, sauf celles de `check`.
//!
//! Un éditeur qui livre les outils avec lui peut en faire son propre
//! exécutable, dont le `main` appelle [`run`].

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::check::{check_style, check_view, Severity};
use crate::document::Document;
use crate::preview::profile::profiles;
use crate::preview::{Options, Profile, Session};
use crate::project::{create, Dependency, Project};
use crate::registry::Registry;
use crate::server;
use nativeui_devtools::simulator;
use serde_json::json;

const USAGE: &str = "\
nativeui-tools <commande>

  lsp                    serveur de langage, sur l'entrée et la sortie standard
  components [dossier]   composants utilisables, avec ceux des modules du projet
  project [dossier]      applications, vues et modules du projet
  check <fichier>…       vérifie des vues .nuiv et des styles .nuis
  preview <vue> [--profile <profil>] [--dark] [--landscape] [--output <fichier.svg>]
                         dessine une vue comme sur ce système ; sans profil, celui-ci
  simulate <vue> [--device <appareil>] [--port <n>] [--no-open]
                         montre une vue dans le simulateur d'iPhone et suit ses changements
  devices                appareils du simulateur
  inspect <hôte:port/jeton>
                         relie l'entrée et la sortie standard à une application lancée avec NATIVEUI_INSPECT
  profiles               systèmes et appareils que preview connaît
  new <dossier> [--path <crate nativeui> | --version <v> | --git <url>] [--tag <t>]
                         crée un projet NativeUI";

/// Exécute la commande `args` (sans le nom du programme).
pub fn run(args: &[String]) -> ExitCode {
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let dir = || PathBuf::from(rest.first().copied().unwrap_or("."));
    let result = match args.first().map(String::as_str) {
        // L'éditeur ajoute parfois --stdio.
        Some("lsp") => return ExitCode::from(server::run(std::io::stdin(), std::io::stdout().lock()) as u8),
        Some("components") => Project::open(&dir()).map(|p| println!("{}", p.map_or_else(Registry::builtin, |p| p.registry).to_json())),
        Some("project") => Project::open(&dir()).map(|p| println!("{}", p.map_or(json!(null), |p| p.to_json()))),
        Some("check") if !rest.is_empty() => return check(&rest),
        Some("new") if !rest.is_empty() => new(&rest).map(|files| println!("{}", json!({"files": files}))),
        Some("preview") if !rest.is_empty() => preview(&rest),
        Some("profiles") => {
            println!("{}", json!(profiles().iter().map(Profile::to_json).collect::<Vec<_>>()));
            Ok(())
        }
        Some("simulate") if !rest.is_empty() => simulate(&rest),
        Some("devices") => {
            println!("{}", json!(simulator::DEVICES.iter().map(|d| json!({"id": d.id, "name": d.name})).collect::<Vec<_>>()));
            Ok(())
        }
        Some("inspect") if !rest.is_empty() => crate::inspect::run(rest[0], std::io::stdin(), std::io::stdout()),
        Some("--version") => {
            println!("nativeui-tools {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--help" | "-h") => {
            println!("{USAGE}");
            Ok(())
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn new(args: &[&str]) -> Result<Vec<PathBuf>, String> {
    let (mut dependency, mut tag) = (Dependency::default(), None);
    let mut options = args[1..].iter();
    while let Some(o) = options.next() {
        let value = options.next().ok_or_else(|| format!("{o} : valeur attendue"))?.to_string();
        match *o {
            "--path" => dependency = Dependency::Path(std::path::absolute(value).map_err(|e| e.to_string())?),
            "--version" => dependency = Dependency::Version(value),
            "--git" => dependency = Dependency::Git { url: Some(value), tag: None },
            "--tag" => tag = Some(value),
            _ => return Err(format!("option « {o} » inconnue")),
        }
    }
    match (&mut dependency, tag) {
        (Dependency::Git { tag, .. }, given) => *tag = given,
        (_, Some(_)) => return Err("--tag ne va qu'avec un dépôt git".into()),
        _ => {}
    }
    create(&std::path::absolute(args[0]).map_err(|e| e.to_string())?, &dependency)
}

/// Styles de l'application qui contient cette vue.
fn styles_for(p: &Project, view: &Path) -> Vec<PathBuf> {
    // Une crate peut en contenir une autre : la plus proche l'emporte.
    let inside = p.applications.iter().filter(|a| a.manifest.parent().is_some_and(|d| view.starts_with(d)));
    let app = inside.max_by_key(|a| a.manifest.components().count());
    app.into_iter().flat_map(|a| a.styles.clone()).collect()
}

/// L'image va dans `--output` ou sur la sortie standard, les remarques sur la
/// sortie d'erreur.
fn preview(args: &[&str]) -> Result<(), String> {
    let file = Path::new(args[0]);
    let mut options = Options::new(Profile::host());
    let mut output = None;
    let mut rest = args[1..].iter();
    while let Some(o) = rest.next() {
        let mut value = || rest.next().copied().ok_or(format!("{o} : valeur attendue"));
        match *o {
            "--profile" => {
                let id = value()?;
                let all = || profiles().iter().map(|p| p.id).collect::<Vec<_>>().join(", ");
                options.profile = Profile::find(id).ok_or_else(|| format!("profil « {id} » inconnu ; profils : {}", all()))?;
            }
            "--dark" => options.dark = true,
            "--landscape" => options.landscape = true,
            "--output" => output = Some(value()?),
            _ => return Err(format!("option « {o} » inconnue")),
        }
    }
    let view = std::fs::read_to_string(file).map_err(|e| format!("{} : {e}", file.display()))?;
    let file_path = std::path::absolute(file).map_err(|e| e.to_string())?;
    let project = Project::open(file_path.parent().unwrap_or(Path::new(".")))?;
    let styles = project.as_ref().map(|p| styles_for(p, &file_path)).unwrap_or_default();
    let styles: Vec<_> = styles.iter().filter_map(|s| std::fs::read_to_string(s).ok()).collect();
    let registry = project.map_or_else(Registry::builtin, |p| p.registry);
    let frame = Session::default().render(&view, &styles, &registry, &options)?;
    for n in &frame.notes {
        eprintln!("{}: {}", n.path.iter().map(ToString::to_string).collect::<Vec<_>>().join("/"), n.message);
    }
    let svg = frame.scene.to_svg();
    match output {
        Some(o) => std::fs::write(o, svg).map_err(|e| format!("{o} : {e}")),
        None => {
            print!("{svg}");
            Ok(())
        }
    }
}

fn simulate(args: &[&str]) -> Result<(), String> {
    let mut options = simulator::Options::for_device("iphone").ok_or("aucun appareil")?;
    let mut rest = args[1..].iter();
    while let Some(o) = rest.next() {
        let mut value = || rest.next().copied().ok_or(format!("{o} : valeur attendue"));
        match *o {
            "--device" => {
                let id = value()?;
                options.device = simulator::Options::for_device(id).ok_or_else(|| format!("appareil « {id} » inconnu ; voir nativeui-tools devices"))?.device;
            }
            "--port" => options.port = value()?.parse().map_err(|_| "--port : nombre attendu")?,
            "--no-open" => options.open = false,
            _ => return Err(format!("option « {o} » inconnue")),
        }
    }
    let file = std::path::absolute(args[0]).map_err(|e| e.to_string())?;
    let project = Project::open(file.parent().unwrap_or(Path::new(".")))?;
    let styles = project.as_ref().map(|p| styles_for(p, &file)).unwrap_or_default();
    crate::simulate::run(&file, styles, project, options)
}

/// Une ligne par remarque : `fichier:ligne:colonne: erreur: message`.
fn check(files: &[&str]) -> ExitCode {
    let mut errors = 0;
    for file in files {
        let path = Path::new(file);
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                println!("{file}: erreur: {e}");
                errors += 1;
                continue;
            }
        };
        let found = if path.extension().is_some_and(|e| e == "nuis") {
            check_style(&text)
        } else {
            let dir = std::path::absolute(path).ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
            let registry = match Project::open(&dir) {
                Ok(p) => p.map_or_else(Registry::builtin, |p| p.registry),
                Err(e) => {
                    eprintln!("{file} : {e}");
                    Registry::builtin()
                }
            };
            check_view(&Document::parse(&text), &registry)
        };
        for d in found {
            let head = &text[..d.span.start];
            let line = head.matches('\n').count() + 1;
            let column = head[head.rfind('\n').map_or(0, |i| i + 1)..].chars().count() + 1;
            let kind = if d.severity == Severity::Error { "erreur" } else { "avertissement" };
            errors += usize::from(d.severity == Severity::Error);
            println!("{file}:{line}:{column}: {kind}: {}", d.message);
        }
    }
    if errors == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
