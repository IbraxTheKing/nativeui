//! Mise en page : chaque `Box` est une `Grid` d'une ligne ou d'une colonne,
//! pistes `*` pour les enfants qui s'étendent (modèle remplir / étendre /
//! aligner du contrat).

use super::*;

// ── Mise en page ────────────────────────────────────────────────────────

/// Expansion effective (explicite, sinon héritée des enfants comme GTK).
pub(crate) fn expands(entries: &HashMap<WidgetId, Entry>, id: WidgetId, horizontal: bool) -> bool {
    let Some(e) = entries.get(&id) else {
        return false;
    };
    let own = if horizontal {
        e.hints.hexpand
    } else {
        e.hints.vexpand
    };
    match own {
        Some(v) => v,
        None => e.children.iter().any(|c| expands(entries, *c, horizontal)),
    }
}

/// Recalcule la mise en page de `id` puis de ses ancêtres (l'expansion
/// d'un enfant peut changer celle de tous ses parents).
pub(crate) fn relayout_from(
    entries: &HashMap<WidgetId, Entry>,
    mut id: Option<WidgetId>,
) -> Result<()> {
    while let Some(i) = id {
        layout(entries, i)?;
        id = entries.get(&i).and_then(|e| e.parent);
    }
    Ok(())
}

pub(crate) fn layout_one(entries: &HashMap<WidgetId, Entry>, id: WidgetId) -> Result<()> {
    layout(entries, id)
}

pub(crate) fn tracks(len: impl Iterator<Item = GridLength>, rows: bool, grid: &Grid) -> Result<()> {
    let g = grid.cast::<IGrid>()?;
    if rows {
        let v: IVector<RowDefinition> = g.RowDefinitions()?.cast()?;
        v.Clear()?;
        for l in len {
            let d = RowDefinition::new()?;
            d.cast::<IRowDefinition>()?.SetHeight(l)?;
            v.Append(&d)?;
        }
    } else {
        let v: IVector<ColumnDefinition> = g.ColumnDefinitions()?.cast()?;
        v.Clear()?;
        for l in len {
            let d = ColumnDefinition::new()?;
            d.cast::<IColumnDefinition>()?.SetWidth(l)?;
            v.Append(&d)?;
        }
    }
    Ok(())
}

