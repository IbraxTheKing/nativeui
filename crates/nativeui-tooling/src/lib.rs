//! # Outils NativeUI
//!
//! Ce dont un éditeur, un concepteur graphique ou une vérification en CI a
//! besoin pour travailler sur une application NativeUI, sans fenêtre ni
//! toolkit : cette crate ne connaît que `nativeui-core` et
//! `nativeui-platform`.
//!
//! | Module | Service |
//! |---|---|
//! | [`registry`] | registre des composants : ceux de NativeUI et des modules |
//! | [`document`] | lecture d'une vue `.nuiv`, sans rien perdre du texte |
//! | [`edit`] | modifications d'une vue, rendues en retouches de texte |
//! | [`check`] | diagnostics d'une vue ou d'un style |
//! | [`preview`] | aperçu d'une vue sur un système et un appareil donnés |
//! | [`simulate`] | une vue dans le simulateur d'iPhone |
//! | [`inspect`] | relais vers l'inspecteur d'une application en marche |
//! | [`project`] | projets, vues et modules, d'après Cargo ; nouveau projet |
//! | [`server`] | serveur de langage (LSP) et requêtes `nativeui/…` |
//! | [`cli`] | ligne de commande de `nativeui-tools` |
//!
//! Le programme `nativeui-tools` donne les mêmes services à un outil écrit
//! dans un autre langage. Protocole : `docs/architecture/outils.md`.

#![warn(missing_docs)]

pub mod check;
pub mod cli;
pub mod document;
pub mod edit;
pub mod inspect;
pub mod preview;
pub mod project;
pub mod registry;
pub mod server;
pub mod simulate;
