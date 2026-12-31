//! Profils de plateformes : écran, mesures et couleurs de chaque système.
//!
//! Les valeurs viennent des guides de chaque système et de ce que font les
//! backends de NativeUI. Elles sont **indicatives** : l'utilisateur change la
//! taille du texte et l'accent de son appareil, et chaque version du système
//! les ajuste.

use nativeui_core::testing::presets;
use nativeui_platform::{Capabilities, Color, Platform, Tone};
use serde_json::{json, Value};

use super::text::Scale;

/// Ce qui affiche l'application.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    /// Fenêtre d'un ordinateur : l'utilisateur en choisit la taille.
    Desktop,
    /// Téléphone.
    Phone,
    /// Tablette.
    Tablet,
}

/// Système et appareil simulés.
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    /// Identifiant.
    pub id: &'static str,
    /// Nom montré à l'utilisateur.
    pub title: &'static str,
    /// Système.
    pub platform: Platform,
    /// Ordinateur, téléphone ou tablette.
    pub form: Form,
    /// Écran debout, ou taille d'une fenêtre qui n'en donne pas.
    pub size: (f64, f64),
    /// Place prise en haut (heure, encoche) et en bas (barre de gestes) ; en
    /// haut, celle de l'écran debout.
    pub safe: (f64, f64),
    /// Hauteur du clavier virtuel, écran debout.
    pub keyboard: f64,
    /// Police du système.
    pub font: &'static str,
    /// Plus petite cible conseillée pour le doigt.
    pub target: f64,
}

const fn desktop(id: &'static str, title: &'static str, platform: Platform, font: &'static str) -> Profile {
    Profile { id, title, platform, form: Form::Desktop, size: (900.0, 600.0), safe: (0.0, 0.0), keyboard: 0.0, font, target: 0.0 }
}

const PROFILES: &[Profile] = &[
    desktop("windows", "Windows 11", Platform::Windows, "Segoe UI Variable"),
    desktop("linux", "Linux (GNOME)", Platform::Linux, "Adwaita Sans"),
    desktop("macos", "macOS 26", Platform::MacOS, "SF Pro"),
    Profile { id: "android-phone", title: "Téléphone Android", platform: Platform::Android, form: Form::Phone, size: (412.0, 915.0), safe: (24.0, 24.0), keyboard: 300.0, font: "Roboto", target: 48.0 },
    Profile { id: "android-small", title: "Petit téléphone Android", platform: Platform::Android, form: Form::Phone, size: (360.0, 640.0), safe: (24.0, 24.0), keyboard: 260.0, font: "Roboto", target: 48.0 },
    Profile { id: "android-tablet", title: "Tablette Android", platform: Platform::Android, form: Form::Tablet, size: (800.0, 1280.0), safe: (24.0, 24.0), keyboard: 340.0, font: "Roboto", target: 48.0 },
    Profile { id: "iphone", title: "iPhone", platform: Platform::IOS, form: Form::Phone, size: (402.0, 874.0), safe: (62.0, 34.0), keyboard: 336.0, font: "SF Pro", target: 44.0 },
    Profile { id: "iphone-se", title: "iPhone SE", platform: Platform::IOS, form: Form::Phone, size: (375.0, 667.0), safe: (20.0, 0.0), keyboard: 260.0, font: "SF Pro", target: 44.0 },
    Profile { id: "ipad", title: "iPad", platform: Platform::IOS, form: Form::Tablet, size: (834.0, 1210.0), safe: (24.0, 20.0), keyboard: 350.0, font: "SF Pro", target: 44.0 },
];

/// Tous les profils, dans l'ordre à montrer.
pub fn profiles() -> &'static [Profile] {
    PROFILES
}

impl Profile {
    /// Profil de cet identifiant.
    pub fn find(id: &str) -> Option<&'static Profile> {
        PROFILES.iter().find(|p| p.id == id)
    }

    /// Profil du système où tourne l'outil.
    pub fn host() -> &'static Profile {
        let id = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" };
        Self::find(id).unwrap_or(&PROFILES[0])
    }

    /// Un appareil que l'on tourne et que l'on touche.
    pub fn is_mobile(&self) -> bool {
        self.form != Form::Desktop
    }

    pub(super) fn capabilities(&self) -> Capabilities {
        match self.platform {
            Platform::Windows => presets::windows11(),
            Platform::MacOS => presets::macos26(),
            Platform::Android => presets::android16(),
            Platform::IOS => presets::ios26(),
            _ => presets::linux_gtk(),
        }
    }

    /// Le profil, en JSON.
    pub fn to_json(&self) -> Value {
        let form = match self.form {
            Form::Desktop => "desktop",
            Form::Phone => "phone",
            Form::Tablet => "tablet",
        };
        json!({"id": self.id, "title": self.title, "form": form, "width": self.size.0, "height": self.size.1})
    }
}

