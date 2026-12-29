//! Apparence commune à tous les OS (facultative).
//!
//! Par défaut, chaque backend utilise les icônes et la police de son système.
//! Une application qui veut la même apparence partout (un IDE, par exemple)
//! choisit ici, **avant** `Application::new`, le jeu d'icônes embarqué et ses
//! propres polices. Les contrôles restent ceux de l'OS : seuls leurs
//! glyphes et leur police changent.

use std::path::PathBuf;
use std::sync::Mutex;

/// Jeu d'icônes utilisé pour les [`StandardIcon`](crate::StandardIcon).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum IconSet {
    /// Icônes du système : Adwaita, Segoe Fluent Icons, SF Symbols.
    #[default]
    System,
    /// Icônes embarquées dans NativeUI (Phosphor), identiques sur tous les OS.
    Bundled,
}

/// Choix d'apparence commune.
#[derive(Clone, Debug, Default)]
pub struct Look {
    /// Origine des icônes.
    pub icon_set: IconSet,
    /// Fichiers de police (TTF/OTF) chargés pour l'application seule.
    pub font_files: Vec<PathBuf>,
    /// Police de l'interface (famille, taille en points) ; `None` = police du système.
    pub ui_font: Option<(String, f32)>,
    /// Police à chasse fixe du code en ligne et des blocs de code
    /// (famille) ; `None` = police à chasse fixe du système.
    pub mono_font: Option<String>,
}

static LOOK: Mutex<Option<Look>> = Mutex::new(None);

/// Fixe l'apparence commune. À appeler avant la création du backend.
pub fn set_look(look: Look) {
    *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = Some(look);
}

/// Apparence commune en vigueur.
pub fn look() -> Look {
    LOOK.lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

/// Jeu d'icônes en vigueur.
pub fn icon_set() -> IconSet {
    LOOK.lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|l| l.icon_set)
        .unwrap_or_default()
}

/// Polices de l'application avec leur nom de famille : `(famille, fichier)`.
/// Les backends qui chargent une police par son fichier (WinUI) s'en servent
/// pour retrouver le fichier d'une famille nommée dans un style.
pub fn app_fonts() -> Vec<(String, PathBuf)> {
    look()
        .font_files
        .into_iter()
        .filter_map(|p| {
            let bytes = std::fs::read(&p).ok()?;
            Some((font_family_name(&bytes)?, p))
        })
        .collect()
}

/// Nom de famille d'une police TrueType/OpenType (table `name`, typographique
/// en priorité, sinon famille simple ; anglais de préférence).
pub fn font_family_name(data: &[u8]) -> Option<String> {
    let u16_at = |o: usize| {
        data.get(o..o + 2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]) as usize)
    };
    let u32_at = |o: usize| {
        data.get(o..o + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let tables = u16_at(4)?;
    let name = (0..tables)
        .map(|i| 12 + i * 16)
        .find(|&r| data.get(r..r + 4) == Some(b"name"))?;
    let base = u32_at(name + 8)?;
    let count = u16_at(base + 2)?;
    let strings = base + u16_at(base + 4)?;
    let mut best: Option<(u8, String)> = None;
    for i in 0..count {
        let r = base + 6 + i * 12;
        let (platform, lang, id, len, off) = (
            u16_at(r)?,
            u16_at(r + 4)?,
            u16_at(r + 6)?,
            u16_at(r + 8)?,
            u16_at(r + 10)?,
        );
        if id != 16 && id != 1 {
            continue;
        }
        let raw = data.get(strings + off..strings + off + len)?;
        let text = match platform {
            0 | 3 => String::from_utf16_lossy(
                &raw.chunks_exact(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect::<Vec<_>>(),
            ),
            1 => raw.iter().map(|&b| b as char).collect(),
            _ => continue,
        };
        let rank = u8::from(id == 16) * 2 + u8::from(platform != 3 || lang == 0x409);
        if best.as_ref().is_none_or(|(r, _)| rank > *r) {
            best = Some((rank, text));
        }
    }
    best.map(|(_, t)| t)
}

#[cfg(test)]
mod tests {
    #[test]
    fn bundled_shapes_parse() {
        use crate::{PathSeg, StandardIcon};
        for icon in StandardIcon::ALL {
            let segs = icon.bundled_shape().segs;
            let expected = icon
                .bundled_path()
                .chars()
                .filter(|c| c.is_ascii_alphabetic())
                .count();
            assert_eq!(segs.len(), expected, "{icon:?}");
            assert!(matches!(segs[0], PathSeg::MoveTo(_)));
        }
        let play = StandardIcon::Play.bundled_shape().segs;
        assert!(
            matches!(play[0], PathSeg::MoveTo(p) if (p.x - 232.4).abs() < 0.01 && (p.y - 114.49).abs() < 0.01)
        );
    }

    #[test]
    fn icon_font_family() {
        assert_eq!(
            super::font_family_name(crate::ICON_FONT).as_deref(),
            Some(crate::ICON_FONT_FAMILY)
        );
    }
}
