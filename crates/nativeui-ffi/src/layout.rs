//! Dispositions et conteneurs.

use std::ffi::c_char;

use nativeui::{Card, Expander, FlowLayout, GridLayout, HBoxLayout, Overlay, ScrollArea, SplitPane, Splitter, StackedWidget, TabItem, TabWidget, VBoxLayout, Widget};

use crate::registry::{self, adopt, context, detach, get, register, replace_child, sweep, AnyWidget, Layout, Object};
use crate::status::{err, invalid, pointer, status, NuiStatus, Res, NUI_ERROR_INVALID_ARGUMENT, NUI_ERROR_UNSUPPORTED};
use crate::text::{put, text};
use crate::types::*;

/// Retire un widget de son parent sans le détruire. Sans effet s'il n'en a pas.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_remove_from_parent(widget: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let w = get(widget)?;
        detach(w.0)?;
        sweep(w.0)
    })
}

// ── Dispositions ────────────────────────────────────────────────────────

/// Crée une disposition verticale ou horizontale.
#[no_mangle]
pub extern "C" fn nui_layout_create(direction: NuiOrientation) -> *mut NuiLayout {
    pointer(|| {
        registry::ready()?;
        register(Object::Layout(match orientation(direction)? {
            nativeui::Orientation::Vertical => Layout::Vertical(VBoxLayout::new()),
            nativeui::Orientation::Horizontal => Layout::Horizontal(HBoxLayout::new()),
        }))
    })
}

/// Crée une disposition qui passe à la ligne : autant de colonnes d'au moins
/// `item_width` pixels que la largeur en permet.
#[no_mangle]
pub extern "C" fn nui_layout_create_flow(item_width: i32) -> *mut NuiLayout {
    pointer(|| {
        registry::ready()?;
        let l = FlowLayout::new();
        l.set_item_width(item_width);
        register(Object::Layout(Layout::Flow(l)))
    })
}

/// Crée une superposition : le premier widget est au fond.
#[no_mangle]
pub extern "C" fn nui_layout_create_overlay() -> *mut NuiLayout {
    pointer(|| {
        registry::ready()?;
        register(Object::Layout(Layout::Overlay(Overlay::new())))
    })
}

/// Ajoute un widget à la fin. S'il est déjà ailleurs, il en est retiré.
#[no_mangle]
pub unsafe extern "C" fn nui_layout_add(layout: *mut NuiLayout, child: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (l, child) = (get(layout)?.widget_id(), get(child)?);
        adopt(l, child)?;
        context()?.append(l, child.0);
        Ok(())
    })
}

/// Insère un widget avant la position `index` ; au-delà de la fin : à la fin.
#[no_mangle]
pub unsafe extern "C" fn nui_layout_insert(layout: *mut NuiLayout, index: usize, child: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (l, child) = (get(layout)?.widget_id(), get(child)?);
        adopt(l, child)?;
        context()?.insert(l, child.0, index);
        Ok(())
    })
}

/// Ajoute un espace extensible. Dispositions verticales et horizontales.
#[no_mangle]
pub unsafe extern "C" fn nui_layout_add_stretch(layout: *mut NuiLayout) -> NuiStatus {
    status(|| {
        match get(layout)? {
            Layout::Vertical(l) => l.add_stretch(),
            Layout::Horizontal(l) => l.add_stretch(),
            _ => return only_boxes(),
        }
        Ok(())
    })
}

/// Ajoute un espace fixe, en pixels. Dispositions verticales et horizontales.
#[no_mangle]
pub unsafe extern "C" fn nui_layout_add_spacing(layout: *mut NuiLayout, pixels: i32) -> NuiStatus {
    status(|| {
        match get(layout)? {
            Layout::Vertical(l) => l.add_spacing(pixels),
            Layout::Horizontal(l) => l.add_spacing(pixels),
            _ => return only_boxes(),
        }
        Ok(())
    })
}

fn only_boxes() -> Res<()> {
    err(NUI_ERROR_UNSUPPORTED, "seulement pour une disposition verticale ou horizontale")
}

/// Espace entre les widgets, en pixels. Sans objet pour une superposition.
#[no_mangle]
pub unsafe extern "C" fn nui_layout_set_spacing(layout: *mut NuiLayout, pixels: i32) -> NuiStatus {
    status(|| {
        match get(layout)? {
            Layout::Vertical(l) => l.set_spacing(pixels),
            Layout::Horizontal(l) => l.set_spacing(pixels),
            Layout::Flow(l) => l.set_spacing(pixels),
            Layout::Overlay(_) => return err(NUI_ERROR_UNSUPPORTED, "une superposition n'a pas d'espacement"),
        }
        Ok(())
    })
}

