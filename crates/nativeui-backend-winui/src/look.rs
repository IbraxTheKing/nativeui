//! Apparence commune ([`nativeui_platform::Look`]) sous WinUI : police des
//! icônes embarquées à la place de Segoe Fluent Icons, polices de
//! l'application chargées par leur fichier.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use nativeui_platform::{IconSet, StandardIcon, ICON_FONT, ICON_FONT_FAMILY};

/// Caractère à afficher dans un `FontIcon` pour `icon`.
pub(crate) fn glyph(icon: StandardIcon) -> char {
    if nativeui_platform::icon_set() == IconSet::Bundled {
        icon.bundled_glyph()
    } else {
        icon.segoe_fluent_glyph()
    }
}

/// Source XAML d'un fichier de police : `ms-appx:///` pour un fichier placé
/// sous le dossier de l'exécutable (cas des applications livrées avec leurs
/// polices), chemin absolu sinon.
fn source(file: &Path, family: &str) -> String {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf));
    let uri = match exe_dir.as_deref().and_then(|d| file.strip_prefix(d).ok()) {
        Some(rel) => format!("ms-appx:///{}", rel.to_string_lossy().replace('\\', "/")),
        None => format!("file:///{}", file.to_string_lossy().replace('\\', "/")),
    };
    format!("{uri}#{family}")
}

/// Fichier de la police des icônes : à côté de l'exécutable si possible,
/// sinon dans le dossier temporaire.
fn icon_font_file() -> Option<PathBuf> {
    static FILE: OnceLock<Option<PathBuf>> = OnceLock::new();
    FILE.get_or_init(|| {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(Path::to_path_buf));
        let candidates = exe_dir
            .into_iter()
            .chain([std::env::temp_dir().join("nativeui")]);
        for dir in candidates {
            let path = dir.join("nativeui-icons.ttf");
            if std::fs::read(&path).ok().as_deref() == Some(ICON_FONT) {
                return Some(path);
            }
            if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, ICON_FONT).is_ok() {
                return Some(path);
            }
        }
        None
    })
    .clone()
}

/// Familles de l'application, chacune avec sa source XAML.
fn app_fonts() -> &'static [(String, String)] {
    static FONTS: OnceLock<Vec<(String, String)>> = OnceLock::new();
    FONTS.get_or_init(|| {
        nativeui_platform::app_fonts()
            .into_iter()
            .map(|(f, p)| (f.clone(), source(&p, &f)))
            .collect()
    })
}

/// Liste `FontFamily` pour une famille nommée : le fichier de l'application
/// s'il en fournit une, puis `fallback`.
pub(crate) fn family(name: &str, fallback: &str) -> String {
    match app_fonts()
        .iter()
        .find(|(f, _)| f.eq_ignore_ascii_case(name))
    {
        Some((_, src)) => format!("{src}, {name}, {fallback}"),
        None => format!("{name}, {fallback}"),
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

/// Dictionnaire de ressources qui remplace les polices des thèmes WinUI
/// (`SymbolThemeFontFamily` des `FontIcon`, `ContentControlThemeFontFamily`
/// des contrôles) ; `None` si l'application garde l'apparence du système.
pub(crate) fn dictionary() -> Option<String> {
    let look = nativeui_platform::look();
    let mut entries = String::new();
    if look.icon_set == IconSet::Bundled {
        if let Some(file) = icon_font_file() {
            let fam = format!(
                "{}, Segoe Fluent Icons, Segoe MDL2 Assets",
                source(&file, ICON_FONT_FAMILY)
            );
            entries.push_str(&format!(
                r#"<FontFamily x:Key="SymbolThemeFontFamily">{}</FontFamily>"#,
                escape(&fam)
            ));
        }
    }
    if let Some((name, size)) = &look.ui_font {
        let fam = family(name, "Segoe UI Variable Text, Segoe UI");
        entries.push_str(&format!(
            r#"<FontFamily x:Key="ContentControlThemeFontFamily">{}</FontFamily>"#,
            escape(&fam)
        ));
        // Points -> pixels effectifs (96 ppp).
        let px = (*size as f64 * 96.0 / 72.0).round();
        entries.push_str(&format!(
            r#"<x:Double x:Key="ControlContentThemeFontSize">{px}</x:Double>"#
        ));
    }
    if entries.is_empty() {
        return None;
    }
    Some(format!(
        r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">{entries}</ResourceDictionary>"#
    ))
}
