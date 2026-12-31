//! Une vue `.nuiv` dans le simulateur d'iPhone, sans compiler l'application :
//! ses contrôles répondent, et la page suit le fichier à chaque
//! enregistrement. Son code, lui, ne tourne pas : pour l'application entière,
//! la feature `devtools` de `nativeui`.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use nativeui_core::{Context, StyleSheet};
use nativeui_devtools::simulator::{Options, Simulator};
use nativeui_platform::{Backend, Mutation, Prop, WidgetId, WidgetKind};

use crate::preview::{build, parse};
use crate::project::Project;
use crate::registry::Registry;

/// Entre deux regards aux fichiers.
const WATCH: u64 = 400;

struct Shown {
    context: Context,
    window: WidgetId,
    root: Option<WidgetId>,
    file: PathBuf,
    registry: Registry,
    styles: Vec<PathBuf>,
    seen: Vec<Option<SystemTime>>,
}

impl Shown {
    fn times(&self) -> Vec<Option<SystemTime>> {
        std::iter::once(&self.file).chain(&self.styles).map(|f| f.metadata().and_then(|m| m.modified()).ok()).collect()
    }

    /// Montre le fichier tel qu'il est. Une vue illisible (l'enregistrement en
    /// cours, une faute) laisse la précédente à l'écran.
    fn load(&mut self) -> Result<(), String> {
        self.seen = self.times();
        let text = std::fs::read_to_string(&self.file).map_err(|e| format!("{} : {e}", self.file.display()))?;
        let view = parse(&text).map_err(|e| format!("{} : {e}", self.file.display()))?.root.ok_or("vue vide")?;
        for (i, s) in self.styles.iter().enumerate() {
            let read = std::fs::read_to_string(s).map_err(|e| e.to_string()).and_then(|t| StyleSheet::parse(&t).map_err(|e| e.to_string()));
            match read {
                Ok(sheet) => self.context.set_style_sheet(&format!("app {i}"), sheet),
                Err(e) => eprintln!("{} : {e}", s.display()),
            }
        }
        if let Some(old) = self.root.take() {
            self.context.destroy(old);
        }
        let title = if view.name == "Window" { view.attr("title") } else { None };
        self.context.set(self.window, Prop::Title(title.unwrap_or_default().into()));
        if let Some(b) = build::build(&view, &self.registry, &self.context) {
            self.context.append(self.window, b.root);
            self.root = Some(b.root);
        }
        Ok(())
    }
}

/// Montre la vue jusqu'à l'arrêt du programme.
pub fn run(file: &Path, styles: Vec<PathBuf>, project: Option<Project>, options: Options) -> Result<(), String> {
    let simulator = Simulator::start(options).map_err(|e| e.to_string())?;
    let context = Context::install(simulator.clone());
    let window = context.create(WidgetKind::Window);
    let registry = project.map_or_else(Registry::builtin, |p| p.registry);
    let mut shown = Shown { context, window, root: None, file: file.into(), registry, styles, seen: Vec::new() };
    shown.load()?;
    let backend: Rc<dyn Backend> = simulator.clone();
    backend.apply(Mutation::Present { window });
    backend.start_timer(
        WATCH,
        Box::new(move || {
            if shown.times() != shown.seen {
                if let Err(e) = shown.load() {
                    eprintln!("{e}");
                }
            }
            true
        }),
    );
    simulator.run();
    Ok(())
}
