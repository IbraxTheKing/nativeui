//! Ce que le backend sait faire sur la machine courante.
//!
//! Voir [`crate::support`] pour les trois catégories de fonctionnalités
//! (Core, Platform, Native) et la règle « aucune dégradation silencieuse ».

use std::collections::BTreeMap;

use crate::{Capability, NativeMaterial, SidebarCollapse, Support, Unsupported, Validation};

/// Système sur lequel tourne l'application.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Platform {
    /// Linux, avec GTK 4 et libadwaita.
    Linux,
    /// Windows, avec WinUI 3.
    Windows,
    /// macOS, avec AppKit.
    MacOS,
    /// `nativeui-backend-android`.
    Android,
    /// iOS et iPadOS : `nativeui-backend-uikit`.
    IOS,
    /// Backend sans affichage (tests unitaires de la couche métier).
    Headless,
}

impl Platform {
    /// Plateforme mobile (écrans, cycle de vie suspendu/repris, tactile).
    pub fn is_mobile(self) -> bool {
        matches!(self, Platform::Android | Platform::IOS)
    }
}

/// Version du système.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct OsVersion {
    /// Numéro majeur.
    pub major: u32,
    /// Numéro mineur.
    pub minor: u32,
    /// Numéro de compilation (révision sous macOS).
    pub build: u32,
}

impl OsVersion {
    /// Construit une version.
    pub const fn new(major: u32, minor: u32, build: u32) -> Self {
        Self {
            major,
            minor,
            build,
        }
    }
}

/// Ce que fournit le backend en service.
#[derive(Clone, Debug)]
pub struct Capabilities {
    /// Système.
    pub platform: Platform,
    /// Version du système.
    pub os_version: OsVersion,
    /// Toolkit natif utilisé (« GTK 4.14 / libadwaita 1.5 », « WinUI 3 »…).
    pub toolkit: String,
    /// Matériaux applicables à une **fenêtre**.
    pub window_materials: Vec<NativeMaterial>,
    /// Matériaux applicables à une **surface** (carte, barre latérale…).
    pub surface_materials: Vec<NativeMaterial>,
    /// Convention de repli de la barre latérale.
    pub sidebar_collapse: SidebarCollapse,
    /// Niveau de prise en charge de chaque fonctionnalité déclarée par le
    /// backend. Une capacité absente vaut [`Support::Unsupported`].
    pub features: BTreeMap<Capability, Support>,
    /// Niveau de validation atteint par le backend (§ 12.1).
    pub validation: Validation,
}

const UNDECLARED: Support = Support::Unsupported {
    reason: std::borrow::Cow::Borrowed("non déclarée par le backend"),
};

impl Capabilities {
    /// Capacités vides : aucun matériau, aucune fonctionnalité déclarée.
    pub fn new(platform: Platform, os_version: OsVersion, toolkit: impl Into<String>) -> Self {
        Self {
            platform,
            os_version,
            toolkit: toolkit.into(),
            window_materials: Vec::new(),
            surface_materials: Vec::new(),
            sidebar_collapse: if platform == Platform::Windows {
                SidebarCollapse::Compact
            } else {
                SidebarCollapse::Hide
            },
            features: BTreeMap::new(),
            validation: Validation::Compiles,
        }
    }

    /// Déclare le niveau de prise en charge de `c` (constructeur chaîné).
    pub fn with(mut self, c: Capability, s: Support) -> Self {
        self.features.insert(c, s);
        self
    }

    /// Déclare plusieurs capacités entièrement prises en charge.
    pub fn with_supported(mut self, cs: &[Capability]) -> Self {
        for &c in cs {
            self.features.insert(c, Support::Supported);
        }
        self
    }

    /// Niveau de prise en charge d'une capacité.
    pub fn support(&self, c: Capability) -> &Support {
        if c == Capability::NativeBlur && !self.features.contains_key(&c) {
            // Déduit des matériaux quand le backend ne le déclare pas.
            return if self
                .window_materials
                .iter()
                .chain(&self.surface_materials)
                .any(|m| m.is_translucent())
            {
                &Support::Supported
            } else {
                &UNDECLARED
            };
        }
        self.features.get(&c).unwrap_or(&UNDECLARED)
    }

    /// Utilisable par l'API commune (complètement ou en partie).
    pub fn supports(&self, c: Capability) -> bool {
        self.support(c).is_available()
    }

    /// `Ok` si `c` est utilisable, sinon l'erreur [`Unsupported`] à renvoyer.
    pub fn require(&self, c: Capability, what: &'static str) -> Result<(), Unsupported> {
        match self.support(c) {
            s if s.is_available() => Ok(()),
            Support::Unsupported { reason } | Support::NativeOnly { note: reason } => {
                Err(Unsupported::new(self.platform, c, what).with_reason(reason.clone()))
            }
            _ => unreachable!(),
        }
    }

    /// Capacités Core que le backend ne fournit pas : vide pour un backend
    /// officiel conforme.
    pub fn missing_core(&self) -> Vec<Capability> {
        Capability::ALL
            .iter()
            .copied()
            .filter(|c| c.tier() == crate::CapabilityTier::Core && !self.supports(*c))
            .collect()
    }

    /// Ce matériau peut-il servir de fond de fenêtre ?
    pub fn supports_window(&self, m: NativeMaterial) -> bool {
        self.window_materials.contains(&m)
    }
    /// Ce matériau peut-il servir de fond à un widget ?
    pub fn supports_surface(&self, m: NativeMaterial) -> bool {
        self.surface_materials.contains(&m)
    }
}
