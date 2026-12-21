//! Création des widgets GTK pour chaque `WidgetKind`.

use crate::*;

impl GtkBackend {
    // ── Création ─────────────────────────────────────────────────────────

    pub(crate) fn create(&self, id: WidgetId, kind: WidgetKind) {
        let emit = self.emitter();
        let suppress = Rc::new(Cell::new(false));
        if let Some((w, x)) = more::create(kind, id, emit.clone(), suppress.clone()) {
            let mut e = Entry::new(kind, w);
            e.extra = x;
            e.suppress = suppress;
            e.widget.add_css_class(&format!("nui-w{}", id.0));
            self.entries.borrow_mut().insert(id, e);
            return;
        }
        if let Some((w, inner)) = extra::create(kind, id, emit.clone(), suppress.clone()) {
            let mut e = Entry::new(kind, w);
            e.inner = inner;
            e.suppress = suppress;
            e.widget.add_css_class(&format!("nui-w{}", id.0));
            self.entries.borrow_mut().insert(id, e);
            return;
        }
        let entry = match kind {
            WidgetKind::Canvas => {
                let (w, state) = canvas::canvas(id, emit.clone());
                let mut e = Entry::new(kind, w);
                e.canvas = Some(state);
                e
            }
            WidgetKind::Splitter(o) => {
                let (w, state) = workbench::splitter(o, id, emit.clone(), suppress.clone());
                let mut e = Entry::new(kind, w);
                e.split = Some(state);
                e.suppress = suppress.clone();
                e
            }
            WidgetKind::TabView => {
                let (w, inner) = workbench::tab_view(id, emit.clone(), suppress.clone());
                let mut e = Entry::new(kind, w);
                e.inner = Some(inner);
                e.suppress = suppress.clone();
                e
            }
            WidgetKind::Window => {
                let w = GtkWindow::new(id, emit.clone());
                let mut entry = Entry::new(kind, w.widget());
                entry.window = Some(w);
                entry
            }
            WidgetKind::Stack => {
                let s = gtk::Stack::new();
                s.set_transition_type(gtk::StackTransitionType::Crossfade);
                s.set_hhomogeneous(false);
                s.set_vhomogeneous(false);
                Entry::new(kind, s.upcast())
            }
            WidgetKind::Box(o) => {
                let b = gtk::Box::new(gtk_orientation(o), 0);
                Entry::new(kind, b.upcast())
            }
            WidgetKind::Grid => Entry::new(kind, gtk::Grid::new().upcast()),
            WidgetKind::Card => {
                let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
                b.add_css_class("card");
                Entry::new(kind, b.upcast())
            }
            WidgetKind::ScrollArea => {
                let s = gtk::ScrolledWindow::new();
                s.set_hscrollbar_policy(gtk::PolicyType::Never);
                s.set_propagate_natural_height(false);
                // Position : défilement, taille de la zone, taille du contenu.
                let adj = s.vadjustment();
                let report = {
                    let emit = emit.clone();
                    move |a: &gtk::Adjustment| {
                        emit(UiEvent::Scrolled { id, offset: a.value(), viewport: a.page_size(), extent: a.upper() });
                    }
                };
                let r = report.clone();
                adj.connect_value_changed(move |a| r(a));
                let r = report.clone();
                adj.connect_notify_local(Some("upper"), move |a, _| r(a));
                adj.connect_notify_local(Some("page-size"), move |a, _| report(a));
                Entry::new(kind, s.upcast())
            }
            WidgetKind::Label => {
                let l = gtk::Label::new(None);
                l.set_xalign(0.0);
                Entry::new(kind, l.upcast())
            }
            WidgetKind::RichText => Entry::new(kind, rich::label().upcast()),
            WidgetKind::Badge => {
                let l = gtk::Label::new(None);
                l.add_css_class("nui-badge");
                l.set_halign(gtk::Align::Start);
                l.set_valign(gtk::Align::Center);
                let mut e = Entry::new(kind, l.upcast());
                e.set_classes("tone", vec!["nui-tone-neutral"]);
                e
            }
            WidgetKind::Button => {
                let button = gtk::Button::new();
                let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                content.set_halign(gtk::Align::Center);
                let image = gtk::Image::new();
                image.set_visible(false);
                let label = gtk::Label::new(None);
                label.set_visible(false);
                content.append(&image);
                content.append(&label);
                button.set_child(Some(&content));
                let e = emit.clone();
                let menu: Rc<RefCell<Option<Menu>>> = Rc::new(RefCell::new(None));
                let m = menu.clone();
                button.connect_clicked(move |b| {
                    let menu = m.borrow().clone();
                    match menu {
                        Some(menu) => system::popup_menu(b.upcast_ref(), id, e.clone(), &menu, -1.0, -1.0),
                        None => e(UiEvent::Clicked(id)),
                    }
                });
                let mut entry = Entry::new(kind, button.upcast());
                entry.button = Some(ButtonParts { image, label, content });
                entry.menu = menu;
                entry
            }
            WidgetKind::LineEdit => {
                let entry = gtk::Entry::new();
                let (e, s) = (emit.clone(), suppress.clone());
                entry.connect_changed(move |w| {
                    if !s.get() {
                        e(UiEvent::TextChanged(id, w.text().to_string()))
                    }
                });
                let e = emit.clone();
                entry.connect_activate(move |_| e(UiEvent::Activated(id)));
                let mut en = Entry::new(kind, entry.upcast());
                en.suppress = suppress.clone();
                en
            }
            WidgetKind::PasswordField => {
                let entry = gtk::PasswordEntry::new();
                entry.set_show_peek_icon(true);
                let (e, s) = (emit.clone(), suppress.clone());
                entry.connect_changed(move |w| {
                    if !s.get() {
                        e(UiEvent::TextChanged(id, w.text().to_string()))
                    }
                });
                let e = emit.clone();
                entry.connect_activate(move |_| e(UiEvent::Activated(id)));
                let mut en = Entry::new(kind, entry.upcast());
                en.suppress = suppress.clone();
                en
            }
            WidgetKind::SearchField => {
                let entry = gtk::SearchEntry::new();
                entry.set_search_delay(0);
                let (e, s) = (emit.clone(), suppress.clone());
                entry.connect_search_changed(move |w| {
                    if !s.get() {
                        e(UiEvent::TextChanged(id, w.text().to_string()))
                    }
                });
                let e = emit.clone();
                entry.connect_activate(move |_| e(UiEvent::Activated(id)));
                let mut en = Entry::new(kind, entry.upcast());
                en.suppress = suppress.clone();
                en
            }
            WidgetKind::Switch => {
                let s = gtk::Switch::new();
                s.set_valign(gtk::Align::Center);
                let (e, sup) = (emit.clone(), suppress.clone());
                s.connect_active_notify(move |w| {
                    if !sup.get() {
                        e(UiEvent::Toggled(id, w.is_active()))
                    }
                });
                let mut en = Entry::new(kind, s.upcast());
                en.suppress = suppress.clone();
                en
            }
            WidgetKind::ProgressBar => {
                let p = gtk::ProgressBar::new();
                
                p.set_valign(gtk::Align::Center);
                Entry::new(kind, p.upcast())
            }
            WidgetKind::Icon => {
                let i = gtk::Image::new();
                i.set_pixel_size(16);
                Entry::new(kind, i.upcast())
            }
            WidgetKind::Separator => {
                Entry::new(kind, gtk::Separator::new(gtk::Orientation::Horizontal).upcast())
            }
            WidgetKind::Spacer => Entry::new(kind, gtk::Box::new(gtk::Orientation::Horizontal, 0).upcast()),
            _ => unreachable!("géré par extra::create"),
        };
        entry.widget.add_css_class(&format!("nui-w{}", id.0));
        self.entries.borrow_mut().insert(id, entry);
    }

}
