//! Moteur d'édition de code de NativeUI (fiche d'évolution, § 7.2).
//!
//! Le moteur ne connaît ni toolkit, ni fenêtre, ni boucle d'événements : il
//! reçoit des événements neutres (`KeyEvent`, `PointerEvent`, `Preedit`…) et
//! produit une liste d'opérations de dessin ([`nativeui_platform::DrawOp`]).
//! Le widget `nativeui::CodeEditorView` le relie à une surface native ; tout
//! le reste se teste sans affichage.
//!
//! | Module | Rôle |
//! |---|---|
//! | [`buffer`] | texte par lignes, positions, remplacements |
//! | [`selection`] | sélections multiples, triées et fusionnées |
//! | [`command`] | commandes d'édition et raccourcis PC / Mac |
//! | [`syntax`] | coloration ligne par ligne, reprise après modification |
//! | [`theme`] | couleurs de l'éditeur et des jetons |
//! | [`search`] | recherche : casse, mots entiers, occurrences tenues à jour |
//! | `fold` | blocs repliés, correspondance lignes et rangées |
//! | `wrap` | retour à la ligne automatique |
//! | [`layout`] | colonnes visuelles : tabulations, graphèmes, caractères larges |
//! | [`engine`] | état complet : édition, annulation, souris, défilement |
//! | `render` | dessin des seules lignes visibles |
//!
//! Voir `docs/architecture/editeur-de-code.md`.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod buffer;
pub mod command;
pub mod engine;
mod fold;
pub mod layout;
mod render;
pub mod search;
pub mod selection;
pub mod syntax;
pub mod theme;
mod wrap;

pub use buffer::{Change, Position, Range, TextBuffer};
pub use command::{Command, KeyProfile, Motion};
pub use render::Frame;
pub use engine::{Annotation, CopiedText, Diagnostic, EditorEngine, EditorOptions, Severity};
pub use search::SearchQuery;
pub use selection::Selection;
pub use syntax::{Highlighter, LineState, SimpleHighlighter, Token, TokenKind};
pub use theme::EditorTheme;
