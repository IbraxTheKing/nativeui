//! Matériaux natifs **résolus** : ce que le backend doit réellement appliquer.
//!
//! La *demande* du développeur (« je veux du verre, sinon du Mica ») est
//! exprimée dans `nativeui-core::Material` et résolue par la couche métier en
//! fonction des [`Capabilities`](crate::Capabilities) du backend.
//!
//! Aucun matériau n'est jamais émulé : si l'OS n'en propose pas (GNOME),
//! le widget garde l'apparence standard de la plateforme.

/// Variante du Liquid Glass d'Apple (macOS 26+, `NSGlassEffectView.Style`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GlassStyle {
    #[default]
    Regular,
    Clear,
}

/// Matériaux `NSVisualEffectView` (macOS 10.14 → 15).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VibrancyKind {
    Sidebar,
    WindowBackground,
    HudWindow,
    Popover,
    Menu,
}

/// Matériau effectivement appliqué par un backend.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NativeMaterial {
    /// Apparence standard de la plateforme.
    #[default]
    Solid,
    /// macOS 26 : `NSGlassEffectView`.
    LiquidGlass(GlassStyle),
    /// macOS ≤ 15 : `NSVisualEffectView`.
    Vibrancy(VibrancyKind),
    /// Windows 11 : `MicaBackdrop`.
    Mica,
    /// Windows 11 : `MicaBackdrop { Kind = BaseAlt }`.
    MicaAlt,
    /// Windows 10/11 : `DesktopAcrylicBackdrop` / `AcrylicBrush`.
    Acrylic,
}

impl NativeMaterial {
    pub fn is_translucent(self) -> bool {
        !matches!(self, NativeMaterial::Solid)
    }
}
