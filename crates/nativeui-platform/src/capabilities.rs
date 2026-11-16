//! Ce que le backend sait faire sur la machine courante.

use crate::{NativeMaterial, SidebarCollapse};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform {
    Linux,
    Windows,
    MacOS,
    /// Backend sans affichage (tests unitaires de la couche métier).
    Headless,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct OsVersion {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
}

impl OsVersion {
    pub const fn new(major: u32, minor: u32, build: u32) -> Self {
        Self { major, minor, build }
    }
}

#[derive(Clone, Debug)]
pub struct Capabilities {
    pub platform: Platform,
    pub os_version: OsVersion,
    /// Toolkit natif utilisé (« GTK 4.14 / libadwaita 1.5 », « WinUI 3 »…).
    pub toolkit: String,
    /// Matériaux applicables à une **fenêtre**.
    pub window_materials: Vec<NativeMaterial>,
    /// Matériaux applicables à une **surface** (carte, barre latérale…).
    pub surface_materials: Vec<NativeMaterial>,
    /// Convention de repli de la barre latérale.
    pub sidebar_collapse: SidebarCollapse,
}

impl Capabilities {
    pub fn supports_window(&self, m: NativeMaterial) -> bool {
        self.window_materials.contains(&m)
    }
    pub fn supports_surface(&self, m: NativeMaterial) -> bool {
        self.surface_materials.contains(&m)
    }
}