/// Mesures et couleurs d'un système, en clair ou en sombre.
#[derive(Clone, Copy, Debug)]
pub(super) struct Look {
    pub scale: Scale,
    /// Hauteur d'un bouton et ses marges de côté.
    pub button: (f64, f64),
    /// Hauteur dessinée du bouton, dans sa cible tactile.
    pub button_drawn: f64,
    pub field: (f64, f64),
    pub radius: f64,
    pub button_radius: f64,
    pub card_radius: f64,
    pub check: f64,
    pub switch: (f64, f64),
    pub slider: f64,
    pub tabs: f64,
    /// Ligne d'une liste ou d'un menu.
    pub row: f64,
    pub title_bar: f64,
    pub icon: i32,
    pub window: Color,
    pub bar: Color,
    pub card: Color,
    pub card_line: Color,
    pub control: Color,
    pub control_line: Color,
    pub field_fill: Color,
    pub field_line: Color,
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub on_accent: Color,
    /// Fond léger (bouton tonal, choix courant).
    pub tonal: Color,
    pub on_tonal: Color,
    pub track: Color,
    pub divider: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub on_error: Color,
}

impl Look {
    pub fn tone(&self, t: Tone) -> Color {
        match t {
            Tone::Accent => self.accent,
            Tone::Success => self.success,
            Tone::Warning => self.warning,
            Tone::Error => self.error,
            Tone::Dim => self.dim,
            _ => self.text,
        }
    }

