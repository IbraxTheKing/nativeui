//! Données pour NativeUI : vues triées et filtrées, chargement en
//! arrière-plan, tableaux.
//!
//! - [`SortFilter`] : une vue d'un `ListModel` ;
//! - [`Resource`] : une valeur chargée sur un autre thread ;
//! - [`Table`] : un tableau virtualisé, trié par ses en-têtes.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod resource;
mod sort_filter;
mod table;

pub use resource::{Load, Resource};
pub use sort_filter::SortFilter;
pub use table::{Column, SortOrder, Table};
