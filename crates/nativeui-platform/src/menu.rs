//! Menus d'application, raccourcis clavier et onglets de documents.
//!
//! | Élément    | Windows 11 (WinUI 3)                 | macOS (AppKit)                    | GNOME (libadwaita)                      |
//! |------------|--------------------------------------|-----------------------------------|-----------------------------------------|
//! | Menus      | `MenuBar` sous la barre de titre      | barre de menus du système         | menu principal (☰) de la header bar     |
//! | Raccourcis | `KeyboardAccelerator` (Ctrl)          | `keyEquivalent` (⌘)               | `GtkShortcutController` (Ctrl)          |
//! | Onglets    | `TabView`                             | barre d'onglets au-dessus des pages | `AdwTabBar` + `AdwTabView`            |

use crate::StandardIcon;

/// Touche d'un raccourci.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[allow(missing_docs)]
#[non_exhaustive]
pub enum Key {
    /// Lettre, chiffre ou ponctuation (minuscule pour les lettres).
    Char(char),
    /// F1 à F24.
    F(u8),
    Enter,
    Escape,
    Tab,
    Delete,
    Backspace,
    Space,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
}

/// Raccourci clavier. `primary` est la touche de commande de l'OS :
/// Ctrl sous Windows et Linux, ⌘ sous macOS.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Shortcut {
    /// Ctrl, ou ⌘ sur macOS.
    pub primary: bool,
    /// Maj.
    pub shift: bool,
    /// Alt, ou ⌥ sur macOS.
    pub alt: bool,
    /// Touche.
    pub key: Key,
}

impl Shortcut {
    /// `"Primary+S"`, `"Primary+Shift+P"`, `"F5"`, `"Shift+F5"`, `"Alt+Enter"`.
    /// Renvoie `None` si la touche est inconnue.
    pub fn parse(s: &str) -> Option<Self> {
        let mut sc = Shortcut {
            primary: false,
            shift: false,
            alt: false,
            key: Key::Space,
        };
        let mut key = None;
        for part in s.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "primary" | "ctrl" | "control" | "cmd" | "command" => sc.primary = true,
                "shift" => sc.shift = true,
                "alt" | "option" => sc.alt = true,
                "enter" | "return" => key = Some(Key::Enter),
                "escape" | "esc" => key = Some(Key::Escape),
                "tab" => key = Some(Key::Tab),
                "delete" | "del" => key = Some(Key::Delete),
                "backspace" => key = Some(Key::Backspace),
                "space" => key = Some(Key::Space),
                "left" => key = Some(Key::Left),
                "right" => key = Some(Key::Right),
                "up" => key = Some(Key::Up),
                "down" => key = Some(Key::Down),
                "home" => key = Some(Key::Home),
                "end" => key = Some(Key::End),
                "pageup" => key = Some(Key::PageUp),
                "pagedown" => key = Some(Key::PageDown),
                "insert" | "ins" => key = Some(Key::Insert),
                p if p.len() > 1 && p.starts_with('f') && p[1..].parse::<u8>().is_ok() => {
                    key = Some(Key::F(p[1..].parse().unwrap()))
                }
                p if p.chars().count() == 1 => key = Some(Key::Char(p.chars().next().unwrap())),
                _ => return None,
            }
        }
        sc.key = key?;
        Some(sc)
    }

    /// Notation GTK (`<Control><Shift>p`).
    pub fn to_gtk(&self) -> String {
        let mut s = String::new();
        if self.primary {
            s.push_str("<Control>");
        }
        if self.shift {
            s.push_str("<Shift>");
        }
        if self.alt {
            s.push_str("<Alt>");
        }
        s.push_str(&match self.key {
            Key::Char(c) => match c {
                ',' => "comma".into(),
                '.' => "period".into(),
                '/' => "slash".into(),
                '\\' => "backslash".into(),
                '`' => "grave".into(),
                '-' => "minus".into(),
                '=' => "equal".into(),
                ';' => "semicolon".into(),
                '[' => "bracketleft".into(),
                ']' => "bracketright".into(),
                c => c.to_ascii_lowercase().to_string(),
            },
            Key::F(n) => format!("F{n}"),
            Key::Enter => "Return".into(),
            Key::Escape => "Escape".into(),
            Key::Tab => "Tab".into(),
            Key::Delete => "Delete".into(),
            Key::Backspace => "BackSpace".into(),
            Key::Space => "space".into(),
            Key::Left => "Left".into(),
            Key::Right => "Right".into(),
            Key::Up => "Up".into(),
            Key::Down => "Down".into(),
            Key::Home => "Home".into(),
            Key::End => "End".into(),
            Key::PageUp => "Page_Up".into(),
            Key::PageDown => "Page_Down".into(),
            Key::Insert => "Insert".into(),
        });
        s
    }
}

