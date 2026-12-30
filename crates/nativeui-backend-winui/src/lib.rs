//! # nativeui-backend-winui — couche d'accès natif Windows
//!
//! Traduit les [`Mutation`](nativeui_platform::Mutation) de la couche
//! métier en contrôles **WinUI 3** (Windows App SDK 2.x) et remonte leurs
//! événements sous forme de [`UiEvent`](nativeui_platform::UiEvent).
//!
//! * **Windows 11** : Mica / Mica Alt (fenêtre), Acrylic (surfaces),
//!   `NavigationView` repliable en mode compact, `TitleBar`.
//! * **Windows 10** : Acrylic uniquement ; le reste est identique.
//! * Mise en page : chaque `Box` est une `Grid` d'une ligne ou d'une
//!   colonne ; un enfant qui « s'étend » occupe une piste `*`, les autres
//!   une piste `Auto` — le modèle remplir / étendre / aligner du contrat,
//!   avec la propagation de l'expansion des enfants vers les parents (comme
//!   GTK).
//! * Thèmes : styles Fluent en `{ThemeResource}` (voir `style.rs`) ; la
//!   couleur d'accent reste celle de l'utilisateur (jamais forcée).
//!
//! Les objets XAML ne peuvent exister qu'après `Application.Start` : les
//! mutations reçues avant `Backend::run` sont mises en attente puis
//! rejouées dans `OnLaunched`.

pub mod png;
#[cfg(windows)]
mod hotkeys;
mod look;
#[cfg_attr(not(windows), allow(dead_code))]
mod rich;
mod style;

#[cfg(windows)]
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    dead_code,
    unused_imports,
    unused_qualifications,
    clippy::all,
    clippy::undocumented_unsafe_blocks
)]
mod bindings;
#[cfg(windows)]
mod bindings_ext;

#[cfg(windows)]
mod accessibility;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod backend;
#[cfg(windows)]
mod canvas;
#[cfg(windows)]
mod dnd;
#[cfg(windows)]
mod extra;
#[cfg(windows)]
mod native;
#[cfg(windows)]
mod services;
#[cfg(windows)]
mod share;
#[cfg(windows)]
mod swipe;
mod vector;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod widgets;
#[cfg(windows)]
#[allow(non_snake_case)]
mod window;
#[cfg(windows)]
mod workbench;
#[cfg(windows)]
mod xaml;

#[cfg(windows)]
pub use backend::WinUiBackend;
/// `IInspectable` et `Interface::cast`, pour les extensions natives.
#[cfg(windows)]
pub use windows_core;
#[cfg(windows)]
pub(crate) use backend::{applying, emit, on_launched, store_application, window};
