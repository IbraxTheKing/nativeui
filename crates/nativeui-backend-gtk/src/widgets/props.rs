//! Application des propriétés (`Prop`) aux widgets GTK, règles CSS dynamiques.

use crate::*;

impl GtkBackend {
    // ── Propriétés ───────────────────────────────────────────────────────

    /// Propriétés des nouveaux widgets et nouvelles propriétés ; renvoie
    /// `true` si elle a été traitée.
    pub(crate) fn set_prop_more(&self, id: WidgetId, prop: &Prop) -> bool {
        let mut entries = self.entries.borrow_mut();
        let Some(e) = entries.get_mut(&id) else {
            return true;
        };
        let w = e.widget.clone();
        let sup = e.suppress.clone();
        // Variantes propres aux nouveaux types.
        match (&e.extra, prop) {
            (Extra::Tree(t), Prop::TreeItems(items)) => {
                let (t, items) = (t.clone(), items.clone());
                drop(entries);
                t.set_items(items);
                return true;
            }
            (Extra::Tree(t), Prop::SelectedItem(i)) => {
                t.select(*i);
                return true;
            }
            (Extra::Dialog(d), Prop::Title(t)) => {
                d.dialog.set_title(t);
                return true;
            }
            (Extra::Dialog(d), Prop::ContentButtons(b)) => {
                let (d, b) = (d.clone(), b.clone());
                drop(entries);
                more::set_dialog_buttons(&d, id, &b, self.emitter());
                return true;
            }
            (Extra::Dialog(d), Prop::MinSize { width, .. }) => {
                if *width > 0 {
                    d.dialog.set_content_width(*width);
                }
                return true;
            }
            (Extra::Expander { title, .. }, Prop::Title(t)) => {
                title.set_label(t);
                return true;
            }
            (Extra::Expander { subtitle, .. }, Prop::Subtitle(t)) => {
                subtitle.set_label(t);
                subtitle.set_visible(!t.is_empty());
                return true;
            }
            (Extra::Expander { expander, .. }, Prop::Expanded(v)) => {
                sup.set(true);
                expander.set_expanded(*v);
                sup.set(false);
                return true;
            }
            (Extra::InfoBar(p), Prop::Title(t)) => {
                p.title.set_label(t);
                p.title.set_visible(!t.is_empty());
                return true;
            }
            (Extra::InfoBar(p), Prop::Text(t)) => {
                p.text.set_label(t);
                p.text.set_visible(!t.is_empty());
                return true;
            }
            (Extra::InfoBar(p), Prop::Tone(t)) => {
                p.icon.set_icon_name(Some(more::tone_icon(*t)));
                for c in [
                    "nui-tone-neutral",
                    "nui-tone-accent",
                    "nui-tone-success",
                    "nui-tone-warning",
                    "nui-tone-error",
                    "nui-tone-dim",
                ] {
                    w.remove_css_class(c);
                }
                w.add_css_class(more::tone_class(*t));
                return true;
            }
            (Extra::InfoBar(p), Prop::Closable(v)) => {
                p.close.set_visible(*v);
                return true;
            }
            (Extra::InfoBar(p), Prop::InfoAction(a)) => {
                match a {
                    Some((aid, title)) => {
                        *p.action_id.borrow_mut() = aid.clone();
                        p.action.set_label(title);
                        p.action.set_visible(true);
                    }
                    None => p.action.set_visible(false),
                }
                return true;
            }
            (Extra::Date { button, calendar }, Prop::Date(d)) => {
                sup.set(true);
                match d {
                    Some((y, m, day)) => {
                        if let Ok(dt) =
                            glib::DateTime::from_local(*y, *m as i32, *day as i32, 0, 0, 0.0)
                        {
                            calendar.select_day(&dt);
                            button.set_label(
                                &dt.format("%x").map(|s| s.to_string()).unwrap_or_default(),
                            );
                        }
                    }
                    None => button.set_label("—"),
                }
                sup.set(false);
                return true;
            }
            (Extra::Flow { item_width }, Prop::MinSize { width, .. }) => {
                item_width.set(*width);
                let mut c = w.first_child();
                while let Some(ch) = c {
                    ch.set_size_request(*width, -1);
                    c = ch.next_sibling();
                }
                return true;
            }
            (Extra::Flow { .. }, Prop::Spacing(sp)) => {
                if let Some(f) = w.downcast_ref::<gtk::FlowBox>() {
                    f.set_row_spacing(*sp as u32);
                    f.set_column_spacing(*sp as u32);
                }
                return true;
            }
            (Extra::Popover { .. }, Prop::Owner(a)) => {
                e.anchor = Some(*a);
                return true;
            }
            (Extra::Dialog(_), Prop::Owner(o)) => {
                e.owner = Some(*o);
                return true;
            }
            _ => {}
        }
        // Valeurs des contrôles simples ajoutés.
        match prop {
            Prop::Range { min, max, step } => {
                if let Some(r) = w.dynamic_cast_ref::<gtk::Range>() {
                    sup.set(true);
                    r.set_range(*min, *max);
                    r.set_increments(*step, *step * 10.0);
                    sup.set(false);
                } else if let Some(sb) = w.downcast_ref::<gtk::SpinButton>() {
                    sup.set(true);
                    sb.set_range(*min, *max);
                    sb.set_increments(*step, *step * 10.0);
                    sup.set(false);
                }
                true
            }
            Prop::Value(v) if e.kind == WidgetKind::Slider || e.kind == WidgetKind::NumberField => {
                sup.set(true);
                if let Some(r) = w.dynamic_cast_ref::<gtk::Range>() {
                    r.set_value(*v);
                } else if let Some(sb) = w.downcast_ref::<gtk::SpinButton>() {
                    sb.set_value(*v);
                }
                sup.set(false);
                true
            }
            Prop::Digits(d) => {
                if let Some(sb) = w.downcast_ref::<gtk::SpinButton>() {
                    sb.set_digits(*d);
                }
                true
            }
            Prop::Checked(c) if e.kind == WidgetKind::CheckBox => {
                if let Some(cb) = w.downcast_ref::<gtk::CheckButton>() {
                    sup.set(true);
                    cb.set_active(*c);
                    sup.set(false);
                }
                true
            }
            Prop::Text(t) if e.kind == WidgetKind::CheckBox => {
                if let Some(cb) = w.downcast_ref::<gtk::CheckButton>() {
                    cb.set_label(Some(t));
                }
                true
            }
            Prop::Checked(c) if e.kind == WidgetKind::Spinner => {
                if let Some(sp) = w.downcast_ref::<gtk::Spinner>() {
                    sp.set_spinning(*c);
                }
                true
            }
            Prop::MaxWidth(mw) => {
                if e.outer.is_none() && *mw > 0 {
                    let clamp = adw::Clamp::new();
                    clamp.set_tightening_threshold(*mw);
                    let parent = w.parent();
                    let pos_prev = w.prev_sibling();
                    if let Some(p) = &parent {
                        if let Some(b) = p.downcast_ref::<gtk::Box>() {
                            b.remove(&w);
                            clamp.set_child(Some(&w));
                            b.insert_child_after(&clamp, pos_prev.as_ref());
                        }
                    } else {
                        clamp.set_child(Some(&w));
                    }
                    clamp.set_hexpand(w.hexpands());
                    clamp.set_vexpand(w.vexpands());
                    e.outer = Some(clamp);
                }
                if let Some(c) = &e.outer {
                    c.set_maximum_size(if *mw > 0 { *mw } else { i32::MAX / 2 });
                }
                true
            }
            Prop::Opacity(o) => {
                w.set_opacity(o.clamp(0.0, 1.0));
                true
            }
            Prop::Translation { x, y } => {
                let mut t = e.transform.as_ref().map(|t| t.1).unwrap_or_default();
                t.tx = *x;
                t.ty = *y;
                Self::apply_transform(e, t);
                true
            }
            Prop::Scale { x, y } => {
                let mut t = e.transform.as_ref().map(|t| t.1).unwrap_or_default();
                t.sx = *x;
                t.sy = *y;
                Self::apply_transform(e, t);
                true
            }
            Prop::TransformOrigin { x, y } => {
                let mut t = e.transform.as_ref().map(|t| t.1).unwrap_or_default();
                t.ox = *x;
                t.oy = *y;
                Self::apply_transform(e, t);
                true
            }
            Prop::ContextMenu(menu) if e.canvas.is_some() => {
                *e.canvas.as_ref().unwrap().context.borrow_mut() = menu.clone();
                true
            }
            Prop::ContextMenu(menu) => {
                match &e.context {
                    Some(c) => *c.borrow_mut() = menu.clone(),
                    None => {
                        let c = Rc::new(RefCell::new(menu.clone()));
                        menus::install_context(&w, c.clone(), id, self.emitter());
                        e.context = Some(c);
                    }
                }
                true
            }
            Prop::ButtonMenu(menu) => {
                *e.menu.borrow_mut() = menu.clone();
                if let Some(b) = &e.button {
                    if b.content
                        .last_child()
                        .and_then(|c| c.downcast::<gtk::Image>().ok())
                        .map(|i| i.widget_name() != "nui-arrow")
                        .unwrap_or(true)
                    {
                        let arrow = gtk::Image::from_icon_name("pan-down-symbolic");
                        arrow.set_widget_name("nui-arrow");
                        b.content.append(&arrow);
                    }
                }
                true
            }
            Prop::Foreground(c) => {
                let c = *c;
                drop(entries);
                match c {
                    Some(c) => self.set_rule(id, "fg", format!("color: {};", c.to_css())),
                    None => self.clear_rule(id, "fg"),
                }
                true
            }
            Prop::Border(b) => {
                let b = *b;
                drop(entries);
                match b {
                    Some((c, wd)) => self.set_rule(
                        id,
                        "border",
                        format!("border: {wd}px solid {};", c.to_css()),
                    ),
                    None => self.clear_rule(id, "border"),
                }
                true
            }
            Prop::Background(c) => {
                let c = *c;
                drop(entries);
                match c {
                    Some(c) => self.set_rule(id, "bg", format!("background: {};", c.to_css())),
                    None => self.clear_rule(id, "bg"),
                }
                true
            }
            Prop::Focus if e.canvas.is_none() => {
                let w = w.clone();
                more::later(move || {
                    w.grab_focus();
                });
                true
            }
            Prop::Clickable(v) => {
                if *v && !e.clickable && e.kind != WidgetKind::Button {
                    e.clickable = true;
                    w.add_css_class("nui-clickable");
                    w.set_cursor_from_name(Some("pointer"));
                    let g = gtk::GestureClick::new();
                    g.set_button(gtk::gdk::BUTTON_PRIMARY);
                    let emit = self.emitter();
                    g.connect_released(move |g, n, x, y| {
                        let inside = g.widget().is_some_and(|w| {
                            x >= 0.0 && y >= 0.0 && x <= w.width() as f64 && y <= w.height() as f64
                        });
                        if n == 1 && inside {
                            emit(UiEvent::Clicked(id))
                        }
                    });
                    w.add_controller(g);
                }
                true
            }
            Prop::StackTransition(t) => {
                if let Some(st) = w.downcast_ref::<gtk::Stack>() {
                    st.set_transition_type(match t {
                        StackTransition::Platform | StackTransition::Crossfade => {
                            gtk::StackTransitionType::Crossfade
                        }
                        StackTransition::None => gtk::StackTransitionType::None,
                        StackTransition::SlideForward => gtk::StackTransitionType::SlideLeft,
                        StackTransition::SlideBack => gtk::StackTransitionType::SlideRight,
                        _ => gtk::StackTransitionType::Crossfade,
                    });
                    st.set_transition_duration(match t {
                        StackTransition::SlideForward | StackTransition::SlideBack => 250,
                        _ => 200,
                    });
                }
                true
            }
            Prop::Toast { text, tone } => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.toast(text, *tone);
                }
                true
            }
            Prop::BackEnabled(v) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_back_enabled(*v);
                }
                true
            }
            Prop::WindowShortcuts(list) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_shortcuts(list);
                }
                true
            }
            Prop::Tint(c) if e.window.is_some() => {
                let win = e.window.clone().unwrap();
                let c = *c;
                drop(entries);
                win.set_tint(c);
                true
            }
            Prop::Owner(o) => {
                e.owner = Some(*o);
                true
            }
            Prop::ContentButtons(_)
            | Prop::Closable(_)
            | Prop::InfoAction(_)
            | Prop::TreeItems(_)
            | Prop::SelectedItem(_)
            | Prop::Date(_)
            | Prop::Expanded(_) => true,
            _ => false,
        }
    }

    pub(crate) fn apply_transform(e: &mut Entry, t: Transform) {
        let provider = match &e.transform {
            Some((p, _)) => p.clone(),
            None => {
                let p = gtk::CssProvider::new();
                #[allow(deprecated)]
                e.widget
                    .style_context()
                    .add_provider(&p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 3);
                p
            }
        };
        provider.load_from_string(&format!(
            "* {{ transform: translate({:.2}px, {:.2}px) scale({:.4}, {:.4}); transform-origin: {:.1}% {:.1}%; }}",
            t.tx,
            t.ty,
            t.sx,
            t.sy,
            t.ox * 100.0,
            t.oy * 100.0
        ));
        e.transform = Some((provider, t));
    }

    pub(crate) fn set_prop(&self, id: WidgetId, prop: Prop) {
        if accessibility::handles(&prop) {
            let entries = self.entries.borrow();
            let Some(e) = entries.get(&id) else { return };
            let target = e.inner.clone().unwrap_or_else(|| e.widget.clone());
            let label = match &prop {
                Prop::AccessibleLabelledBy(Some(l)) => entries.get(l).map(|l| l.widget.clone()),
                _ => None,
            };
            let kind = e.kind;
            drop(entries);
            accessibility::apply(kind, &target, &prop, label.as_ref());
            return;
        }
        if self.set_prop_more(id, &prop) {
            return;
        }
        let mut entries = self.entries.borrow_mut();
        let Some(e) = entries.get_mut(&id) else {
            return;
        };
        let w = e.widget.clone();

        match prop {
            Prop::Spans(spans) => {
                if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_markup(&rich::markup(&spans));
                }
            }
            Prop::Selectable(v) => {
                if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_selectable(v);
                }
            }
            Prop::Text(t) => {
                if let Some(b) = &e.button {
                    b.label.set_label(&t);
                    b.label.set_visible(!t.is_empty());
                } else if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_label(&t);
                } else if e.kind == WidgetKind::TextEdit {
                    if let Some(inner) = &e.inner {
                        extra::set_text_edit(inner, &t, &e.suppress);
                    }
                } else if let Some(ed) = w.dynamic_cast_ref::<gtk::Editable>() {
                    if ed.text() != t {
                        e.suppress.set(true);
                        ed.set_text(&t);
                        e.suppress.set(false);
                    }
                } else if let Some(p) = w.downcast_ref::<gtk::ProgressBar>() {
                    p.set_show_text(!t.is_empty());
                    p.set_text(Some(&t));
                }
            }
            Prop::Title(t) => {
                if let Some(win) = &e.window {
                    win.set_title(&t);
                }
            }
            Prop::Subtitle(t) => {
                if let Some(win) = &e.window {
                    win.set_subtitle(&t);
                }
            }
            Prop::PageTitle(t) => {
                if let Some(win) = &e.window {
                    win.set_page_title(&t);
                }
            }
            Prop::SidebarTitle(t) => {
                if let Some(win) = &e.window {
                    win.set_sidebar_title(&t);
                }
            }
            Prop::Navigation { items, footer } => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_navigation(&items, &footer);
                }
            }
            Prop::SelectedNavigation(page) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.select(&page);
                }
            }
            Prop::SidebarVisible(v) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_sidebar_visible(v);
                }
            }
            Prop::ToolbarActions(actions) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_actions(&actions);
                }
            }
            Prop::Search(placeholder) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_search(placeholder.as_deref());
                }
            }
            Prop::CurrentPage(i) if e.kind == WidgetKind::TabView => {
                workbench::select_tab(e.inner.as_ref(), i, &e.suppress);
            }
            Prop::Tabs(tabs) => workbench::set_tabs(e.inner.as_ref(), &tabs),
            Prop::SplitPosition(px) => {
                if let Some(st) = &e.split {
                    workbench::set_position(&w, st, px, &e.suppress);
                }
            }
            Prop::SplitKeep(keep) => {
                if let Some(st) = &e.split {
                    workbench::set_keep(&w, st, keep);
                }
            }
            Prop::MenuBar(menus) => {
                if let Some(win) = e.window.clone() {
                    drop(entries);
                    win.set_menu_bar(&menus);
                }
            }
            Prop::Framed(f) => {
                if e.kind == WidgetKind::TextEdit {
                    if f {
                        w.add_css_class("card");
                    } else {
                        w.remove_css_class("card");
                    }
                }
            }
            Prop::CurrentPage(i) => {
                if let (Some(s), Some(p)) = (w.downcast_ref::<gtk::Stack>(), e.pages.get(i)) {
                    s.set_visible_child(p);
                }
            }
            Prop::Placeholder(t) => {
                if let Some(en) = w.downcast_ref::<gtk::Entry>() {
                    en.set_placeholder_text(Some(&t));
                } else if let Some(s) = w.downcast_ref::<gtk::SearchEntry>() {
                    s.set_placeholder_text(Some(&t));
                } else if let Some(p) = w.downcast_ref::<gtk::PasswordEntry>() {
                    p.set_placeholder_text(Some(&t));
                }
            }
            Prop::Tooltip(t) => w.set_tooltip_text(if t.is_empty() { None } else { Some(&t) }),
            Prop::Icon(icon) => {
                let name = system::icon_name(icon);
                let name = name.as_ref();
                if let Some(b) = &e.button {
                    b.image.set_icon_name(Some(name));
                    b.image.set_visible(true);
                } else if let Some(i) = w.downcast_ref::<gtk::Image>() {
                    i.set_icon_name(Some(name));
                }
            }
            Prop::IconSize(px) => {
                if let Some(b) = &e.button {
                    b.image.set_pixel_size(px);
                } else if let Some(i) = w.downcast_ref::<gtk::Image>() {
                    i.set_pixel_size(px);
                }
            }
            Prop::Value(v) => {
                if let Some(p) = w.downcast_ref::<gtk::ProgressBar>() {
                    p.set_fraction(v.clamp(0.0, 1.0));
                }
            }
            Prop::Checked(c) => {
                if let Some(s) = w.downcast_ref::<gtk::Switch>() {
                    if s.is_active() != c {
                        e.suppress.set(true);
                        s.set_active(c);
                        e.suppress.set(false);
                    }
                } else if e.kind == WidgetKind::Button {
                    e.set_classes("checked", if c { vec!["nui-selected"] } else { vec![] });
                }
            }
            Prop::Visible(v) => w.set_visible(v),
            Prop::Enabled(v) => w.set_sensitive(v),
            Prop::Spacing(s) => {
                if let Some(b) = w.downcast_ref::<gtk::Box>() {
                    b.set_spacing(s);
                } else if let Some(g) = w.downcast_ref::<gtk::Grid>() {
                    g.set_row_spacing(s.max(0) as u32);
                    g.set_column_spacing(s.max(0) as u32);
                }
            }
            Prop::RowSpacing(s) => {
                if let Some(g) = w.downcast_ref::<gtk::Grid>() {
                    g.set_row_spacing(s.max(0) as u32);
                }
            }
            Prop::ColumnSpacing(s) => {
                if let Some(g) = w.downcast_ref::<gtk::Grid>() {
                    g.set_column_spacing(s.max(0) as u32);
                }
            }
            Prop::AnimatedChildren(a) => e.animated = a,
            Prop::Homogeneous(h) => {
                if let Some(b) = w.downcast_ref::<gtk::Box>() {
                    b.set_homogeneous(h);
                } else if let Some(g) = w.downcast_ref::<gtk::Grid>() {
                    g.set_row_homogeneous(h);
                    g.set_column_homogeneous(h);
                }
            }
            Prop::Margins(m) => {
                let target = e.window.as_ref().map(|p| p.content_host()).unwrap_or(w);
                apply_margins(&target, m);
            }
            Prop::Padding(m) => {
                drop(entries);
                self.set_rule(
                    id,
                    "padding",
                    format!(
                        "padding: {}px {}px {}px {}px;",
                        m.top, m.right, m.bottom, m.left
                    ),
                );
            }
            Prop::HExpand(v) => w.set_hexpand(v),
            Prop::VExpand(v) => w.set_vexpand(v),
            Prop::HAlign(a) => {
                w.set_halign(gtk_align(a));
                if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_xalign(match a {
                        Align::Center => 0.5,
                        Align::End => 1.0,
                        _ => 0.0,
                    });
                }
            }
            Prop::VAlign(a) => w.set_valign(gtk_align(a)),
            Prop::MinSize { width, height } => w.set_size_request(width, height),
            Prop::DefaultSize { width, height } => {
                if let Some(win) = &e.window {
                    win.window.set_default_size(width, height);
                }
            }
            Prop::GridCell {
                row,
                column,
                row_span,
                column_span,
            } => {
                e.grid_cell = (column, row, column_span.max(1), row_span.max(1));
                let w = e.root();
                if let Some(g) = w.parent().and_then(|p| p.downcast::<gtk::Grid>().ok()) {
                    g.remove(&w);
                    let (c, r, cs, rs) = e.grid_cell;
                    g.attach(&w, c, r, cs, rs);
                }
            }
            Prop::TextStyle(TextStyle::Monospace) if e.kind == WidgetKind::TextEdit => {
                if let Some(tv) = e
                    .inner
                    .as_ref()
                    .and_then(|i| i.downcast_ref::<gtk::TextView>())
                {
                    tv.set_monospace(true);
                }
            }
            Prop::TextStyle(s) => {
                let classes = match s {
                    TextStyle::LargeTitle => vec!["nui-large-title"],
                    TextStyle::Title => vec!["title-2"],
                    TextStyle::Heading => vec!["heading"],
                    TextStyle::Body => vec!["body"],
                    TextStyle::Caption => vec!["caption"],
                    TextStyle::Numeric => vec!["numeric", "nui-numeric", "title-1"],
                    TextStyle::Monospace => vec!["monospace"],
                    TextStyle::Display => vec!["nui-display", "numeric"],
                    TextStyle::Strong => vec!["heading"],
                    _ => vec!["body"],
                };
                e.set_classes("text-style", classes);
            }
            Prop::Tone(t) => {
                let class = match t {
                    Tone::Neutral => {
                        if e.kind == WidgetKind::Badge {
                            "nui-tone-neutral"
                        } else {
                            ""
                        }
                    }
                    Tone::Accent => "nui-tone-accent",
                    Tone::Success => "nui-tone-success",
                    Tone::Warning => "nui-tone-warning",
                    Tone::Error => "nui-tone-error",
                    Tone::Dim => "nui-tone-dim",
                    _ => "nui-tone-neutral",
                };
                e.set_classes(
                    "tone",
                    if class.is_empty() {
                        vec![]
                    } else {
                        vec![class]
                    },
                );
            }
            Prop::ButtonStyle(s) => {
                let classes = match s {
                    ButtonStyle::Standard => vec![],
                    ButtonStyle::Accent => vec!["suggested-action"],
                    ButtonStyle::Flat => vec!["flat", "nui-nav"],
                    ButtonStyle::Destructive => vec!["destructive-action"],
                    // Pas de verre sous GNOME : bouton standard.
                    ButtonStyle::Glass => vec![],
                    ButtonStyle::Link => vec!["flat", "nui-link"],
                    ButtonStyle::Tonal => vec!["nui-tonal"],
                    _ => vec![],
                };
                if let Some(b) = &e.button {
                    b.content.set_halign(if s == ButtonStyle::Flat {
                        gtk::Align::Start
                    } else {
                        gtk::Align::Center
                    });
                }
                e.set_classes("button-style", classes);
            }
            // GNOME n'annonce aucun matériau : seul `Solid` peut arriver ici.
            Prop::Material(_) => {}
            Prop::Tint(c) => {
                drop(entries);
                match c {
                    Some(c) => {
                        self.set_rule(id, "tint", format!("background-color: {};", c.to_css()))
                    }
                    None => self.clear_rule(id, "tint"),
                }
            }
            Prop::CornerRadius(r) => {
                drop(entries);
                self.set_rule(id, "radius", format!("border-radius: {r}px;"));
            }
            Prop::Wrap(v) if e.kind == WidgetKind::TextEdit => {
                if let Some(tv) = e
                    .inner
                    .as_ref()
                    .and_then(|i| i.downcast_ref::<gtk::TextView>())
                {
                    tv.set_wrap_mode(if v {
                        gtk::WrapMode::WordChar
                    } else {
                        gtk::WrapMode::None
                    });
                }
            }
            Prop::Wrap(v) => {
                if let Some(l) = w.downcast_ref::<gtk::Label>() {
                    l.set_wrap(v);
                    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                }
            }
            Prop::StyleClass(c) => w.add_css_class(&c),
            Prop::Items(items) => {
                let emit = self.emitter();
                extra::set_items(e.kind, &w, &items, id, emit, e.suppress.clone());
            }
            Prop::ListItems(items) => extra::set_list_items(&w, &items, &e.suppress),
            Prop::ListItemsSplice {
                index,
                remove,
                insert,
            } => extra::splice_list_items(&w, index, remove, &insert, &e.suppress),
            Prop::SelectedIndex(i) => extra::set_selected(e.kind, &w, i, &e.suppress),
            Prop::ImageData(img) => extra::set_image(&w, img.as_ref()),
            Prop::DrawOps(ops) => {
                if let Some(c) = &e.canvas {
                    canvas::set_ops(c, ops);
                }
            }
            Prop::CanvasFont(f) => {
                if let Some(c) = &e.canvas {
                    canvas::set_font(c, f);
                }
            }
            Prop::Cursor(shape) => {
                if let Some(c) = &e.canvas {
                    canvas::set_cursor(c, shape);
                }
            }
            Prop::CapturedShortcuts(list) => {
                if let Some(c) = &e.canvas {
                    canvas::set_captured(c, list);
                }
            }
            Prop::CaretRect(x, y, cw, ch) => {
                if let Some(c) = &e.canvas {
                    canvas::set_caret(c, x, y, cw, ch);
                }
            }
            Prop::PopupMenu { menu, x, y } => {
                system::popup_menu(&w, id, self.emitter(), &menu, x, y)
            }
            Prop::AcceptDrops(on) => {
                if on && !e.drops {
                    e.drops = true;
                    // Fenêtre : la cible couvre tout son contenu.
                    let emit = self.emitter();
                    drop(entries);
                    dnd::install(&w, id, emit);
                }
            }
            Prop::FollowEnd(on) => {
                if let (true, false, Some(s)) =
                    (on, e.follows, w.downcast_ref::<gtk::ScrolledWindow>())
                {
                    e.follows = true;
                    dnd::follow_end(s);
                }
            }
            Prop::ReportViewport(on) => {
                if let (true, false, Some(s)) = (
                    on,
                    e.reports_viewport,
                    w.downcast_ref::<gtk::ScrolledWindow>(),
                ) {
                    e.reports_viewport = true;
                    dnd::report_viewport(s, id, self.emitter());
                }
            }
            Prop::ScrollOffset(y) => {
                if let Some(s) = w.downcast_ref::<gtk::ScrolledWindow>() {
                    dnd::scroll_to(&s.vadjustment(), y);
                }
            }
            Prop::Compact(on) => {
                if on {
                    w.add_css_class("nui-compact");
                } else {
                    w.remove_css_class("nui-compact");
                }
            }
            Prop::Focus => match &e.canvas {
                Some(c) => canvas::focus(c),
                None => {
                    w.grab_focus();
                }
            },
            other => nativeui_platform::report_unsupported_prop(Platform::Linux, e.kind, &other),
        }
    }

    pub(crate) fn set_rule(&self, id: WidgetId, key: &'static str, decl: String) {
        self.dynamic_rules
            .borrow_mut()
            .entry(id)
            .or_default()
            .insert(key, decl);
        self.rebuild_dynamic_css();
    }

    pub(crate) fn clear_rule(&self, id: WidgetId, key: &'static str) {
        if let Some(r) = self.dynamic_rules.borrow_mut().get_mut(&id) {
            r.remove(key);
        }
        self.rebuild_dynamic_css();
    }

    pub(crate) fn rebuild_dynamic_css(&self) {
        let mut css = String::new();
        for (id, rules) in self.dynamic_rules.borrow().iter() {
            if rules.is_empty() {
                continue;
            }
            css.push_str(&format!(".nui-w{} {{ ", id.0));
            for d in rules.values() {
                css.push_str(d);
                css.push(' ');
            }
            css.push_str("}\n");
        }
        self.dynamic_provider.load_from_string(&css);
    }
}
