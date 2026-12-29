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

use crate::{Color, Menu, StandardIcon};

/// Entrée de la barre latérale (correspond à une page).
#[derive(Clone, PartialEq, Debug)]
pub struct NavItem {
    /// Identifiant de la page.
    pub id: String,
    /// Texte.
    pub title: String,
    /// Icône.
    pub icon: Option<StandardIcon>,
    /// Pastille (compteur, « Nouveau »…).
    pub badge: Option<String>,
    /// Couleur de l'icône ; `None` : couleur du système.
    pub tint: Option<Color>,
    /// Seconde ligne (compte : serveur).
    pub subtitle: Option<String>,
    /// Initiales dans un avatar rond à la place de l'icône.
    pub avatar: Option<String>,
    /// Entrée qui ouvre un menu au lieu d'une page (compte, profils).
    pub menu: Option<Menu>,
}

impl NavItem {
    /// Ajoute un texte secondaire.
    pub fn with_subtitle(mut self, s: &str) -> Self {
        self.subtitle = Some(s.into());
        self
    }
    /// Remplace l'icône par des initiales.
    pub fn with_avatar(mut self, initials: &str) -> Self {
        self.avatar = Some(initials.into());
        self
    }
    /// Ouvre un menu au lieu d'une page.
    pub fn with_menu(mut self, menu: Menu) -> Self {
        self.menu = Some(menu);
        self
    }
    /// Ajoute une pastille.
    pub fn with_badge(mut self, b: &str) -> Self {
        self.badge = Some(b.into());
        self
    }

    /// Entrée qui ouvre la page `id`.
    pub fn new(id: &str, title: &str, icon: StandardIcon) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: Some(icon),
            badge: None,
            tint: None,
            subtitle: None,
            avatar: None,
            menu: None,
        }
    }
}

/// Place d'une action dans la barre d'outils.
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
    /// Identifiant renvoyé par l'événement.
    pub id: String,
    /// Texte.
    pub title: String,
    /// Icône.
    pub icon: Option<StandardIcon>,
    /// Place dans la barre.
    pub role: ActionRole,
    /// Peut-on l'activer ?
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
