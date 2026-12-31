//! Appareils imités. Tailles d'écran et zones sûres publiées par Apple, en
//! points ; le relevé (`releve/ios.json`) vérifie celles de l'iPhone 17.

use nativeui_platform::Insets;

/// Ce qui occupe le haut de l'écran.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Top {
    /// Dynamic Island.
    Island,
    /// Encoche.
    Notch,
    /// Bord droit et bouton d'accueil.
    Plain,
}

/// Un appareil.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Device {
    /// Nom dans `NATIVEUI_SIMULATOR`.
    pub id: &'static str,
    /// Nom montré.
    pub name: &'static str,
    /// Largeur de l'écran debout.
    pub width: f64,
    /// Hauteur de l'écran debout.
    pub height: f64,
    /// Haut de l'écran.
    pub top: Top,
    /// Zone sûre du haut, debout.
    pub safe_top: f64,
    /// Zone sûre du bas, debout.
    pub safe_bottom: f64,
    /// Rayon des coins de l'écran.
    pub radius: f64,
}

const fn phone(id: &'static str, name: &'static str, size: (f64, f64), top: Top, safe: (f64, f64), radius: f64) -> Device {
    Device { id, name, width: size.0, height: size.1, top, safe_top: safe.0, safe_bottom: safe.1, radius }
}

/// Appareils connus ; le premier est celui par défaut.
pub const DEVICES: &[Device] = &[
    phone("iphone-17", "iPhone 17", (402.0, 874.0), Top::Island, (62.0, 34.0), 62.0),
    phone("iphone-17-pro-max", "iPhone 17 Pro Max", (440.0, 956.0), Top::Island, (62.0, 34.0), 62.0),
    phone("iphone-air", "iPhone Air", (420.0, 912.0), Top::Island, (68.0, 34.0), 62.0),
    phone("iphone-16e", "iPhone 16e", (390.0, 844.0), Top::Notch, (47.0, 34.0), 47.0),
    phone("iphone-se", "iPhone SE", (375.0, 667.0), Top::Plain, (20.0, 0.0), 0.0),
    phone("ipad", "iPad 11 pouces", (820.0, 1180.0), Top::Plain, (32.0, 20.0), 25.0),
];

impl Device {
    /// iPad : pas de bulle devenue feuille, clavier plus haut, onglets en haut.
    pub fn is_pad(&self) -> bool {
        self.id == "ipad"
    }

    /// Écran dans cette orientation.
    pub fn size(&self, landscape: bool) -> (f64, f64) {
        if landscape { (self.height, self.width) } else { (self.width, self.height) }
    }

    /// Zones sûres dans cette orientation.
    pub fn safe(&self, landscape: bool) -> Insets {
        let (top, bottom) = (self.safe_top as f32, self.safe_bottom as f32);
        match (landscape, self.top) {
            (false, _) => Insets::new(top, 0.0, bottom, 0.0),
            (true, _) if self.is_pad() => Insets::new(top, 0.0, bottom, 0.0),
            (true, Top::Plain) => Insets::default(),
            // Couché, l'encoche passe sur un côté et iOS réserve autant de l'autre.
            (true, _) => Insets::new(0.0, top, 20.0, top),
        }
    }
}