/// Donne la même taille à tous les widgets. Dispositions verticales et
/// horizontales.
#[no_mangle]
pub unsafe extern "C" fn nui_layout_set_homogeneous(layout: *mut NuiLayout, homogeneous: NuiBool) -> NuiStatus {
    status(|| {
        match get(layout)? {
            Layout::Vertical(l) => l.set_homogeneous(homogeneous != 0),
            Layout::Horizontal(l) => l.set_homogeneous(homogeneous != 0),
            _ => return only_boxes(),
        }
        Ok(())
    })
}

/// Nombre de widgets, espaces compris.
#[no_mangle]
pub unsafe extern "C" fn nui_layout_count(layout: *mut NuiLayout, result: *mut usize) -> NuiStatus {
    status(|| {
        let l = get(layout)?;
        put(result, || Ok(context()?.children(l.widget_id()).len()))
    })
}

/// Détruit tous les widgets de la disposition.
#[no_mangle]
pub unsafe extern "C" fn nui_layout_clear(layout: *mut NuiLayout) -> NuiStatus {
    status(|| clear(get(layout)?.widget_id()))
}

fn clear(parent: nativeui::WidgetId) -> Res<()> {
    let c = context()?;
    for w in c.children(parent) {
        c.destroy(w);
    }
    Ok(())
}

// ── Grille ──────────────────────────────────────────────────────────────

/// Crée une grille.
#[no_mangle]
pub extern "C" fn nui_grid_create() -> *mut NuiGrid {
    pointer(|| {
        registry::ready()?;
        register(Object::Grid(GridLayout::new()))
    })
}

/// Place un widget sur une ou plusieurs cases, comptées depuis 0. Pour en
/// déplacer un, l'appeler de nouveau.
#[no_mangle]
pub unsafe extern "C" fn nui_grid_set(
    grid: *mut NuiGrid,
    child: *mut NuiWidget,
    row: i32,
    column: i32,
    row_span: i32,
    column_span: i32,
) -> NuiStatus {
    status(|| {
        let (g, child) = (get(grid)?, get(child)?);
        if row < 0 || column < 0 || row_span < 1 || column_span < 1 {
            return invalid(format!("case ({row}, {column}), étendue ({row_span}, {column_span})"));
        }
        if context()?.children(g.widget_id()).contains(&child.0) {
            g.set_cell(&child, row, column, row_span, column_span);
        } else {
            adopt(g.widget_id(), child)?;
            g.add_widget_span(&child, row, column, row_span, column_span);
        }
        Ok(())
    })
}

/// Espace entre les lignes et entre les colonnes, en pixels.
#[no_mangle]
pub unsafe extern "C" fn nui_grid_set_spacing(grid: *mut NuiGrid, rows: i32, columns: i32) -> NuiStatus {
    status(|| {
        let g = get(grid)?;
        g.set_vertical_spacing(rows);
        g.set_horizontal_spacing(columns);
        Ok(())
    })
}

/// Détruit tous les widgets de la grille.
#[no_mangle]
pub unsafe extern "C" fn nui_grid_clear(grid: *mut NuiGrid) -> NuiStatus {
    status(|| clear(get(grid)?.widget_id()))
}

// ── Conteneurs à un seul enfant ─────────────────────────────────────────

/// Crée une carte.
#[no_mangle]
pub extern "C" fn nui_card_create() -> *mut NuiCard {
    pointer(|| {
        registry::ready()?;
        register(Object::Card(Card::new()))
    })
}

/// Place le contenu, à la place du précédent.
#[no_mangle]
pub unsafe extern "C" fn nui_card_set_child(card: *mut NuiCard, child: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (c, child) = (get(card)?, get(child)?);
        replace_child(c.widget_id(), child, |w| c.set_widget(w))
    })
}

/// Marge intérieure, en pixels.
#[no_mangle]
pub unsafe extern "C" fn nui_card_set_padding(card: *mut NuiCard, pixels: i32) -> NuiStatus {
    status(|| {
        get(card)?.set_padding(pixels);
        Ok(())
    })
}

