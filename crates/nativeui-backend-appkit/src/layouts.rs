//! Arbre des vues et mise en page Auto Layout : insertion, retrait,
//! destruction, remplissage.

use super::*;

impl AppKitBackend {
    // ── Mise en page ─────────────────────────────────────────────────────

    pub(crate) fn refill(&self, child: WidgetId) {
        let parent = self.entries.borrow().get(&child).and_then(|e| e.parent);
        if let Some(p) = parent {
            self.apply_fill(p, child);
        }
    }

    /// Traduit remplir/étendre/aligner en contraintes Auto Layout.
    pub(crate) fn apply_fill(&self, parent: WidgetId, child: WidgetId) {
        let mut entries = self.entries.borrow_mut();
        let Some(p) = entries.get(&parent) else {
            return;
        };
        let Some(stack) = p.stack().map(|s| s.retain()) else {
            return;
        };
        let ins = p.insets;
        let Some(c) = entries.get_mut(&child) else {
            return;
        };
        deactivate(&c.parent_constraints);
        let v = c.view.clone();
        let h = c.hints;
        let spacer = c.kind == WidgetKind::Spacer;
        let container = is_container(c.kind);
        let mut cons = Vec::new();
        if stack.orientation() == NSUserInterfaceLayoutOrientation::Vertical {
            match h.halign {
                Align::Fill => cons.push(v.widthAnchor().constraintEqualToAnchor_constant(
                    &stack.widthAnchor(),
                    -((ins.left + ins.right) as f64),
                )),
                Align::Start => cons.push(
                    v.leadingAnchor()
                        .constraintEqualToAnchor_constant(&stack.leadingAnchor(), ins.left as f64),
                ),
                Align::End => cons.push(v.trailingAnchor().constraintEqualToAnchor_constant(
                    &stack.trailingAnchor(),
                    -(ins.right as f64),
                )),
                Align::Center => {}
            }
            let hug = if h.vexpand || spacer {
                HUG_LOW
            } else {
                HUG_HIGH
            };
            v.setContentHuggingPriority_forOrientation(
                hug,
                NSLayoutConstraintOrientation::Vertical,
            );
        } else {
            match h.valign {
                Align::Fill if container => {
                    cons.push(v.heightAnchor().constraintEqualToAnchor_constant(
                        &stack.heightAnchor(),
                        -((ins.top + ins.bottom) as f64),
                    ))
                }
                Align::Start => cons.push(
                    v.topAnchor()
                        .constraintEqualToAnchor_constant(&stack.topAnchor(), ins.top as f64),
                ),
                Align::End => {
                    cons.push(v.bottomAnchor().constraintEqualToAnchor_constant(
                        &stack.bottomAnchor(),
                        -(ins.bottom as f64),
                    ))
                }
                _ => {}
            }
            let hug = if h.hexpand || spacer {
                HUG_LOW
            } else {
                HUG_HIGH
            };
            v.setContentHuggingPriority_forOrientation(
                hug,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        c.parent_constraints = activate(cons);
    }

    pub(crate) fn insert(&self, parent: WidgetId, child: WidgetId, index: usize) {
        let (pkind, host, win, cview, cell) = {
            let entries = self.entries.borrow();
            let (Some(p), Some(c)) = (entries.get(&parent), entries.get(&child)) else {
                return;
            };
            (
                p.kind,
                p.host.clone(),
                p.window.clone(),
                c.view.clone(),
                c.hints.cell,
            )
        };
        {
            let mut entries = self.entries.borrow_mut();
            if let Some(c) = entries.get_mut(&child) {
                c.parent = Some(parent);
            }
            if let Some(p) = entries.get_mut(&parent) {
                let i = index.min(p.children.len());
                p.children.insert(i, child);
            }
        }
        if let Some(w) = win {
            w.set_content(Some(&cview));
            return;
        }
        if pkind == WidgetKind::Flow {
            if let Some(p) = self.entries.borrow().get(&parent) {
                more::flow_insert(self.mtm, p, &cview, index);
            }
            return;
        }
        if pkind == WidgetKind::TabView {
            let tv = self
                .entries
                .borrow()
                .get(&parent)
                .and_then(|p| p.tabs.as_ref().map(|t| t.view.clone()));
            if let Some(tv) = tv {
                workbench::insert_tab(&tv, &cview, index);
            }
            return;
        }
        let Some(host) = host else { return };
        match pkind {
            WidgetKind::Overlay => {
                host.addSubview(&cview);
                let c = pin_edges(&cview, &host);
                if let Some(e) = self.entries.borrow_mut().get_mut(&child) {
                    e.parent_constraints = c;
                }
            }
            WidgetKind::Box(_)
            | WidgetKind::Card
            | WidgetKind::Expander
            | WidgetKind::Dialog
            | WidgetKind::Popover => {
                if let Some(s) = host.downcast_ref::<NSStackView>() {
                    s.insertArrangedSubview_atIndex(&cview, index as _);
                }
                self.apply_fill(parent, child);
                let animated = self
                    .entries
                    .borrow()
                    .get(&parent)
                    .map(|p| p.animated)
                    .unwrap_or(false);
                if animated && host.window().is_some() {
                    appear(&cview, &host);
                }
            }
            WidgetKind::Splitter(_) => {
                if let Some(sv) = host.downcast_ref::<NSSplitView>() {
                    workbench::insert_split(sv, &cview, index);
                    let split = self.entries.borrow().get(&parent).and_then(|p| p.split);
                    if let Some((keep, size)) = split {
                        workbench::set_keep(sv, keep);
                        if let Some(px) = size {
                            if workbench::place(sv, keep, px) {
                                if let Some(p) = self.entries.borrow_mut().get_mut(&parent) {
                                    p.split = Some((keep, None));
                                }
                            }
                        }
                    }
                }
            }
            WidgetKind::Stack => {
                host.addSubview(&cview);
                let c = pin_edges(&cview, &host);
                let current = self
                    .entries
                    .borrow()
                    .get(&parent)
                    .map(|p| p.current_page)
                    .unwrap_or(0);
                let n = self
                    .entries
                    .borrow()
                    .get(&parent)
                    .map(|p| p.children.iter().position(|x| *x == child).unwrap_or(0))
                    .unwrap_or(0);
                cview.setHidden(n != current);
                if let Some(e) = self.entries.borrow_mut().get_mut(&child) {
                    e.parent_constraints = c;
                }
            }
            WidgetKind::ScrollArea => {
                for s in host.subviews().iter() {
                    s.removeFromSuperview();
                }
                host.addSubview(&cview);
                let c = pin_edges(&cview, &host);
                if let Some(e) = self.entries.borrow_mut().get_mut(&child) {
                    e.parent_constraints = c;
                }
            }
            WidgetKind::Grid => {
                if let Some(g) = host.downcast_ref::<NSGridView>() {
                    let (col, row, cs, rs) = cell;
                    while g.numberOfRows() <= (row + rs - 1) as isize {
                        g.addRowWithViews(&objc2_foundation::NSArray::new());
                    }
                    while g.numberOfColumns() <= (col + cs - 1) as isize {
                        g.addColumnWithViews(&objc2_foundation::NSArray::new());
                    }
                    g.cellAtColumnIndex_rowIndex(col as isize, row as isize)
                        .setContentView(Some(&cview));
                    if cs > 1 || rs > 1 {
                        g.mergeCellsInHorizontalRange_verticalRange(
                            objc2_foundation::NSRange::new(col as usize, cs as usize),
                            objc2_foundation::NSRange::new(row as usize, rs as usize),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    pub(crate) fn remove(&self, parent: WidgetId, child: WidgetId) {
        let flow = {
            let entries = self.entries.borrow();
            match (entries.get(&parent), entries.get(&child)) {
                (Some(p), Some(c)) if p.kind == WidgetKind::Flow => {
                    more::flow_remove(self.mtm, p, &c.view);
                    true
                }
                _ => false,
            }
        };
        if flow {
            let mut entries = self.entries.borrow_mut();
            if let Some(p) = entries.get_mut(&parent) {
                p.children.retain(|c| *c != child);
            }
            if let Some(c) = entries.get_mut(&child) {
                c.parent = None;
            }
            return;
        }
        let mut entries = self.entries.borrow_mut();
        let pwin = entries.get(&parent).and_then(|p| p.window.clone());
        let ptabs = entries
            .get(&parent)
            .and_then(|p| p.tabs.as_ref().map(|t| t.view.clone()));
        if let Some(p) = entries.get_mut(&parent) {
            p.children.retain(|c| *c != child);
        }
        let Some(c) = entries.get_mut(&child) else {
            return;
        };
        deactivate(&c.parent_constraints);
        c.parent_constraints.clear();
        c.parent = None;
        let v = c.view.clone();
        drop(entries);
        if let Some(w) = pwin {
            w.set_content(None);
        } else if let Some(tv) = ptabs {
            workbench::remove_tab(self.mtm, &tv, &v);
        } else if let Some(g) =
            unsafe { v.superview() }.and_then(|s| s.downcast::<NSGridView>().ok())
        {
            if let Some(cell) = g.cellForView(&v) {
                cell.setContentView(None);
            }
        } else {
            v.removeFromSuperview();
        }
    }

    pub(crate) fn destroy(&self, id: WidgetId) {
        let e = self.entries.borrow_mut().remove(&id);
        if let Some(e) = e {
            more::hide(&e);
            if let Some(w) = &e.window {
                w.window.orderOut(None);
            }
        }
    }
}
