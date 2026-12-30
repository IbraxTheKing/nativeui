//! # nativeui-core — couche métier
//!
//! Indépendante de tout système d'exploitation. Elle contient :
//!
//! * la **réactivité** : [`Signal`] (signaux/slots façon Qt), [`Property`]
//!   (valeur observable), [`ListModel`] (QAbstractListModel simplifié) ;
//! * l'**arbre de widgets logique** ([`Context`]) qui traduit chaque
//!   modification en [`Mutation`](nativeui_platform::Mutation) pour le backend ;
//! * la **résolution des matériaux** ([`Material`]) : « je veux du verre »
//!   devient Liquid Glass, Acrylic ou Vibrancy selon l'OS, rien là où il n'en
//!   propose pas ;
//! * les **minuteurs** et le **canal inter-threads** ([`channel`]).

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod channel;
mod context;
mod list_model;
mod material;
mod property;
mod signal;
pub mod style;
pub mod testing;

pub use channel::{batch_channel, bounded_channel, channel, latest_channel, Receiver, SendError, Sender, TrySendError, MAX_PER_WAKE};
pub use context::{Context, EventHandler};
pub use list_model::{ListChange, ListModel};
pub use material::{Material, MaterialTarget};
pub use property::Property;
pub use signal::{Connection, ScopedConnection, Signal};
pub use style::{InlineStyle, StyleError, StyleSheet, StyleValue, ThemeInfo, THEME_LAYER};

pub use nativeui_platform as platform;