/// Crée une zone défilante.
#[no_mangle]
pub extern "C" fn nui_scroll_area_create() -> *mut NuiScrollArea {
    pointer(|| {
        registry::ready()?;
        register(Object::ScrollArea(ScrollArea::new()))
    })
}

/// Place le contenu, à la place du précédent.
#[no_mangle]
pub unsafe extern "C" fn nui_scroll_area_set_child(area: *mut NuiScrollArea, child: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (a, child) = (get(area)?, get(child)?);
        replace_child(a.widget_id(), child, |w| a.set_widget(w))
    })
}

/// Fait défiler jusqu'à `offset` pixels du haut.
#[no_mangle]
pub unsafe extern "C" fn nui_scroll_area_scroll_to(area: *mut NuiScrollArea, offset: f64) -> NuiStatus {
    status(|| {
        get(area)?.scroll_to(offset);
        Ok(())
    })
}

/// Suit la fin du contenu quand il grandit (journal).
#[no_mangle]
pub unsafe extern "C" fn nui_scroll_area_set_follow_end(area: *mut NuiScrollArea, follow: NuiBool) -> NuiStatus {
    status(|| {
        get(area)?.set_follow_end(follow != 0);
        Ok(())
    })
}

/// Crée une section dépliée.
#[no_mangle]
pub unsafe extern "C" fn nui_expander_create(title: *const c_char) -> *mut NuiExpander {
    pointer(|| {
        registry::ready()?;
        register(Object::Expander(Expander::new(&text(title, "title")?)))
    })
}

/// Place le contenu, à la place du précédent.
#[no_mangle]
pub unsafe extern "C" fn nui_expander_set_child(expander: *mut NuiExpander, child: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (e, child) = (get(expander)?, get(child)?);
        replace_child(e.widget_id(), child, |w| e.set_widget(w))
    })
}

/// Déplie ou replie.
#[no_mangle]
pub unsafe extern "C" fn nui_expander_set_expanded(expander: *mut NuiExpander, expanded: NuiBool) -> NuiStatus {
    status(|| {
        get(expander)?.set_expanded(expanded != 0);
        Ok(())
    })
}

/// La section est-elle dépliée ?
#[no_mangle]
pub unsafe extern "C" fn nui_expander_is_expanded(expander: *mut NuiExpander, result: *mut NuiBool) -> NuiStatus {
    status(|| {
        let e = get(expander)?;
        put(result, || Ok(e.is_expanded().into()))
    })
}

// ── Pile et onglets ─────────────────────────────────────────────────────

/// Crée une pile de pages.
#[no_mangle]
pub extern "C" fn nui_stack_create() -> *mut NuiStack {
    pointer(|| {
        registry::ready()?;
        register(Object::Stack(StackedWidget::new()))
    })
}

/// Ajoute une page à la fin ; la première s'affiche.
#[no_mangle]
pub unsafe extern "C" fn nui_stack_add(stack: *mut NuiStack, page: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (s, page) = (get(stack)?, get(page)?);
        adopt(s.widget_id(), page)?;
        s.add_widget(&page);
        Ok(())
    })
}

/// Affiche une page.
#[no_mangle]
pub unsafe extern "C" fn nui_stack_set_current(stack: *mut NuiStack, index: usize) -> NuiStatus {
    status(|| {
        let s = get(stack)?;
        if index >= s.count() {
            return invalid(format!("page {index} sur {}", s.count()));
        }
        s.set_current_index(index);
        Ok(())
    })
}

/// Position de la page affichée, `NUI_NO_INDEX` si la pile est vide.
#[no_mangle]
pub unsafe extern "C" fn nui_stack_current(stack: *mut NuiStack, result: *mut i64) -> NuiStatus {
    status(|| {
        let s = get(stack)?;
        put(result, || Ok(from_index((s.count() > 0).then(|| s.current_index()))))
    })
}

/// Crée des onglets.
#[no_mangle]
pub extern "C" fn nui_tabs_create() -> *mut NuiTabs {
    pointer(|| {
        registry::ready()?;
        register(Object::Tabs(TabWidget::new()))
    })
}

/// Ajoute un onglet à la fin. Le bouton de fermeture n'enlève rien : il émet
/// `NUI_EVENT_TAB_CLOSE_REQUESTED`.
#[no_mangle]
pub unsafe extern "C" fn nui_tabs_add(tabs: *mut NuiTabs, page: *mut NuiWidget, title: *const c_char, icon_name: *const c_char, closable: NuiBool) -> NuiStatus {
    status(|| {
        let (t, page) = (get(tabs)?, get(page)?);
        let item = TabItem { title: text(title, "title")?, icon: icon(icon_name)?, closable: closable != 0, ..Default::default() };
        adopt(t.widget_id(), page)?;
        t.insert_tab(usize::MAX, &page, item);
        Ok(())
    })
}

