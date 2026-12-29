//! Application des propriétés (`Prop`) aux vues AppKit.

use crate::*;

impl AppKitBackend {
    pub(crate) fn set_prop(&self, id: WidgetId, prop: Prop) {
        if accessibility::handles(&prop) {
            let entries = self.entries.borrow();
            let Some(e) = entries.get(&id) else { return };
            let view: Retained<NSView> = match (&e.canvas, &e.inner) {
                (Some(c), _) => Retained::into_super(c.clone()),
                (None, Some(i)) => i.clone(),
                _ => e.view.clone(),
            };
            let label = match &prop {
                Prop::AccessibleLabelledBy(Some(l)) => entries.get(l).map(|l| l.view.clone()),
                _ => None,
            };
            let kind = e.kind;
            drop(entries);
            accessibility::apply(kind, &view, &prop, label.as_deref());
            return;
        }
        let mut entries = self.entries.borrow_mut();
        let Some(e) = entries.get_mut(&id) else {
            return;
        };
        let prop = if e.more.is_some() {
            match more::set_prop(self.mtm, e, id, prop, &self.emitter()) {
                Ok(()) => return,
                Err(p) => p,
            }
        } else {
            prop
        };
        if more::set_layer_prop(e, &prop) {
            return;
        }
        let v = e.view.clone();
        let win = e.window.clone();

        match prop {
            Prop::MaxWidth(px) => {
                if let Some(c) = e.max_width.take() {
                    deactivate(&[c]);
                }
                if px > 0 {
                    let c = v
                        .widthAnchor()
                        .constraintLessThanOrEqualToConstant(px as f64);
                    e.max_width = activate(vec![c]).pop();
                }
            }
            Prop::ContextMenu(m) => more::set_context_menu(self.mtm, e, id, m, &self.emitter()),
            Prop::ButtonMenu(m) => more::set_button_menu(self.mtm, e, id, m, &self.emitter()),
            Prop::Clickable(true) if !e.clickable => {
                e.clickable = true;
                more::set_clickable(self.mtm, e, id, &self.emitter());
            }
            Prop::BackEnabled(on) => {
                if let Some(w) = win {
                    drop(entries);
                    w.set_back_enabled(on);
                }
            }
            Prop::WindowShortcuts(list) => {
                if let Some(w) = win {
                    w.set_shortcuts(list);
                }
            }
            Prop::Toast { text, tone } => {
                if let Some(w) = win {
                    drop(entries);
                    w.toast(&text, tone);
                }
            }
            Prop::StackTransition(_)
            | Prop::Clickable(_)
            | Prop::Opacity(_)
            | Prop::Translation { .. }
            | Prop::Scale { .. }
            | Prop::TransformOrigin { .. }
            | Prop::Foreground(_)
            | Prop::Background(_)
            | Prop::Border(_)
            | Prop::TreeItems(_)
            | Prop::SelectedItem(_)
            | Prop::Range { .. }
            | Prop::Digits(_)
            | Prop::Date(_)
            | Prop::Expanded(_)
            | Prop::Owner(_)
            | Prop::ContentButtons(_)
            | Prop::Closable(_)
            | Prop::InfoAction(_) => {}
            Prop::Text(t) if e.kind == WidgetKind::TextEdit => {
                if let Some(inner) = &e.inner {
                    extra::set_text_view(inner, &t);
                }
            }
            Prop::Text(t) => {
                if let Some(l) = &e.label {
                    l.setStringValue(&ns(&t));
                } else if let Some(b) = v.downcast_ref::<NSButton>() {
                    b.setTitle(&ns(&t));
                } else if let Some(f) = v.downcast_ref::<NSTextField>() {
                    if f.stringValue().to_string() != t {
                        f.setStringValue(&ns(&t));
                    }
                }
            }
            Prop::Title(t) => {
                if let Some(w) = win {
                    w.set_title(&t);
                }
            }
            Prop::Subtitle(t) => {
                if let Some(w) = win {
                    w.set_subtitle(&t);
                }
            }
            Prop::PageTitle(t) => {
                if let Some(w) = win {
                    w.set_page_title(&t);
                }
            }
            // macOS n'affiche pas de titre en tête de barre latérale.
            Prop::SidebarTitle(_) => {}
            Prop::Navigation { items, footer } => {
                drop(entries);
                if let Some(w) = win {
                    w.set_navigation(&items, &footer);
                }
            }
            Prop::SelectedNavigation(p) => {
                drop(entries);
                if let Some(w) = win {
                    w.select(&p);
                }
            }
            Prop::SidebarVisible(b) => {
                if let Some(w) = win {
                    w.set_sidebar_visible(b);
                }
            }
            Prop::ToolbarActions(a) => {
                if let Some(w) = win {
                    w.set_actions(&a);
                }
            }
            Prop::Search(p) => {
                if let Some(w) = win {
                    w.set_search(p.as_deref());
                }
            }
            Prop::CurrentPage(i) if e.kind == WidgetKind::TabView => {
                e.current_page = i;
                if let Some(t) = &e.tabs {
                    workbench::select(&t.view, &t.strip, i);
                }
            }
            Prop::Tabs(items) => {
                e.tab_items = items;
                if let Some(t) = &e.tabs {
                    let emit = self.emitter();
                    e.tab_targets = workbench::fill_strip(
                        self.mtm,
                        &t.strip,
                        &e.tab_items,
                        e.current_page,
                        id,
                        &emit,
                    );
                }
            }
            Prop::SplitKeep(keep) => {
                if let (Some((k, size)), Some(sv)) = (&mut e.split, v.downcast_ref::<NSSplitView>())
                {
                    *k = keep;
                    workbench::set_keep(sv, keep);
                    if let Some(px) = *size {
                        if workbench::place(sv, keep, px) {
                            *size = None;
                        }
                    }
                }
            }
            Prop::SplitPosition(px) => {
                if let (Some((keep, size)), Some(sv)) =
                    (&mut e.split, v.downcast_ref::<NSSplitView>())
                {
                    *size = (!workbench::place(sv, *keep, px)).then_some(px);
                }
            }
            Prop::MenuBar(menus) => {
                *self.menus.borrow_mut() = Some((id, menus));
                drop(entries);
                self.install_menu();
            }
            Prop::Framed(f) => {
                if let (WidgetKind::TextEdit, Some(sc)) = (e.kind, v.downcast_ref::<NSScrollView>())
                {
                    sc.setBorderType(if f {
                        NSBorderType::BezelBorder
                    } else {
                        NSBorderType::NoBorder
                    });
                }
            }
            Prop::Wrap(w) if e.kind == WidgetKind::TextEdit => {
                if let (Some(sc), Some(tv)) = (
                    v.downcast_ref::<NSScrollView>(),
                    e.inner
                        .as_ref()
                        .and_then(|i| i.downcast_ref::<NSTextView>()),
                ) {
                    extra::set_text_wrap(sc, tv, w);
                }
            }
            Prop::CurrentPage(i) => {
                e.current_page = i;
                let pages = e.children.clone();
                drop(entries);
                let entries = self.entries.borrow();
                for (n, p) in pages.iter().enumerate() {
                    if let Some(pe) = entries.get(p) {
                        pe.view.setHidden(n != i);
                    }
                }
            }
            Prop::Placeholder(t) => {
                if let Some(f) = v.downcast_ref::<NSTextField>() {
                    f.setPlaceholderString(Some(&ns(&t)));
                }
            }
            Prop::Tooltip(t) => {
                let s = ns(&t);
                v.setToolTip(if t.is_empty() { None } else { Some(&s) });
            }
            Prop::Icon(icon) => {
                let img = look::icon_image(icon);
                if let Some(b) = v.downcast_ref::<NSButton>() {
                    b.setImage(img.as_deref());
                    b.setImagePosition(NSCellImagePosition::ImageLeading);
                } else if let Some(iv) = v.downcast_ref::<NSImageView>() {
                    iv.setImage(img.as_deref());
                }
            }
            Prop::IconSize(px) => {
                let cfg = NSImageSymbolConfiguration::configurationWithPointSize_weight(
                    px as f64 * 0.8,
                    unsafe { NSFontWeightRegular },
                );
                if let Some(iv) = v.downcast_ref::<NSImageView>() {
                    iv.setSymbolConfiguration(Some(&cfg));
                    deactivate(&e.size_constraints);
                    e.size_constraints = activate(vec![
                        v.widthAnchor().constraintEqualToConstant(px as f64),
                        v.heightAnchor().constraintEqualToConstant(px as f64),
                    ]);
                } else if let Some(b) = v.downcast_ref::<NSButton>() {
                    b.setSymbolConfiguration(Some(&cfg));
                }
            }
            Prop::Value(x) => {
                if let Some(p) = v.downcast_ref::<NSProgressIndicator>() {
                    p.setDoubleValue(x.clamp(0.0, 1.0));
                }
            }
            Prop::Checked(c) => {
                let state = if c {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                };
                if let Some(s) = v.downcast_ref::<NSSwitch>() {
                    s.setState(state);
                } else if let Some(b) = v.downcast_ref::<NSButton>() {
                    b.setState(state);
                }
            }
            Prop::Visible(b) => v.setHidden(!b),
            Prop::Enabled(b) => {
                if let Some(c) = v.downcast_ref::<NSControl>() {
                    c.setEnabled(b);
                }
            }
            Prop::Spacing(s) => {
                if let Some(st) = e.stack() {
                    st.setSpacing(s as f64);
                } else if let Some(g) = v.downcast_ref::<NSGridView>() {
                    g.setRowSpacing(s as f64);
                    g.setColumnSpacing(s as f64);
                }
            }
            Prop::RowSpacing(s) => {
                if let Some(g) = v.downcast_ref::<NSGridView>() {
                    g.setRowSpacing(s as f64);
                }
            }
            Prop::ColumnSpacing(s) => {
                if let Some(g) = v.downcast_ref::<NSGridView>() {
                    g.setColumnSpacing(s as f64);
                }
            }
            Prop::AnimatedChildren(a) => e.animated = a,
            Prop::Homogeneous(h) => {
                if let Some(st) = e.stack() {
                    st.setDistribution(if h {
                        NSStackViewDistribution::FillEqually
                    } else {
                        NSStackViewDistribution::Fill
                    });
                }
            }
            // Les marges d'un layout deviennent ses `edgeInsets`.
            Prop::Margins(m) | Prop::Padding(m) => {
                if let Some(st) = e.stack() {
                    st.setEdgeInsets(NSEdgeInsets {
                        top: m.top as f64,
                        left: m.left as f64,
                        bottom: m.bottom as f64,
                        right: m.right as f64,
                    });
                    e.insets = m;
                    let children = e.children.clone();
                    drop(entries);
                    for c in children {
                        self.apply_fill(id, c);
                    }
                }
            }
            Prop::HExpand(b) => {
                e.hints.hexpand = b;
                drop(entries);
                self.refill(id);
            }
            Prop::VExpand(b) => {
                e.hints.vexpand = b;
                drop(entries);
                self.refill(id);
            }
            Prop::HAlign(a) => {
                e.hints.halign = a;
                if let Some(l) = v.downcast_ref::<NSTextField>() {
                    l.setAlignment(match a {
                        Align::Center => NSTextAlignment::Center,
                        Align::End => NSTextAlignment::Right,
                        _ => NSTextAlignment::Natural,
                    });
                }
                drop(entries);
                self.refill(id);
            }
            Prop::VAlign(a) => {
                e.hints.valign = a;
                drop(entries);
                self.refill(id);
            }
            Prop::MinSize { width, height } => {
                deactivate(&e.size_constraints);
                let mut c = Vec::new();
                if width > 0 {
                    c.push(
                        v.widthAnchor()
                            .constraintGreaterThanOrEqualToConstant(width as f64),
                    );
                    let pref = v.widthAnchor().constraintEqualToConstant(width as f64);
                    pref.setPriority(500.0);
                    c.push(pref);
                }
                if height > 0 {
                    c.push(
                        v.heightAnchor()
                            .constraintGreaterThanOrEqualToConstant(height as f64),
                    );
                }
                if let Some(w) = &win {
                    w.set_min_size(width as f64, height as f64);
                } else {
                    e.size_constraints = activate(c);
                }
            }
            Prop::DefaultSize { width, height } => {
                if let Some(w) = win {
                    w.set_default_size(width as f64, height as f64);
                }
            }
            Prop::GridCell {
                row,
                column,
                row_span,
                column_span,
            } => {
                e.hints.cell = (column, row, column_span.max(1), row_span.max(1));
            }
            Prop::TextStyle(TextStyle::Monospace) if e.kind == WidgetKind::TextEdit => {
                if let Some(inner) = &e.inner {
                    extra::set_monospace(inner);
                }
            }
            Prop::TextStyle(s) => {
                e.text_style = s;
                if let Some(l) = v.downcast_ref::<NSTextField>() {
                    l.setFont(Some(&text_font(s)));
                }
                if e.kind == WidgetKind::RichText {
                    refresh_rich(e);
                }
            }
            Prop::Tone(t) => {
                self.apply_tone(e, t);
                if e.kind == WidgetKind::RichText {
                    refresh_rich(e);
                }
            }
            Prop::Spans(spans) => {
                e.spans = spans;
                refresh_rich(e);
            }
            Prop::Selectable(on) => {
                if let Some(l) = v.downcast_ref::<NSTextField>() {
                    l.setSelectable(on);
                }
            }
            Prop::ButtonStyle(s) => {
                if let Some(b) = v.downcast_ref::<NSButton>() {
                    match s {
                        ButtonStyle::Standard => {}
                        ButtonStyle::Accent => {
                            b.setBezelColor(Some(&NSColor::controlAccentColor()))
                        }
                        ButtonStyle::Flat => b.setBordered(false),
                        ButtonStyle::Link => {
                            b.setBordered(false);
                            b.setContentTintColor(Some(&NSColor::linkColor()));
                        }
                        ButtonStyle::Tonal => b.setBezelColor(Some(
                            &NSColor::controlAccentColor().colorWithAlphaComponent(0.25),
                        )),
                        ButtonStyle::Destructive => b.setHasDestructiveAction(true),
                        ButtonStyle::Glass => {
                            if self.major >= 26 {
                                b.setBezelStyle(NSBezelStyle::Glass);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Prop::Material(m) => {
                if e.kind == WidgetKind::Card && e.material != m {
                    e.material = m;
                    self.install_card_background(e);
                }
            }
            Prop::Tint(c) => {
                if e.kind == WidgetKind::Card {
                    e.tint = c;
                    self.install_card_background(e);
                }
            }
            Prop::CornerRadius(r) => {
                if e.kind == WidgetKind::Card {
                    e.radius = r as f64;
                    self.install_card_background(e);
                }
            }
            Prop::Wrap(w) => {
                if let Some(l) = v.downcast_ref::<NSTextField>() {
                    if w {
                        l.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
                        l.setUsesSingleLineMode(false);
                        l.setMaximumNumberOfLines(0);
                        l.setContentCompressionResistancePriority_forOrientation(
                            250.0,
                            NSLayoutConstraintOrientation::Horizontal,
                        );
                    } else {
                        l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                        l.setMaximumNumberOfLines(1);
                    }
                }
            }
            Prop::StyleClass(_) => {}
            // Traitées en tête de `set_prop` (accessibility.rs).
            // Contrat mobile : `Touch` et `SoftKeyboard` ne sont pas déclarées ici.
            Prop::ReportTouch(_) | Prop::Keyboard(_) => nativeui_platform::report_unsupported_prop(
                nativeui_platform::Platform::MacOS,
                e.kind,
                &prop,
            ),
            Prop::AccessibleName(_)
            | Prop::AccessibleDescription(_)
            | Prop::AccessibleRole(_)
            | Prop::AccessibleLabelledBy(_)
            | Prop::AccessibleHidden(_)
            | Prop::AccessibleState(_) => {}
            Prop::Items(items) => extra::set_items(&v, &items),
            Prop::ListItems(items) => {
                if let (Some(inner), Some(src)) = (&e.inner, &e.source) {
                    extra::set_list_items(inner, src, &items);
                }
            }
            Prop::ListItemsSplice {
                index,
                remove,
                insert,
            } => {
                if let (Some(inner), Some(src)) = (&e.inner, &e.source) {
                    extra::splice_list_items(inner, src, index, remove, &insert);
                }
            }
            Prop::SelectedIndex(i) => {
                extra::set_selected(&v, e.inner.as_deref(), e.source.as_deref(), i)
            }
            Prop::ImageData(img) => extra::set_image(self.mtm, &v, img.as_ref()),
            Prop::DrawOps(ops) => {
                if let Some(c) = &e.canvas {
                    c.set_ops(ops);
                }
            }
            Prop::CanvasFont(f) => {
                if let Some(c) = &e.canvas {
                    c.set_font(&f);
                }
            }
            Prop::Cursor(shape) => {
                if let Some(c) = &e.canvas {
                    c.set_cursor(shape);
                }
            }
            Prop::CapturedShortcuts(list) => {
                if let Some(c) = &e.canvas {
                    c.set_captured(list);
                }
            }
            Prop::CaretRect(x, y, w, h) => {
                if let Some(c) = &e.canvas {
                    c.set_caret(x, y, w, h);
                }
            }
            Prop::PopupMenu { menu, x, y } => {
                let target = e.inner.clone().unwrap_or_else(|| v.clone());
                drop(entries);
                self.popup_menu(id, &target, &menu, x, y);
                return;
            }
            Prop::AcceptDrops(true) => {
                let emit = self.emitter();
                if let Some(w) = &win {
                    w.accept_file_drops(Box::new(move |paths| {
                        emit(UiEvent::FilesDropped {
                            id,
                            row: None,
                            paths,
                        })
                    }));
                } else if let (Some(src), Some(t)) = (
                    &e.source,
                    e.inner
                        .as_deref()
                        .and_then(|i| i.downcast_ref::<NSTableView>()),
                ) {
                    *objc2::DefinedClass::ivars(&**src).on_drop.borrow_mut() =
                        Some(Box::new(move |d| match d {
                            classes::Dropped::Row { from, to } => {
                                emit(UiEvent::RowDropped { id, from, to })
                            }
                            classes::Dropped::Files { row, paths } => {
                                emit(UiEvent::FilesDropped { id, row, paths })
                            }
                        }));
                    let types = objc2_foundation::NSArray::from_slice(&[
                        unsafe { objc2_app_kit::NSPasteboardTypeFileURL },
                        unsafe { objc2_app_kit::NSPasteboardTypeString },
                    ]);
                    t.registerForDraggedTypes(&types);
                    t.setDraggingSourceOperationMask_forLocal(
                        objc2_app_kit::NSDragOperation::Move,
                        true,
                    );
                }
            }
            Prop::AcceptDrops(false) | Prop::FollowEnd(false) | Prop::ReportViewport(false) => {}
            Prop::ReportViewport(true) => {
                if let Some(s) = v.downcast_ref::<objc2_app_kit::NSScrollView>() {
                    if !e.reports_viewport {
                        e.reports_viewport = true;
                        workbench::report_viewport(s, id, self.emitter());
                    }
                }
            }
            Prop::ScrollOffset(y) => {
                if let Some(s) = v.downcast_ref::<objc2_app_kit::NSScrollView>() {
                    workbench::scroll_to(s, y);
                }
            }
            Prop::FollowEnd(true) => {
                if let Some(s) = v.downcast_ref::<objc2_app_kit::NSScrollView>() {
                    workbench::follow_end(s);
                }
            }
            Prop::Compact(on) => {
                if let Some(t) = e
                    .inner
                    .as_deref()
                    .and_then(|i| i.downcast_ref::<NSTableView>())
                {
                    t.setRowHeight(if on { 22.0 } else { 26.0 });
                }
            }
            Prop::Focus => match &e.canvas {
                Some(c) => c.focus(),
                None => {
                    if let Some(w) = v.window() {
                        w.makeFirstResponder(Some(&v));
                    }
                }
            },
        }
    }
}
