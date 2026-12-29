//! Arbre des widgets : insertion, retrait et destruction (boîtes, grilles,
//! piles, volets, onglets…).

use super::*;

impl GtkBackend {
    // ── Arbre ────────────────────────────────────────────────────────────

    pub(crate) fn insert(&self, parent: WidgetId, child: WidgetId, index: usize) {
        let entries = self.entries.borrow();
        let (Some(p), Some(c)) = (entries.get(&parent), entries.get(&child)) else {
            return;
        };
        let cw = c.root();

        match &p.extra {
            Extra::Expander { expander, .. } => {
                expander.set_child(Some(&cw));
                return;
            }
            Extra::Flow { item_width } => {
                if item_width.get() > 0 {
                    cw.set_size_request(item_width.get(), -1);
                }
                if let Some(f) = p.widget.downcast_ref::<gtk::FlowBox>() {
                    f.insert(&cw, index as i32);
                    if let Some(fc) = cw.parent() {
                        fc.set_focusable(false);
                    }
                }
                return;
            }
            Extra::Overlay { has_base } => {
                if let Some(o) = p.widget.downcast_ref::<gtk::Overlay>() {
                    if !has_base.get() {
                        o.set_child(Some(&cw));
                        has_base.set(true);
                    } else {
                        o.add_overlay(&cw);
                    }
                }
                return;
            }
            Extra::Dialog(d) => {
                while let Some(ch) = d.holder.first_child() {
                    d.holder.remove(&ch);
                }
                d.holder.append(&cw);
                return;
            }
            Extra::Popover { popover, .. } => {
                popover.set_child(Some(&cw));
                return;
            }
            _ => {}
        }

        // Les espaceurs/séparateurs s'orientent selon leur parent.
        if let Some(pb) = p.widget.downcast_ref::<gtk::Box>() {
            let horizontal = pb.orientation() == gtk::Orientation::Horizontal;
            match c.kind {
                WidgetKind::Spacer => {
                    cw.set_hexpand(horizontal);
                    cw.set_vexpand(!horizontal);
                }
                WidgetKind::Separator => {
                    if let Some(s) = cw.downcast_ref::<gtk::Separator>() {
                        s.set_orientation(if horizontal {
                            gtk::Orientation::Vertical
                        } else {
                            gtk::Orientation::Horizontal
                        });
                    }
                }
                _ => {}
            }
        }

        if let Some(win) = &p.window {
            win.set_content(Some(&cw));
        } else if matches!(p.kind, WidgetKind::Splitter(_)) {
            workbench::insert_split(&p.widget, &cw, index);
        } else if p.kind == WidgetKind::TabView {
            workbench::insert_tab(p.inner.as_ref(), &cw, index, &p.suppress);
        } else if let Some(s) = p.widget.downcast_ref::<gtk::Stack>() {
            s.add_child(&cw);
            drop(entries);
            if let Some(p) = self.entries.borrow_mut().get_mut(&parent) {
                let i = index.min(p.pages.len());
                p.pages.insert(i, cw);
            }
        } else if let Some(s) = p.widget.downcast_ref::<gtk::ScrolledWindow>() {
            s.set_child(Some(&cw));
        } else if let Some(g) = p.widget.downcast_ref::<gtk::Grid>() {
            let (col, row, cs, rs) = c.grid_cell;
            g.attach(&cw, col, row, cs, rs);
        } else if let Some(b) = p.widget.downcast_ref::<gtk::Box>() {
            // Fondu court (animation CSS, coupée par GTK quand l'utilisateur
            // désactive les animations) pour une ligne ajoutée à l'écran.
            if p.animated && b.is_mapped() {
                cw.add_css_class("nui-appear");
                let weak = cw.downgrade();
                glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
                    if let Some(w) = weak.upgrade() {
                        w.remove_css_class("nui-appear");
                    }
                });
            }
            if index == 0 {
                b.prepend(&cw);
            } else {
                let mut sib = b.first_child();
                for _ in 1..index {
                    sib = sib.and_then(|s| s.next_sibling());
                }
                match sib {
                    Some(s) => b.insert_child_after(&cw, Some(&s)),
                    None => b.append(&cw),
                }
            }
        }
    }

    pub(crate) fn remove(&self, parent: WidgetId, child: WidgetId) {
        let entries = self.entries.borrow();
        let (Some(p), Some(c)) = (entries.get(&parent), entries.get(&child)) else {
            return;
        };
        let cw = c.root();
        match &p.extra {
            Extra::Expander { expander, .. } => {
                expander.set_child(gtk::Widget::NONE);
                return;
            }
            Extra::Flow { .. } => {
                if let Some(f) = p.widget.downcast_ref::<gtk::FlowBox>() {
                    f.remove(&cw);
                }
                return;
            }
            Extra::Overlay { has_base } => {
                if let Some(o) = p.widget.downcast_ref::<gtk::Overlay>() {
                    if o.child().as_ref() == Some(&cw) {
                        o.set_child(gtk::Widget::NONE);
                        has_base.set(false);
                    } else {
                        o.remove_overlay(&cw);
                    }
                }
                return;
            }
            Extra::Dialog(d) => {
                if cw.parent().as_ref() == Some(d.holder.upcast_ref()) {
                    d.holder.remove(&cw);
                }
                return;
            }
            Extra::Popover { popover, .. } => {
                popover.set_child(gtk::Widget::NONE);
                return;
            }
            _ => {}
        }
        if let Some(win) = &p.window {
            win.set_content(None);
        } else if matches!(p.kind, WidgetKind::Splitter(_)) {
            workbench::remove_split(&p.widget, &c.widget);
        } else if p.kind == WidgetKind::TabView {
            workbench::remove_tab(p.inner.as_ref(), &c.widget, &p.suppress);
        } else if let Some(s) = p.widget.downcast_ref::<gtk::Stack>() {
            s.remove(&cw);
            drop(entries);
            if let Some(p) = self.entries.borrow_mut().get_mut(&parent) {
                p.pages.retain(|x| *x != cw);
            }
        } else if let Some(s) = p.widget.downcast_ref::<gtk::ScrolledWindow>() {
            s.set_child(gtk::Widget::NONE);
        } else if let Some(g) = p.widget.downcast_ref::<gtk::Grid>() {
            g.remove(&cw);
        } else if let Some(b) = p.widget.downcast_ref::<gtk::Box>() {
            b.remove(&cw);
        }
    }

    pub(crate) fn destroy(&self, id: WidgetId) {
        let removed = self.entries.borrow_mut().remove(&id);
        if self.dynamic_rules.borrow_mut().remove(&id).is_some() {
            self.rebuild_dynamic_css();
        }
        match removed {
            Some(Entry {
                window: Some(w), ..
            }) => w.window.destroy(),
            Some(Entry {
                extra: Extra::Popover { popover, closing },
                ..
            }) => {
                closing.set(true);
                popover.popdown();
                if popover.parent().is_some() {
                    popover.unparent();
                }
            }
            Some(Entry {
                extra: Extra::Dialog(d),
                ..
            }) => {
                d.closing.set(true);
                d.dialog.force_close();
            }
            _ => {}
        }
    }
}
