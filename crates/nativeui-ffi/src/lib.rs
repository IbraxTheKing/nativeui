//! # NativeUI — interface C
//!
//! Contrat commun aux langages autres que Rust : C et C++ directement, les
//! autres par leur mécanisme d'appel natif (P/Invoke, JNI, `ctypes`…). Il ne
//! réimplémente rien : chaque fonction appelle [`nativeui`].
//!
//! Les règles (handles, propriété, erreurs, callbacks, threads, version) sont
//! dans `docs/ffi/contrat.md`. L'en-tête `include/nativeui.h` est généré depuis
//! ces sources par `tools/entete_c.py`.
//!
//! Toute fonction passe par `status::status` ou ses variantes : elles
//! arrêtent les paniques à la frontière et retiennent l'erreur.

#![warn(missing_docs)]
// Les pointeurs reçus sont vérifiés, et leurs règles sont communes à toutes
// les fonctions : elles sont dans le contrat, pas répétées cent fois.
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]

mod application;
mod canvas;
mod event;
mod headless;
mod layout;
mod menu;
mod mobile;
mod object;
mod registry;
mod services;
mod status;
mod test_support;
mod text;
mod types;
mod widgets;
mod window;
#[cfg(windows)]
mod windows;

pub use application::*;
pub use canvas::*;
pub use event::*;
pub use layout::*;
pub use menu::*;
pub use mobile::*;
pub use object::*;
pub use services::*;
pub use status::{
    nui_last_error, nui_last_error_message, NuiStatus, NUI_ERROR_ALREADY_INITIALIZED, NUI_ERROR_INTERNAL, NUI_ERROR_INVALID_ARGUMENT,
    NUI_ERROR_INVALID_HANDLE, NUI_ERROR_INVALID_STATE, NUI_ERROR_INVALID_UTF8, NUI_ERROR_NOT_INITIALIZED, NUI_ERROR_NULL_ARGUMENT, NUI_ERROR_PLATFORM,
    NUI_ERROR_UNSUPPORTED, NUI_ERROR_WRONG_THREAD, NUI_ERROR_WRONG_TYPE, NUI_OK,
};
pub use test_support::*;
pub use text::nui_string_free;
pub use types::*;
pub use widgets::*;
pub use window::*;
