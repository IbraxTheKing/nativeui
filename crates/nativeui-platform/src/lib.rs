//! # nativeui-platform — couche contrats
//!
//! Cette crate ne contient **aucune logique** : uniquement les types échangés
//! entre la couche métier (`nativeui-core`) et la couche d'accès natif
//! (`nativeui-backend-*`).
//!
//! ```text
//!   nativeui (API Qt-like)
//!        │
//!   nativeui-core (métier) ──► Mutation ──►  Backend (GTK4 / WinUI / AppKit)
//!        ▲                                      │
//!        └─────────────── UiEvent ◄─────────────┘
//! ```
//!
//! Le métier ne connaît que le trait [`Backend`]. Chaque backend ne connaît
//! que les DTO de ce module. Les deux côtés évoluent indépendamment.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod accessibility;
mod backend;
mod canvas;
mod capabilities;
mod diagnostics;
mod dialog;
mod drawing;
mod event;
mod icon;
mod interaction;
mod look;
mod material;
mod menu;
mod mobile;
mod mutation;
mod navigation;
mod services;
mod splice;
pub mod support;
mod types;

pub use accessibility::{AccessibleInfo, AccessibleRole, AccessibleState, Politeness};
pub use backend::{Backend, Dispatcher, EventSink, TimerToken};
pub use canvas::{
    CanvasAppearance, CanvasFont, CanvasMetrics, CursorShape, DrawOp, FontFamily, KeyEvent, Modifiers, MouseButton, PointerEvent, PointerPhase, Preedit,
};
pub use capabilities::{Capabilities, OsVersion, Platform};
pub use diagnostics::{prop_name, report_unsupported, report_unsupported_capability, report_unhandled, report_unsupported_prop, strict_mode, unsupported_reports};
pub use mobile::{Insets, KeyboardHint, KeyboardInput, ReturnKey, OrientationLock, Permission, PermissionStatus, ScreenMetrics, ScreenOrientation, TouchEvent, TouchPhase};
pub use services::{GlobalShortcutToken, Screen, ShareContent, SystemInfo};
pub use splice::Splice;
pub use support::{Capability, CapabilityTier, PlatformError, PlatformResult, Support, Unsupported, Validation};
pub use drawing::{Drawing, FontWeight, LineCap, LineJoin, Paint, Path, PathSeg, Point, Rect, Stroke, TextAlign, TextBaseline};
pub use dialog::{ButtonRole, Dialog, DialogButton, DialogInput, DialogKind, DialogResponse, FileDialog, FileDialogMode};
pub use event::{LifecycleEvent, UiEvent, APP};
pub use icon::{StandardIcon, ICON_FONT, ICON_FONT_FAMILY};
pub use look::{app_fonts, font_family_name, icon_set, look, set_look, IconSet, Look};
pub use interaction::{Appearance, ContentButton, Easing, FileFilter, StackTransition, SwipeDirection, SwipePages, TreeItem};
pub use material::{GlassStyle, NativeMaterial, VibrancyKind};
pub use menu::{Key, Menu, MenuEntry, MenuItem, Shortcut, TabItem};
pub use mutation::{ImageData, ListItem, Mutation, Prop, SplitPane, TextSpan, WidgetKind};
pub use navigation::{ActionRole, NavItem, SidebarCollapse, ToolbarAction};
pub use types::{
    Align, ButtonStyle, Color, ColorScheme, Margins, Orientation, Size, TextStyle, Tone, WidgetId,
};
