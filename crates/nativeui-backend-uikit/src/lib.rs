//! # nativeui-backend-uikit — composants natifs d'iOS et d'iPadOS
//!
//! * Contrôles du système : `UIButton` (configurations, Liquid Glass à partir
//!   d'iOS 26), `UITextField`, `UISwitch`, `UITableView`, `UIDatePicker`…
//! * Fenêtre : `UIWindow` et `UINavigationController`, dont la barre porte le
//!   titre, le retour, les actions et la recherche.
//! * Mise en page : [`layout`], en Rust pur, testée sans iOS.
//! * Boucle : `UIApplicationMain` ne rend jamais la main. [`launch`] appelle
//!   l'application quand la scène est prête ([`Backend::has_external_loop`]).
//!
//! Voir `docs/architecture/ios.md`.
//!
//! [`Backend::has_external_loop`]: nativeui_platform::Backend::has_external_loop

pub mod layout;

#[cfg(target_os = "ios")]
mod uikit;
#[cfg(target_os = "ios")]
pub use uikit::{launch, UiKitBackend};

/// Crates Objective-C, pour les extensions natives (mêmes versions que le
/// backend).
#[cfg(target_os = "ios")]
pub use {objc2, objc2_foundation, objc2_ui_kit};