    pub fn new(platform: Platform, dark: bool) -> Look {
        let c = |light: &str, night: &str| Color::hex(if dark { night } else { light });
        match platform {
            Platform::Windows => Look {
                scale: Scale { body: 14.0, caption: 12.0, heading: 16.0, title: 20.0, large_title: 28.0, numeric: 24.0, display: 40.0, mono: 13.0 },
                button: (32.0, 11.0),
                button_drawn: 32.0,
                field: (32.0, 10.0),
                radius: 4.0,
                button_radius: 4.0,
                card_radius: 8.0,
                check: 20.0,
                switch: (40.0, 20.0),
                slider: 32.0,
                tabs: 40.0,
                row: 36.0,
                title_bar: 32.0,
                icon: 16,
                window: c("#f3f3f3", "#202020"),
                bar: c("#f3f3f3", "#202020"),
                card: c("#fbfbfb", "#2b2b2b"),
                card_line: c("#e5e5e5", "#1d1d1d"),
                control: c("#fefefe", "#2d2d2d"),
                control_line: c("#d9d9d9", "#3a3a3a"),
                field_fill: c("#ffffff", "#2d2d2d"),
                field_line: c("#c4c4c4", "#4a4a4a"),
                text: c("#1b1b1b", "#ffffff"),
                dim: c("#606060", "#c5c5c5"),
                accent: c("#005fb8", "#60cdff"),
                on_accent: c("#ffffff", "#000000"),
                tonal: c("#dce8f4", "#2f4550"),
                on_tonal: c("#003e78", "#a9e4ff"),
                track: c("#868686", "#9e9e9e"),
                divider: c("#e0e0e0", "#3a3a3a"),
                success: c("#0f7b0f", "#6ccb5f"),
                warning: c("#9d5d00", "#fce100"),
                error: c("#c42b1c", "#ff99a4"),
                on_error: c("#ffffff", "#000000"),
            },
            Platform::MacOS => Look {
                scale: Scale { body: 13.0, caption: 11.0, heading: 14.0, title: 17.0, large_title: 26.0, numeric: 22.0, display: 40.0, mono: 12.0 },
                button: (28.0, 12.0),
                button_drawn: 28.0,
                field: (28.0, 8.0),
                radius: 7.0,
                button_radius: 14.0,
                card_radius: 12.0,
                check: 16.0,
                switch: (40.0, 22.0),
                slider: 24.0,
                tabs: 32.0,
                row: 26.0,
                title_bar: 38.0,
                icon: 16,
                window: c("#f5f5f7", "#1e1e1e"),
                bar: c("#f5f5f7", "#262626"),
                card: c("#ffffff", "#2a2a2c"),
                card_line: c("#e3e3e6", "#38383a"),
                control: c("#e6e6e9", "#3a3a3c"),
                control_line: c("#e6e6e9", "#3a3a3c"),
                field_fill: c("#ffffff", "#2a2a2c"),
                field_line: c("#d1d1d6", "#48484a"),
                text: c("#1d1d1f", "#f5f5f7"),
                dim: c("#6e6e73", "#a1a1a6"),
                accent: c("#007aff", "#0a84ff"),
                on_accent: c("#ffffff", "#ffffff"),
                tonal: c("#d9ebff", "#17395f"),
                on_tonal: c("#0055b3", "#8fc4ff"),
                track: c("#d9d9de", "#48484a"),
                divider: c("#dcdce0", "#3a3a3c"),
                success: c("#248a3d", "#30d158"),
                warning: c("#b25000", "#ff9f0a"),
                error: c("#d70015", "#ff453a"),
                on_error: c("#ffffff", "#ffffff"),
            },
            Platform::Android => Look {
                scale: Scale { body: 14.0, caption: 12.0, heading: 16.0, title: 22.0, large_title: 32.0, numeric: 24.0, display: 57.0, mono: 14.0 },
                button: (48.0, 24.0),
                button_drawn: 40.0,
                field: (56.0, 16.0),
                radius: 4.0,
                button_radius: 20.0,
                card_radius: 12.0,
                check: 18.0,
                switch: (52.0, 32.0),
                slider: 44.0,
                tabs: 48.0,
                row: 48.0,
                title_bar: 64.0,
                icon: 24,
                window: c("#fef7ff", "#141218"),
                bar: c("#fef7ff", "#141218"),
                card: c("#f7f2fa", "#1d1b20"),
                card_line: c("#f7f2fa", "#1d1b20"),
                control: c("#fef7ff", "#141218"),
                control_line: c("#79747e", "#938f99"),
                field_fill: c("#fef7ff", "#141218"),
                field_line: c("#79747e", "#938f99"),
                text: c("#1d1b20", "#e6e0e9"),
                dim: c("#49454f", "#cac4d0"),
                accent: c("#6750a4", "#d0bcff"),
                on_accent: c("#ffffff", "#381e72"),
                tonal: c("#e8def8", "#4a4458"),
                on_tonal: c("#1d192b", "#e8def8"),
                track: c("#e8def8", "#4a4458"),
                divider: c("#cac4d0", "#49454f"),
                success: c("#146c2e", "#7ddc8f"),
                warning: c("#8a5100", "#f5c26b"),
                error: c("#ba1a1a", "#ffb4ab"),
                on_error: c("#ffffff", "#690005"),
            },
            Platform::IOS => Look {
                scale: Scale { body: 17.0, caption: 13.0, heading: 17.0, title: 22.0, large_title: 34.0, numeric: 26.0, display: 40.0, mono: 14.0 },
                button: (44.0, 16.0),
                button_drawn: 44.0,
                field: (44.0, 12.0),
                radius: 10.0,
                button_radius: 22.0,
                card_radius: 16.0,
                check: 24.0,
                switch: (63.0, 28.0),
                slider: 34.0,
                tabs: 44.0,
                row: 44.0,
                title_bar: 44.0,
                icon: 20,
                window: c("#ffffff", "#000000"),
                bar: c("#ffffff", "#000000"),
                card: c("#f2f2f7", "#1c1c1e"),
                card_line: c("#f2f2f7", "#1c1c1e"),
                control: c("#e9e9eb", "#39393d"),
                control_line: c("#e9e9eb", "#39393d"),
                field_fill: c("#eeeeef", "#2c2c2e"),
                field_line: c("#eeeeef", "#2c2c2e"),
                text: c("#000000", "#ffffff"),
                dim: c("#8a8a8e", "#98989f"),
                accent: c("#007aff", "#0a84ff"),
                on_accent: c("#ffffff", "#ffffff"),
                tonal: c("#d9ebff", "#0b2a4a"),
                on_tonal: c("#007aff", "#0a84ff"),
                track: c("#e4e4e6", "#39393d"),
                divider: c("#c6c6c8", "#38383a"),
                success: c("#34c759", "#30d158"),
                warning: c("#ff9500", "#ff9f0a"),
                error: c("#ff3b30", "#ff453a"),
                on_error: c("#ffffff", "#ffffff"),
            },
            _ => Look {
                scale: Scale { body: 14.7, caption: 12.0, heading: 14.7, title: 20.0, large_title: 32.0, numeric: 24.0, display: 58.7, mono: 14.7 },
                button: (34.0, 17.0),
                button_drawn: 34.0,
                field: (34.0, 9.0),
                radius: 9.0,
                button_radius: 9.0,
                card_radius: 12.0,
                check: 20.0,
                switch: (46.0, 26.0),
                slider: 34.0,
                tabs: 42.0,
                row: 36.0,
                title_bar: 47.0,
                icon: 16,
                window: c("#fafafb", "#222226"),
                bar: c("#ffffff", "#2e2e32"),
                card: c("#ffffff", "#343437"),
                card_line: c("#e8e8ea", "#343437"),
                control: c("#e6e6e8", "#3a3a3e"),
                control_line: c("#e6e6e8", "#3a3a3e"),
                field_fill: c("#e6e6e8", "#3a3a3e"),
                field_line: c("#e6e6e8", "#3a3a3e"),
                text: c("#333338", "#ffffff"),
                dim: c("#7f7f84", "#a0a0a5"),
                accent: c("#3584e4", "#3584e4"),
                on_accent: c("#ffffff", "#ffffff"),
                tonal: c("#dfeafa", "#26364e"),
                on_tonal: c("#0461be", "#81d0ff"),
                track: c("#d5d5d8", "#4a4a4e"),
                divider: c("#dedee0", "#3d3d41"),
                success: c("#007c3d", "#78e9ab"),
                warning: c("#905400", "#ffc252"),
                error: c("#c30000", "#ff938c"),
                on_error: c("#ffffff", "#ffffff"),
            },
        }
    }
}
