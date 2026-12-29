//! Résolution des matériaux : règle métier qui transforme une **intention**
//! (« du verre », « une barre latérale ») en matériau natif disponible.
//!
//! | Intention    | macOS 26          | macOS ≤ 15            | Windows 11 | Windows 10 | GNOME |
//! |--------------|-------------------|-----------------------|------------|------------|-------|
//! | `Glass`      | Liquid Glass      | Vibrancy (HUD/Popover)| Acrylic    | Acrylic    | Solid |
//! | `ClearGlass` | Liquid Glass Clear| Vibrancy (HUD)        | Acrylic    | Acrylic    | Solid |
//! | `Surface`    | Vibrancy (window) | Vibrancy (window)     | Mica       | Solid      | Solid |
//! | `Sidebar`    | Liquid Glass      | Vibrancy (sidebar)    | Mica Alt   | Acrylic    | Solid |
//!
//! Règle de design commune aux trois systèmes : le verre appartient à la
//! couche **navigation / flottante** (barres latérales, barres d'outils,
//! panneaux et contrôles posés au-dessus du contenu), jamais au contenu
//! lui-même. Les cartes de contenu utilisent `Material::Solid`.
//!
//! Rien n'est émulé : GNOME n'ayant pas de matériau système, les widgets y
//! gardent l'apparence Adwaita standard.

use nativeui_platform::{Capabilities, GlassStyle, NativeMaterial, VibrancyKind};

/// Ce qui reçoit un matériau.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MaterialTarget {
    /// Fond de fenêtre.
    Window,
    /// Fond d'un widget.
    Surface,
}

/// Matériau voulu ; le système décide du matériau réel.
#[derive(Clone, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum Material {
    /// Fond opaque standard.
    #[default]
    Solid,
    /// Le « verre » le plus riche disponible.
    Glass,
    /// Verre très transparent (contenu riche derrière : photos, cartes).
    ClearGlass,
    /// Matériau d'arrière-plan d'application (Mica sous Windows 11).
    Surface,
    /// Matériau de barre latérale.
    Sidebar,
    /// Chaîne explicite : le premier matériau supporté l'emporte.
    Prefer(Vec<NativeMaterial>),
}

impl Material {
    /// Chaîne de préférence, du plus souhaité au repli final.
    pub fn candidates(&self, target: MaterialTarget) -> Vec<NativeMaterial> {
        use NativeMaterial as N;
        let hud = match target {
            MaterialTarget::Window => VibrancyKind::HudWindow,
            MaterialTarget::Surface => VibrancyKind::Popover,
        };
        match self {
            Material::Solid => vec![N::Solid],
            Material::Glass => vec![
                N::LiquidGlass(GlassStyle::Regular),
                N::Acrylic,
                N::Vibrancy(hud),
                N::Solid,
            ],
            Material::ClearGlass => vec![
                N::LiquidGlass(GlassStyle::Clear),
                N::LiquidGlass(GlassStyle::Regular),
                N::Acrylic,
                N::Vibrancy(VibrancyKind::HudWindow),
                N::Solid,
            ],
            Material::Surface => {
                vec![
                    N::Mica,
                    N::Vibrancy(VibrancyKind::WindowBackground),
                    N::Solid,
                ]
            }
            Material::Sidebar => vec![
                N::LiquidGlass(GlassStyle::Regular),
                N::Vibrancy(VibrancyKind::Sidebar),
                N::MicaAlt,
                N::Acrylic,
                N::Solid,
            ],
            Material::Prefer(list) => {
                let mut v = list.clone();
                v.push(N::Solid);
                v
            }
        }
    }

    /// Matériau réel sur ce système.
    pub fn resolve(&self, caps: &Capabilities, target: MaterialTarget) -> NativeMaterial {
        self.candidates(target)
            .into_iter()
            .find(|m| {
                *m == NativeMaterial::Solid
                    || match target {
                        MaterialTarget::Window => caps.supports_window(*m),
                        MaterialTarget::Surface => caps.supports_surface(*m),
                    }
            })
            .unwrap_or(NativeMaterial::Solid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::presets;
    use NativeMaterial as N;

    #[test]
    fn glass_everywhere() {
        let t = MaterialTarget::Surface;
        assert_eq!(
            Material::Glass.resolve(&presets::macos26(), t),
            N::LiquidGlass(GlassStyle::Regular)
        );
        assert_eq!(
            Material::Glass.resolve(&presets::macos15(), t),
            N::Vibrancy(VibrancyKind::Popover)
        );
        assert_eq!(
            Material::Glass.resolve(&presets::windows11(), t),
            N::Acrylic
        );
        assert_eq!(
            Material::Glass.resolve(&presets::windows10(), t),
            N::Acrylic
        );
        assert_eq!(Material::Glass.resolve(&presets::linux_gtk(), t), N::Solid);
    }

    #[test]
    fn surface_and_sidebar() {
        let w = MaterialTarget::Window;
        assert_eq!(Material::Surface.resolve(&presets::windows11(), w), N::Mica);
        assert_eq!(
            Material::Surface.resolve(&presets::windows10(), w),
            N::Solid
        );
        assert_eq!(
            Material::Surface.resolve(&presets::linux_gtk(), w),
            N::Solid
        );
        let s = MaterialTarget::Surface;
        assert_eq!(
            Material::Sidebar.resolve(&presets::macos15(), s),
            N::Vibrancy(VibrancyKind::Sidebar)
        );
        assert_eq!(
            Material::Sidebar.resolve(&presets::windows11(), s),
            N::MicaAlt
        );
    }

    #[test]
    fn explicit_chain_falls_back_to_solid() {
        let m = Material::Prefer(vec![N::Mica]);
        assert_eq!(
            m.resolve(&presets::macos26(), MaterialTarget::Window),
            N::Solid
        );
    }
}
