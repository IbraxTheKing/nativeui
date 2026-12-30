//! Thèmes : une feuille `.nuis` qui porte un nom, à partager telle quelle.
//!
//! ```text
//! @theme { name: "Nuit bleue"; author: "Ada"; version: "1.0"; scheme: dark; accent: #7aa2f7; }
//!
//! $panneau: #1a1b26;
//! Canvas { --chart-1: #7aa2f7; --chart-2: #ff9e64; }
//! ```
//!
//! Un thème est du texte lu à l'exécution : il règle des variables et des
//! propriétés, il n'exécute rien. Il passe après toutes les feuilles de
//! l'application, quel que soit l'ordre de chargement. Guide :
//! `docs/guides/themes.md`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use nativeui_core::{Property, Signal, StyleError, StyleSheet, ThemeInfo, THEME_LAYER};
use nativeui_platform::ColorScheme;

use crate::widget::ctx;

/// Intervalle de vérification du fichier d'un thème.
const WATCH_MS: u64 = 400;

/// Thème prêt à être appliqué.
#[derive(Clone, Debug)]
pub struct Theme {
    info: ThemeInfo,
    sheet: StyleSheet,
}

impl Theme {
    /// Lit un thème embarqué : `Theme::parse(include_str!("nuit.nuis"))`.
    pub fn parse(text: &str) -> Result<Theme, StyleError> {
        Self::from_sheet(StyleSheet::parse(text)?)
    }

    /// Lit un fichier. Une fois appliqué, le thème suit ses modifications.
    pub fn load(path: impl Into<PathBuf>) -> Result<Theme, StyleError> {
        Self::from_sheet(StyleSheet::load(path)?)
    }

    fn from_sheet(sheet: StyleSheet) -> Result<Theme, StyleError> {
        let info = sheet.theme().cloned().ok_or_else(|| StyleError {
            file: sheet.file().map(Into::into),
            line: 1,
            col: 1,
            message: "bloc @theme { name: \"…\"; } manquant : c'est une feuille de style, pas un thème".into(),
        })?;
        Ok(Theme { info, sheet })
    }

    /// Les thèmes d'un dossier (fichiers `.nuis`), par nom. Un fichier illisible
    /// donne une erreur sans empêcher les autres ; un dossier absent, une liste
    /// vide.
    pub fn list(dir: impl AsRef<Path>) -> (Vec<Theme>, Vec<StyleError>) {
        let (mut themes, mut errors) = (Vec::new(), Vec::new());
        let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
        for path in files.filter(|p| p.extension().is_some_and(|e| e == "nuis")) {
            match Theme::load(path) {
                Ok(t) => themes.push(t),
                Err(e) => errors.push(e),
            }
        }
        themes.sort_by(|a, b| (&a.info.name, a.sheet.file()).cmp(&(&b.info.name, b.sheet.file())));
        (themes, errors)
    }

    /// Nom, auteur, version, schéma et accent.
    pub fn info(&self) -> &ThemeInfo {
        &self.info
    }

    /// Remplace le thème en cours. Le schéma et l'accent du thème, s'il en
    /// donne, deviennent ceux de l'application.
    pub fn apply(&self) {
        let c = ctx();
        let old = current().get();
        let gave = |f: fn(&ThemeInfo) -> bool| old.as_ref().is_some_and(f);
        // Ce que l'ancien thème imposait et que celui-ci ne dit pas.
        if let Some(s) = self.info.scheme.or(gave(|i| i.scheme.is_some()).then_some(ColorScheme::System)) {
            c.set_color_scheme(s);
        }
        if self.info.accent.is_some() || gave(|i| i.accent.is_some()) {
            c.set_accent_color(self.info.accent);
        }
        match self.sheet.file() {
            Some(f) if f.exists() => {
                if c.watch_style_sheet(THEME_LAYER, f, WATCH_MS).is_err() {
                    // Fichier abîmé depuis sa lecture : la version lue reste bonne.
                    c.set_style_sheet(THEME_LAYER, self.sheet.clone());
                }
            }
            _ => c.set_style_sheet(THEME_LAYER, self.sheet.clone()),
        }
        current().set(Some(self.info.clone()));
    }
}

/// Retire le thème : retour à l'apparence de l'application. Le schéma et
/// l'accent qu'il imposait redeviennent ceux du système.
pub fn reset() {
    let Some(old) = current().get() else { return };
    let c = ctx();
    if old.scheme.is_some() {
        c.set_color_scheme(ColorScheme::System);
    }
    if old.accent.is_some() {
        c.set_accent_color(None);
    }
    c.remove_style_sheet(THEME_LAYER);
    current().set(None);
}

thread_local! {
    static CURRENT: Property<Option<ThemeInfo>> = Property::new(None);
    static STYLE_CHANGED: RefCell<Option<Signal<()>>> = const { RefCell::new(None) };
}

/// Le thème en cours, à relier à un menu.
pub fn current() -> Property<Option<ThemeInfo>> {
    CURRENT.with(Clone::clone)
}

/// Émis après chaque recalcul global des styles : thème appliqué ou retiré,
/// feuille chargée ou rechargée, passage du clair au sombre. Le moment de
/// relire `style_color` et `style_number` dans une vue dessinée.
pub fn style_changed() -> Signal<()> {
    STYLE_CHANGED.with(|s| {
        s.borrow_mut()
            .get_or_insert_with(|| {
                let sig: Signal<()> = Signal::new();
                let emit = sig.clone();
                ctx().on_style_changed(Rc::new(move || emit.emit(&())));
                sig
            })
            .clone()
    })
}
