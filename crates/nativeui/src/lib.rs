//! # NativeUI — API publique
//!
//! Une API inspirée de Qt, rendue avec les widgets **natifs** de chaque OS :
//! GTK 4/libadwaita sous Linux, WinUI 3 sous Windows, AppKit sous macOS.
//! Chaque fenêtre suit les conventions de son système (barre latérale,
//! barre d'outils, recherche, matériaux) sans code spécifique.
//!
//! ```no_run
//! use nativeui::prelude::*;
//!
//! let app = Application::new("com.exemple.bonjour");
//! let window = MainWindow::new();
//! window.set_window_title("Bonjour");
//! window.set_material(Material::Glass); // Liquid Glass / Acrylic / émulation
//!
//! let layout = VBoxLayout::new();
//! let label = Label::new("Cliquez sur le bouton");
//! let button = PushButton::new("Cliquer");
//! layout.add_widget(&label);
//! layout.add_widget(&button);
//! window.set_central_widget(&layout);
//!
//! let clicks = Property::new(0);
//! label.bind(&clicks, |n| format!("{n} clic(s)"));
//! button.clicked().connect(move |_| clicks.update(|n| *n += 1));
//!
//! window.show();
//! app.exec();
//! ```

#![warn(missing_docs)]

mod animation;
mod app;
mod canvas;
mod code_editor;
mod containers;
mod extra;
mod inputs;
mod layout;
mod list_view;
pub mod markdown;
pub mod markup;
pub mod native;
pub mod system;
mod timer;
mod virtual_list;
mod virtual_tree;
mod widget;
mod widgets;
mod workbench;

pub use animation::{durations, Animation, AnimationHandle};
pub use app::{set_accent_color, set_color_scheme, Application};
pub use canvas::{clipboard, Canvas};
pub use code_editor::CodeEditorView;
pub use containers::{Action, Card, MainWindow, ScrollArea, StackedWidget};
pub use extra::{
    set_button_menu, CheckBox, Date, DatePicker, Dialog, Expander, FlowLayout, InfoBar,
    NumberField, Overlay, Popover, Slider, Spinner, TreeView,
};
pub use inputs::{ComboBox, ImageView, ListWidget, SegmentedControl, TextEdit};
pub use layout::{GridLayout, HBoxLayout, VBoxLayout};
pub use list_view::ListView;
pub use markdown::Markdown;
pub use markup::{AnyWidget, View};
pub use nativeui_core::{InlineStyle, StyleError, StyleSheet, StyleValue};
/// Moteur d'édition de [`CodeEditorView`] : commandes, sélections,
/// coloration, thèmes, diagnostics.
pub use nativeui_editor as editor;
pub use timer::Timer;
pub use virtual_list::{RowState, VirtualListView};
pub use virtual_tree::{TreeRow, TreeRowState, VirtualTreeView};
pub use widget::{Widget, WidgetExt};
pub use widgets::{
    Badge, Icon, Label, LineEdit, ProgressBar, PushButton, RichText, Separator, Switch,
};
pub use workbench::{Menu, Splitter, TabWidget};

pub use nativeui_core::{
    batch_channel, bounded_channel, channel, latest_channel, Connection, ListChange, ListModel,
    Material, Property, Receiver, Sender, Signal, TrySendError, MAX_PER_WAKE,
};
pub use nativeui_platform::{
    Align, ButtonStyle, CanvasAppearance, CanvasFont, CanvasMetrics, Capabilities, Color,
    ColorScheme, CursorShape, DrawOp, FontFamily, GlassStyle, Key, KeyEvent, ListItem, Margins,
    Modifiers, MouseButton, NativeMaterial, NavItem, Orientation, Platform, PointerEvent,
    PointerPhase, Preedit, Shortcut, SidebarCollapse, SplitPane, StandardIcon, TabItem, TextStyle,
    Tone, VibrancyKind,
};
// Ajouts : dessin vectoriel, interactions, apparence.
pub use nativeui_platform::{
    Appearance, ButtonRole, ContentButton, Drawing, Easing, FileFilter, FontWeight, ImageData,
    LineCap, LineJoin, Menu as MenuModel, MenuEntry, MenuItem, Paint, Path, PathSeg, Point, Rect,
    StackTransition, Stroke, TextAlign, TextBaseline, TextSpan, TreeItem, WidgetId, APP,
};
#[doc(hidden)]
#[deprecated(since = "1.0.0", note = "remplacé par `Key`")]
pub type KeyCode = Key;
// Capacités, erreurs explicites et cycle de vie (fiche d'évolution, phase 1).
pub use nativeui_platform::{
    unsupported_reports, Capability, CapabilityTier, LifecycleEvent, PlatformError, PlatformResult,
    Support, Unsupported, Validation,
};
// Accessibilité (fiche d'évolution, phase 3).
pub use nativeui_platform::{AccessibleRole, AccessibleState, Politeness};
// Apparence commune à tous les OS (icônes embarquées, polices de l'application).
pub use nativeui_platform::{set_look, IconSet, Look};

/// `use nativeui::prelude::*;` importe tout le nécessaire.
pub mod prelude {
    pub use crate::*;
}
