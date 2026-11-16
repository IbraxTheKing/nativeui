//! Icônes portables : le développeur choisit une icône **sémantique**, chaque
//! backend la traduit dans le jeu d'icônes du système
//! (Adwaita symbolic, SF Symbols, Segoe Fluent Icons).

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StandardIcon {
    Home,
    Dashboard,
    Server,
    Computer,
    Network,
    Wifi,
    Storage,
    Memory,
    Activity,
    /// Jauge de performance (processeur, charge).
    Performance,
    Shield,
    Bell,
    Warning,
    Error,
    Info,
    Success,
    Settings,
    Search,
    Add,
    Edit,
    Delete,
    Refresh,
    User,
    Save,
    Play,
    Folder,
    Code,
    Page,
    ArrowUp,
    ArrowDown,
}

impl StandardIcon {
    /// Nom Adwaita (GTK).
    pub fn freedesktop_name(self) -> &'static str {
        use StandardIcon::*;
        match self {
            Home => "user-home-symbolic",
            Dashboard => "view-grid-symbolic",
            Server => "network-server-symbolic",
            Computer => "computer-symbolic",
            Network => "network-wired-symbolic",
            Wifi => "network-wireless-symbolic",
            Storage => "drive-harddisk-symbolic",
            Memory => "media-flash-symbolic",
            Activity => "network-transmit-receive-symbolic",
            Performance => "power-profile-performance-symbolic",
            Shield => "security-high-symbolic",
            Bell => "preferences-system-notifications-symbolic",
            Warning => "dialog-warning-symbolic",
            Error => "dialog-error-symbolic",
            Info => "dialog-information-symbolic",
            Success => "emblem-ok-symbolic",
            Settings => "emblem-system-symbolic",
            Search => "system-search-symbolic",
            Add => "list-add-symbolic",
            Edit => "document-edit-symbolic",
            Delete => "user-trash-symbolic",
            Refresh => "view-refresh-symbolic",
            User => "avatar-default-symbolic",
            Save => "document-save-symbolic",
            Play => "media-playback-start-symbolic",
            Folder => "folder-symbolic",
            Code => "utilities-terminal-symbolic",
            Page => "document-new-symbolic",
            ArrowUp => "go-up-symbolic",
            ArrowDown => "go-down-symbolic",
        }
    }

    /// Nom SF Symbols (macOS).
    pub fn sf_symbol(self) -> &'static str {
        use StandardIcon::*;
        match self {
            Home => "house",
            Dashboard => "square.grid.2x2",
            Server => "server.rack",
            Computer => "desktopcomputer",
            Network => "network",
            Wifi => "wifi",
            Storage => "internaldrive",
            Memory => "memorychip",
            Activity => "waveform.path.ecg",
            Performance => "gauge.with.dots.needle.67percent",
            Shield => "checkmark.shield",
            Bell => "bell",
            Warning => "exclamationmark.triangle",
            Error => "xmark.octagon",
            Info => "info.circle",
            Success => "checkmark.circle",
            Settings => "gearshape",
            Search => "magnifyingglass",
            Add => "plus",
            Edit => "pencil",
            Delete => "trash",
            Refresh => "arrow.clockwise",
            User => "person.crop.circle",
            Save => "square.and.arrow.down",
            Play => "play.fill",
            Folder => "folder",
            Code => "chevron.left.forwardslash.chevron.right",
            Page => "doc.badge.plus",
            ArrowUp => "arrow.up",
            ArrowDown => "arrow.down",
        }
    }

    /// Glyphe Segoe Fluent Icons (Windows 11).
    pub fn segoe_fluent_glyph(self) -> char {
        use StandardIcon::*;
        match self {
            Home => '\u{E80F}',
            Dashboard => '\u{F0E2}',
            Server => '\u{E968}',
            Computer => '\u{E7F8}',
            Network => '\u{E839}',
            Wifi => '\u{E701}',
            Storage => '\u{EDA2}',
            Memory => '\u{EEA1}',
            Activity => '\u{E9D9}',
            Performance => '\u{EC4A}',
            Shield => '\u{EA18}',
            Bell => '\u{EA8F}',
            Warning => '\u{E7BA}',
            Error => '\u{EA39}',
            Info => '\u{E946}',
            Success => '\u{E73E}',
            Settings => '\u{E713}',
            Search => '\u{E721}',
            Add => '\u{E710}',
            Edit => '\u{E70F}',
            Delete => '\u{E74D}',
            Refresh => '\u{E72C}',
            User => '\u{E77B}',
            Save => '\u{E74E}',
            Play => '\u{E768}',
            Folder => '\u{E8B7}',
            Code => '\u{E943}',
            Page => '\u{E8A5}',
            ArrowUp => '\u{E74A}',
            ArrowDown => '\u{E74B}',
        }
    }
}