/// Retire un onglet ; sa page n'est pas détruite.
#[no_mangle]
pub unsafe extern "C" fn nui_tabs_remove(tabs: *mut NuiTabs, index: usize) -> NuiStatus {
    status(|| {
        let t = tab(tabs, index)?;
        let page = context()?.children(t.widget_id()).get(index).copied();
        t.remove_tab(index);
        page.map_or(Ok(()), sweep)
    })
}

fn tab(tabs: *mut NuiTabs, index: usize) -> Res<TabWidget> {
    let t = get(tabs)?;
    if index >= t.count() {
        return invalid(format!("onglet {index} sur {}", t.count()));
    }
    Ok(t)
}

/// Change le titre d'un onglet.
#[no_mangle]
pub unsafe extern "C" fn nui_tabs_set_title(tabs: *mut NuiTabs, index: usize, title: *const c_char) -> NuiStatus {
    status(|| {
        tab(tabs, index)?.set_tab_title(index, &text(title, "title")?);
        Ok(())
    })
}

/// Marque un onglet comme modifié, pas encore enregistré.
#[no_mangle]
pub unsafe extern "C" fn nui_tabs_set_modified(tabs: *mut NuiTabs, index: usize, modified: NuiBool) -> NuiStatus {
    status(|| {
        tab(tabs, index)?.set_tab_modified(index, modified != 0);
        Ok(())
    })
}

/// Affiche un onglet.
#[no_mangle]
pub unsafe extern "C" fn nui_tabs_set_current(tabs: *mut NuiTabs, index: usize) -> NuiStatus {
    status(|| {
        tab(tabs, index)?.set_current_index(index);
        Ok(())
    })
}

/// Position de l'onglet affiché, `NUI_NO_INDEX` s'il n'y en a pas.
#[no_mangle]
pub unsafe extern "C" fn nui_tabs_current(tabs: *mut NuiTabs, result: *mut i64) -> NuiStatus {
    status(|| {
        let t = get(tabs)?;
        put(result, || Ok(from_index(t.current_index())))
    })
}

/// Nombre d'onglets.
#[no_mangle]
pub unsafe extern "C" fn nui_tabs_count(tabs: *mut NuiTabs, result: *mut usize) -> NuiStatus {
    status(|| {
        let t = get(tabs)?;
        put(result, || Ok(t.count()))
    })
}

// ── Volets ──────────────────────────────────────────────────────────────

/// Crée deux volets séparés par une poignée.
#[no_mangle]
pub unsafe extern "C" fn nui_splitter_create(direction: NuiOrientation, start: *mut NuiWidget, end: *mut NuiWidget) -> *mut NuiSplitter {
    pointer(|| {
        let (start, end) = (get(start)?, get(end)?);
        if start.0 == end.0 {
            return err(NUI_ERROR_INVALID_ARGUMENT, "le même widget dans les deux volets");
        }
        let s = Splitter::new(orientation(direction)?);
        let put = |w: AnyWidget| adopt(s.widget_id(), w);
        if let Err(e) = put(start).and_then(|()| put(end)) {
            context()?.destroy(s.widget_id());
            return Err(e);
        }
        s.set_start(&start);
        s.set_end(&end);
        register(Object::Splitter(s))
    })
}

/// Taille du volet gardé, en pixels. `keep_end` : c'est le second volet qui
/// garde sa taille quand la place change ; sinon le premier.
#[no_mangle]
pub unsafe extern "C" fn nui_splitter_set_position(splitter: *mut NuiSplitter, pixels: i32, keep_end: NuiBool) -> NuiStatus {
    status(|| {
        let s = get(splitter)?;
        s.set_keep(if keep_end != 0 { SplitPane::End } else { SplitPane::Start });
        s.set_position(pixels);
        Ok(())
    })
}

/// Dernière taille connue du volet gardé, -1 si elle est inconnue.
#[no_mangle]
pub unsafe extern "C" fn nui_splitter_position(splitter: *mut NuiSplitter, result: *mut i32) -> NuiStatus {
    status(|| {
        let s = get(splitter)?;
        put(result, || Ok(s.position()))
    })
}
