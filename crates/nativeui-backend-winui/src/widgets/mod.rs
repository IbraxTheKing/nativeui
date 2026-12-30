//! Création des contrôles WinUI, application des propriétés et mise en page
//! (modèle remplir / étendre / aligner du contrat NativeUI).
//!
//! Les changements programmatiques n'émettent pas d'événement : les
//! gestionnaires ignorent ce qui arrive pendant `apply`, et l'écho
//! **asynchrone** de `TextBox.TextChanged` est filtré par la dernière valeur
//! écrite (`ECHO`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows_collections::IVector;
use windows_core::{EventRevoker, IInspectable, Interface, Result};

use nativeui_platform::{
    Align, ButtonStyle, ImageData, ListItem, NativeMaterial, Orientation, Prop, TextStyle, Tone,
    UiEvent, WidgetId, WidgetKind,
};

use crate::bindings::*;
use crate::window::WinWindow;
use crate::{emit, style, workbench, xaml};

thread_local! {
    /// Dernier texte écrit par programme, par widget.
    static ECHO: RefCell<HashMap<WidgetId, String>> = RefCell::new(HashMap::new());
}

mod create;
mod layout;
mod lists;
mod props;

pub(crate) use create::*;
pub(crate) use layout::*;
pub(crate) use lists::*;
pub(crate) use props::*;

fn remember_echo(id: WidgetId, text: &str) {
    ECHO.with(|e| e.borrow_mut().insert(id, text.to_string()));
}

/// Vrai si `text` est l'écho d'une écriture programmatique (consommé).
fn is_echo(id: WidgetId, text: &str) -> bool {
    ECHO.with(|e| {
        let mut e = e.borrow_mut();
        if e.get(&id).map(|t| t == text).unwrap_or(false) {
            e.remove(&id);
            true
        } else {
            false
        }
    })
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Hints {
    /// `None` : calculé d'après les enfants (comme `hexpand-set` de GTK).
    pub hexpand: Option<bool>,
    pub vexpand: Option<bool>,
    pub halign: Align,
    pub valign: Align,
    /// (ligne, colonne, lignes couvertes, colonnes couvertes)
    pub cell: (i32, i32, i32, i32),
}

pub(crate) struct Entry {
    pub kind: WidgetKind,
    /// Élément inséré chez le parent.
    pub element: UIElement,
    /// Grille qui reçoit les enfants (Box, Card, Grid, Stack).
    pub host: Option<Grid>,
    pub scroll: Option<ScrollViewer>,
    pub window: Option<Rc<WinWindow>>,
    pub parent: Option<WidgetId>,
    pub children: Vec<WidgetId>,
    pub hints: Hints,
    pub orientation: Orientation,
    pub homogeneous: bool,
    pub current_page: usize,
    text_style: TextStyle,
    tone: Tone,
    button_style: ButtonStyle,
    checked: bool,
    /// Icône et libellé d'un bouton, texte d'un badge.
    icon: Option<FontIcon>,
    label: Option<TextBlock>,
    /// Volet scindé : volet gardé et taille (partagés avec la poignée).
    pub split: Option<workbench::SplitInfo>,
    /// Onglets d'un `TabView`, dans l'ordre des enfants.
    pub tab_items: Vec<TabViewItem>,
    /// Surface dessinée (`WidgetKind::Canvas`).
    pub canvas: Option<std::rc::Rc<crate::canvas::WinCanvas>>,
    /// Glisser-déposer installé, suivi de la fin installé.
    drops: bool,
    /// Fichiers à glisser vers une autre application.
    drag_files: Option<crate::dnd::DragFiles>,
    follows: bool,
    /// `Prop::ReportViewport` installé.
    reports_viewport: bool,
    /// Dernier `Prop::ScrollOffset` demandé.
    pub(crate) scroll_target: Option<f64>,
    pub(crate) _revokers: Vec<EventRevoker>,
    /// Identifiant du widget (renseigné à la création).
    pub(crate) self_id: WidgetId,
    /// Widgets ajoutés (`extra.rs`).
    pub(crate) extra: Option<crate::extra::Extra>,
    /// Menu contextuel natif et menu d'un bouton.
    pub(crate) context: Option<nativeui_platform::Menu>,
    context_hooked: bool,
    pub(crate) button_menu: Option<nativeui_platform::Menu>,
    clickable: bool,
    /// Fond choisi par l'application (`Prop::Background`).
    painted: bool,
    /// Origine des mises à l'échelle (fraction de la taille).
    origin: (f64, f64),
    /// Texte riche : retour à la ligne et sélection (le `TextBlock` est
    /// recréé à chaque contenu).
    rich_wrap: bool,
    rich_selectable: bool,
}

impl Entry {
    pub(crate) fn new(kind: WidgetKind, element: impl Interface) -> Result<Self> {
        Ok(Self {
            kind,
            element: element.cast()?,
            host: None,
            scroll: None,
            window: None,
            parent: None,
            children: Vec::new(),
            hints: Hints {
                cell: (0, 0, 1, 1),
                ..Default::default()
            },
            orientation: Orientation::Vertical,
            homogeneous: false,
            current_page: 0,
            text_style: TextStyle::Body,
            tone: Tone::Neutral,
            button_style: ButtonStyle::Standard,
            checked: false,
            icon: None,
            label: None,
            split: None,
            tab_items: Vec::new(),
            canvas: None,
            drops: false,
            drag_files: None,
            follows: false,
            reports_viewport: false,
            scroll_target: None,
            _revokers: Vec::new(),
            self_id: WidgetId(0),
            extra: None,
            context: None,
            context_hooked: false,
            button_menu: None,
            clickable: false,
            painted: false,
            origin: (0.5, 0.5),
            rich_wrap: true,
            rich_selectable: true,
        })
    }

    pub fn window(w: Rc<WinWindow>) -> Result<Self> {
        let mut e = Self::new(WidgetKind::Window, w.root().clone())?;
        e.window = Some(w);
        Ok(e)
    }
}

/// Conséquence d'une propriété sur la mise en page.
pub(crate) enum Effect {
    None,
    RelayoutSelf,
    RelayoutParent,
    /// Visibilité changée : si le parent est un volet scindé, ses pistes suivent.
    ResizeSplit,
}