/// Entrée cliquable d'un menu. Déclenchée, elle remonte
/// `UiEvent::ActionTriggered(fenêtre, id)`.
#[derive(Clone, PartialEq, Debug)]
pub struct MenuItem {
    /// Identifiant renvoyé quand l'entrée est choisie.
    pub id: String,
    /// Texte.
    pub title: String,
    /// Raccourci affiché.
    pub shortcut: Option<Shortcut>,
    /// Peut-on la choisir ?
    pub enabled: bool,
    /// Icône affichée devant le titre (menus contextuels).
    pub icon: Option<StandardIcon>,
    /// Case cochée (`Some`) : entrée à cocher ou choix d'un groupe.
    pub checked: Option<bool>,
    /// Action destructrice (supprimer) : rouge sous GNOME et Windows.
    pub destructive: bool,
}

impl MenuItem {
    /// Entrée active.
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            shortcut: None,
            enabled: true,
            icon: None,
            checked: None,
            destructive: false,
        }
    }
    /// Ajoute une icône.
    pub fn with_icon(mut self, icon: StandardIcon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Fait de l'entrée une case, cochée ou non.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }
    /// Signale une action qui détruit des données.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
    /// Grise l'entrée.
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }
}

impl Menu {
    /// Menu vide.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.into(),
            entries: Vec::new(),
        }
    }
    /// Ajoute une entrée.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(MenuEntry::Item(item));
        self
    }
    /// Ajoute un séparateur.
    pub fn separator(mut self) -> Self {
        self.entries.push(MenuEntry::Separator);
        self
    }
    /// Ajoute un sous-menu.
    pub fn submenu(mut self, m: Menu) -> Self {
        self.entries.push(MenuEntry::Submenu(m));
        self
    }
    /// Toutes les entrées (sous-menus compris).
    pub fn items(&self) -> Vec<&MenuItem> {
        let mut out = Vec::new();
        for e in &self.entries {
            match e {
                MenuEntry::Item(i) => out.push(i),
                MenuEntry::Submenu(m) => out.extend(m.items()),
                MenuEntry::Separator => {}
            }
        }
        out
    }
}

/// Élément d'un menu.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum MenuEntry {
    /// Entrée à choisir.
    Item(MenuItem),
    /// Séparateur.
    Separator,
    /// Sous-menu.
    Submenu(Menu),
}

/// Menu de premier niveau (« Fichier », « Édition »…) ou sous-menu.
#[derive(Clone, PartialEq, Debug)]
pub struct Menu {
    /// Titre, affiché dans la barre de menus ou pour un sous-menu.
    pub title: String,
    /// Entrées, dans l'ordre.
    pub entries: Vec<MenuEntry>,
}

/// Onglet d'un `TabView`.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct TabItem {
    /// Titre.
    pub title: String,
    /// Infobulle.
    pub tooltip: Option<String>,
    /// Icône.
    pub icon: Option<StandardIcon>,
    /// Affiche le bouton de fermeture.
    pub closable: bool,
    /// Document modifié non enregistré (point ou indicateur de l'OS).
    pub modified: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_shortcuts() {
        let s = Shortcut::parse("Primary+Shift+P").unwrap();
        assert!(s.primary && s.shift && !s.alt);
        assert_eq!(s.key, Key::Char('p'));
        assert_eq!(s.to_gtk(), "<Control><Shift>p");
        assert_eq!(Shortcut::parse("F5").unwrap().key, Key::F(5));
        assert_eq!(
            Shortcut::parse("Primary+,").unwrap().to_gtk(),
            "<Control>comma"
        );
        assert!(Shortcut::parse("Primary+Bogus").is_none());
        assert_eq!(
            Shortcut::parse("Primary+Shift+PageDown").unwrap().to_gtk(),
            "<Control><Shift>Page_Down"
        );
        assert_eq!(Shortcut::parse("Primary+Left").unwrap().key, Key::Left);
    }
}
