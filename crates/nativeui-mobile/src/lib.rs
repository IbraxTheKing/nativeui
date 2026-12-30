//! Couche mobile de NativeUI (fiche d'évolution, § 9) : ce qu'Android et iOS
//! ont en commun, sans leur imposer la même interface.
//!
//! | Module | Rôle |
//! |---|---|
//! | [`navigation`] | pile d'écrans, retour, apparition et disparition, reprise après arrêt |
//! | [`screen`] | zones sûres, clavier virtuel, orientation, classe de taille |
//! | [`adaptive`] | onglets en bas ou sur le côté, liste et détail ensemble ou à tour de rôle |
//! | [`gesture`] | toucher, appui long, glissement, balayage, pincement |
//! | [`entry`] | point d'entrée commun à Android, iOS et au desktop |
//!
//! Tout repose sur le contrat de `nativeui-platform` et fonctionne donc aussi
//! sur un backend desktop, où il sert d'aperçu : pas de zone sûre, gestes à la
//! souris sur un `Canvas`. Voir `docs/architecture/mobile.md`.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod adaptive;
pub mod entry;
pub mod gesture;
pub mod navigation;
pub mod screen;

pub use adaptive::{AdaptiveTabs, ListDetail};
pub use entry::launch;
pub use gesture::{Direction, Gesture, GestureDetector, GesturePhase, GestureRecognizer, GestureSettings};
pub use navigation::{Navigator, Screen, UnknownRoute};
pub use nativeui_platform::{Insets, KeyboardHint, KeyboardInput, ReturnKey, OrientationLock, Permission, PermissionStatus, ScreenMetrics, ScreenOrientation, TouchEvent, TouchPhase};
pub use screen::{request_permission, SafeArea, ScreenInfo, SizeClass};
