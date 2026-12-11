//! Structure de fenêtre **sémantique** : barre latérale de navigation,
//! actions de barre d'outils, recherche.
//!
//! Le développeur décrit *quoi* (des pages, des actions) ; chaque backend
//! applique la convention de son système :
//!
//! | Élément            | Windows 11 (WinUI 3)                  | macOS (AppKit)                          | GNOME (libadwaita)                    |
//! |--------------------|---------------------------------------|-----------------------------------------|---------------------------------------|
//! | Barre latérale     | `NavigationView` (mode Left)          | `NSSplitViewController` + source list   | `AdwOverlaySplitView` + navigation-sidebar |
//! | Bouton de bascule  | ☰ dans la barre de titre → mode compact (icônes) | `toggleSidebar` dans la toolbar → masquée | `sidebar-show` dans la header bar → masquée |
//! | Titre de page      | `NavigationView.Header`               | titre de la toolbar                     | titre de la header bar du contenu     |
//! | Actions            | `CommandBar` / boutons de la barre de titre | `NSToolbarItem`                   | boutons de header bar                 |
//! | Recherche          | `AutoSuggestBox` dans la barre de titre | `NSSearchToolbarItem`                 | bouton loupe + `GtkSearchBar` (Ctrl+F)|

use crate::{Color, StandardIcon};

/// Entrée de la barre latérale (correspond à une page).
#[derive(Clone, PartialEq, Debug)]
pub struct NavItem {
    pub id: String,
    pub title: String,
    pub icon: Option<StandardIcon>,
    /// Pastille (compteur, « Nouveau »…).
    pub badge: Option<String>,
    /// Couleur de l'icône ; `None` : couleur du système.
    pub tint: Option<Color>,
}

impl NavItem {
    pub fn new(id: &str, title: &str, icon: StandardIcon) -> Self {
        Self { id: id.into(), title: title.into(), icon: Some(icon), badge: None, tint: None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ActionRole {
    /// Action principale de la vue (« Ajouter », « Nouveau »).
    #[default]
    Primary,
    /// Action annexe (« Actualiser », « Partager »).
    Secondary,
}

/// Action de barre d'outils (`QAction`).
#[derive(Clone, PartialEq, Debug)]
pub struct ToolbarAction {
    pub id: String,
    pub title: String,
    pub icon: Option<StandardIcon>,
    pub role: ActionRole,
    pub enabled: bool,
}

/// Comment la plateforme replie sa barre latérale.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SidebarCollapse {
    /// Windows : la barre se réduit à une colonne d'icônes.
    Compact,
    /// macOS, GNOME : la barre disparaît complètement.
    Hide,
}