pub(crate) fn layout(entries: &HashMap<WidgetId, Entry>, id: WidgetId) -> Result<()> {
    let Some(e) = entries.get(&id) else {
        return Ok(());
    };
    // La pile de pages n'a pas de grille hôte : son contenu est la page courante.
    if e.kind == WidgetKind::Stack {
        let cc = e.element.cast::<IContentControl>()?;
        let page = e
            .children
            .get(e.current_page)
            .and_then(|c| entries.get(c))
            .map(|ce| ce.element.clone());
        let current = cc.Content().ok();
        match (&page, &current) {
            // Même page : ne pas rejouer la transition.
            (Some(p), Some(c)) if xaml::same(p, c) => {}
            (Some(p), _) => cc.SetContent(p)?,
            (None, Some(_)) => cc.SetContent(None::<&IInspectable>)?,
            (None, None) => {}
        }
        return Ok(());
    }
    let Some(host) = &e.host else { return Ok(()) };
    match e.kind {
        WidgetKind::Box(_) | WidgetKind::Card => {
            let horizontal = e.orientation == Orientation::Horizontal;
            // Les enfants masqués partagent la piste d'un voisin visible :
            // l'espacement de la grille ne s'applique qu'entre enfants
            // affichés (comme GTK et AppKit).
            let shown: Vec<bool> = e
                .children
                .iter()
                .map(|c| {
                    entries
                        .get(c)
                        .and_then(|ce| xaml::ui(&ce.element).and_then(|u| u.Visibility()).ok())
                        .map(|v| v == Visibility::Visible)
                        .unwrap_or(true)
                })
                .collect();
            let mut slots = Vec::with_capacity(e.children.len());
            let mut next = 0i32;
            for s in &shown {
                slots.push(if *s { next } else { 0 });
                if *s {
                    next += 1;
                }
            }
            let main: Vec<GridLength> = e
                .children
                .iter()
                .zip(shown.iter())
                .filter(|(_, s)| **s)
                .map(|(c, _)| c)
                .map(|c| {
                    if e.homogeneous || expands(entries, *c, horizontal) {
                        xaml::star(1.0)
                    } else {
                        xaml::auto()
                    }
                })
                .collect();
            let main = if main.is_empty() { vec![xaml::auto()] } else { main };
            tracks(main.into_iter(), !horizontal, host)?;
            tracks(std::iter::once(xaml::star(1.0)), horizontal, host)?;
            for (i, c) in e.children.iter().enumerate() {
                let Some(ce) = entries.get(c) else { continue };
                let slot = slots[i];
                let (row, col) = if horizontal { (0, slot) } else { (slot, 0) };
                Grid::SetRow(&ce.element.cast::<FrameworkElement>()?, row)?;
                Grid::SetColumn(&ce.element.cast::<FrameworkElement>()?, col)?;
                Grid::SetRowSpan(&ce.element.cast::<FrameworkElement>()?, 1)?;
                Grid::SetColumnSpan(&ce.element.cast::<FrameworkElement>()?, 1)?;
            }
        }
        WidgetKind::Grid => {
            let (mut rows, mut cols) = (1usize, 1usize);
            for c in &e.children {
                if let Some(ce) = entries.get(c) {
                    let (r, col, rs, cs) = ce.hints.cell;
                    rows = rows.max((r + rs) as usize);
                    cols = cols.max((col + cs) as usize);
                }
            }
            let mut col_star = vec![e.homogeneous; cols];
            let mut row_star = vec![e.homogeneous; rows];
            for c in &e.children {
                if let Some(ce) = entries.get(c) {
                    let (r, col, rs, cs) = ce.hints.cell;
                    if expands(entries, *c, true) {
                        for s in &mut col_star[col as usize..(col + cs) as usize] {
                            *s = true;
                        }
                    }
                    if expands(entries, *c, false) {
                        for s in &mut row_star[r as usize..(r + rs) as usize] {
                            *s = true;
                        }
                    }
                }
            }
            let len = |s: &bool| if *s { xaml::star(1.0) } else { xaml::auto() };
            tracks(row_star.iter().map(len), true, host)?;
            tracks(col_star.iter().map(len), false, host)?;
            for c in &e.children {
                if let Some(ce) = entries.get(c) {
                    let (r, col, rs, cs) = ce.hints.cell;
                    Grid::SetRow(&ce.element.cast::<FrameworkElement>()?, r)?;
                    Grid::SetColumn(&ce.element.cast::<FrameworkElement>()?, col)?;
                    Grid::SetRowSpan(&ce.element.cast::<FrameworkElement>()?, rs)?;
                    Grid::SetColumnSpan(&ce.element.cast::<FrameworkElement>()?, cs)?;
                }
            }
        }
        WidgetKind::Flow => {
            let list: Vec<UIElement> = e.children.iter().filter_map(|c| entries.get(c)).map(|c| c.element.clone()).collect();
            crate::extra::flow_children(e, list);
        }
        WidgetKind::Splitter(_) => {
            let horizontal = e.orientation == Orientation::Horizontal;
            for (i, c) in e.children.iter().take(2).enumerate() {
                let Some(ce) = entries.get(c) else { continue };
                let f = ce.element.cast::<FrameworkElement>()?;
                let slot = if i == 0 { 0 } else { 2 };
                Grid::SetRow(&f, if horizontal { 0 } else { slot })?;
                Grid::SetColumn(&f, if horizontal { slot } else { 0 })?;
                Grid::SetRowSpan(&f, 1)?;
                Grid::SetColumnSpan(&f, 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}
