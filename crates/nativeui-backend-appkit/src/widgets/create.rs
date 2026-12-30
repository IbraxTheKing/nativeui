//! Création des vues AppKit pour chaque `WidgetKind`, fond des cartes, tons.

use crate::*;

impl AppKitBackend {
    // ── Création ─────────────────────────────────────────────────────────

    pub(crate) fn create(&self, id: WidgetId, kind: WidgetKind) {
        let mtm = self.mtm;
        let emit = self.emitter();
        let entry = match kind {
            WidgetKind::Slider
            | WidgetKind::NumberField
            | WidgetKind::CheckBox
            | WidgetKind::DatePicker
            | WidgetKind::Expander
            | WidgetKind::Tree
            | WidgetKind::Flow
            | WidgetKind::Overlay
            | WidgetKind::InfoBar
            | WidgetKind::Spinner
            | WidgetKind::Dialog
            | WidgetKind::Popover => more::create(mtm, id, kind, emit),
            WidgetKind::Window => {
                let w = MacWindow::new(mtm, id, emit);
                let mut e = Entry::new(kind, w.host.clone());
                e.window = Some(w);
                e
            }
            WidgetKind::Box(o) => {
                let s = new_stack(mtm, o);
                let mut e = Entry::new(kind, Retained::into_super(s.clone()));
                e.host = Some(Retained::into_super(s));
                e
            }
            WidgetKind::Grid => {
                let g = NSGridView::new(mtm);
                g.setTranslatesAutoresizingMaskIntoConstraints(false);
                let v: Retained<NSView> = Retained::into_super(g);
                let mut e = Entry::new(kind, v.clone());
                e.host = Some(v);
                e
            }
            WidgetKind::Card => {
                let root = NSView::new(mtm);
                root.setTranslatesAutoresizingMaskIntoConstraints(false);
                let inner = new_stack(mtm, Orientation::Vertical);
                let mut e = Entry::new(kind, root);
                e.host = Some(Retained::into_super(inner));
                self.install_card_background(&mut e);
                e
            }
            WidgetKind::Splitter(o) => {
                let sv = workbench::SplitView::new(mtm, o);
                let v: Retained<NSView> = sv.into_super().into_super();
                let mut e = Entry::new(kind, v.clone());
                e.host = Some(v);
                e
            }
            WidgetKind::Canvas => {
                let c = canvas::NuiCanvas::new(mtm, id, emit.clone());
                c.setTranslatesAutoresizingMaskIntoConstraints(false);
                let mut e = Entry::new(kind, Retained::into_super(c.clone()));
                e.hints.hexpand = true;
                e.hints.vexpand = true;
                e.canvas = Some(c);
                e
            }
            WidgetKind::TabView => {
                let t = workbench::tab_view(mtm);
                let mut e = Entry::new(kind, Retained::into_super(t.outer.clone()));
                e.tabs = Some(t);
                e
            }
            WidgetKind::Stack => {
                let v = Retained::into_super(crate::pages::NuiPages::new(mtm, id, emit.clone()));
                let mut e = Entry::new(kind, v.clone());
                e.host = Some(v);
                e
            }
            WidgetKind::ScrollArea => {
                let scroll = NSScrollView::new(mtm);
                scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
                scroll.setHasVerticalScroller(true);
                scroll.setAutohidesScrollers(true);
                scroll.setDrawsBackground(false);
                let doc = FlippedView::new(mtm);
                doc.setTranslatesAutoresizingMaskIntoConstraints(false);
                scroll.setDocumentView(Some(&doc));
                let clip = scroll.contentView();
                activate(vec![
                    doc.leadingAnchor().constraintEqualToAnchor(&clip.leadingAnchor()),
                    doc.topAnchor().constraintEqualToAnchor(&clip.topAnchor()),
                    doc.widthAnchor().constraintEqualToAnchor(&clip.widthAnchor()),
                    doc.heightAnchor().constraintGreaterThanOrEqualToAnchor(&clip.heightAnchor()),
                ]);
                let mut e = Entry::new(kind, Retained::into_super(scroll));
                e.host = Some(Retained::into_super(doc));
                e
            }
            WidgetKind::Label => {
                let l = NSTextField::labelWithString(&ns(""), mtm);
                l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                Entry::new(kind, Retained::into_super(Retained::into_super(l)))
            }
            WidgetKind::RichText => Entry::new(kind, Retained::into_super(Retained::into_super(rich::field(mtm)))),
            WidgetKind::Badge => {
                let b = NSBox::new(mtm);
                b.setBoxType(NSBoxType::Custom);
                b.setTitlePosition(NSTitlePosition::NoTitle);
                b.setBorderWidth(0.0);
                b.setCornerRadius(9.0);
                b.setContentViewMargins(NSSize::new(8.0, 2.0));
                let l = NSTextField::labelWithString(&ns(""), mtm);
                l.setFont(Some(&NSFont::boldSystemFontOfSize(11.0)));
                l.setAlignment(NSTextAlignment::Center);
                b.setContentView(Some(&l));
                b.setTranslatesAutoresizingMaskIntoConstraints(false);
                let mut e = Entry::new(kind, Retained::into_super(b));
                e.label = Some(l);
                e.hints.halign = Align::Start;
                self.apply_tone(&mut e, Tone::Neutral);
                e
            }
            WidgetKind::Button => {
                let em = emit.clone();
                let t = self.target(move |_| em(UiEvent::Clicked(id)));
                // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
                // référence faible, est gardée avec le contrôle.
                let b = unsafe { NSButton::buttonWithTitle_target_action(&ns(""), Some(&t), Some(sel!(fire:)), mtm) };
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(b)));
                e.retain.push(Retained::into_super(t));
                e.hints.halign = Align::Start;
                e
            }
            WidgetKind::LineEdit => {
                let f = NSTextField::textFieldWithString(&ns(""), mtm);
                let em = emit.clone();
                let d = TextDelegate::new(mtm, move |s| em(UiEvent::TextChanged(id, s)));
                // SAFETY: référence faible vers un objet du bon type, gardé avec la vue.
                unsafe { f.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*d))) };
                let em = emit.clone();
                let t = self.target(move |_| em(UiEvent::Activated(id)));
                // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
                // référence faible, est gardée avec le contrôle.
                unsafe {
                    f.setTarget(Some(&t));
                    f.setAction(Some(sel!(fire:)));
                }
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(f)));
                e.retain.push(Retained::into_super(d));
                e.retain.push(Retained::into_super(t));
                e
            }
            WidgetKind::PasswordField => {
                let f = NSSecureTextField::new(mtm);
                let em = emit.clone();
                let d = TextDelegate::new(mtm, move |s| em(UiEvent::TextChanged(id, s)));
                // SAFETY: référence faible vers un objet du bon type, gardé avec la vue.
                unsafe { f.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*d))) };
                let em = emit.clone();
                let t = self.target(move |_| em(UiEvent::Activated(id)));
                // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
                // référence faible, est gardée avec le contrôle.
                unsafe {
                    f.setTarget(Some(&t));
                    f.setAction(Some(sel!(fire:)));
                }
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(Retained::into_super(f))));
                e.retain.push(Retained::into_super(d));
                e.retain.push(Retained::into_super(t));
                e
            }
            WidgetKind::SearchField => {
                let f = NSSearchField::new(mtm);
                f.setSendsSearchStringImmediately(true);
                let em = emit.clone();
                let t = self.target(move |sender| {
                    if let Some(f) = sender.and_then(|s| s.downcast_ref::<NSTextField>()) {
                        em(UiEvent::TextChanged(id, f.stringValue().to_string()));
                    }
                });
                // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
                // référence faible, est gardée avec le contrôle.
                unsafe {
                    f.setTarget(Some(&t));
                    f.setAction(Some(sel!(fire:)));
                }
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(Retained::into_super(f))));
                e.retain.push(Retained::into_super(t));
                e
            }
            WidgetKind::Switch => {
                let s = NSSwitch::new(mtm);
                let em = emit.clone();
                let t = self.target(move |sender| {
                    if let Some(s) = sender.and_then(|s| s.downcast_ref::<NSSwitch>()) {
                        em(UiEvent::Toggled(id, s.state() == NSControlStateValueOn));
                    }
                });
                // SAFETY: l'action existe et prend l'émetteur ; la cible, tenue par une
                // référence faible, est gardée avec le contrôle.
                unsafe {
                    s.setTarget(Some(&t));
                    s.setAction(Some(sel!(fire:)));
                }
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(s)));
                e.retain.push(Retained::into_super(t));
                e.hints.halign = Align::Start;
                e
            }
            WidgetKind::ProgressBar => {
                let p = NSProgressIndicator::new(mtm);
                p.setStyle(NSProgressIndicatorStyle::Bar);
                p.setIndeterminate(false);
                p.setMinValue(0.0);
                p.setMaxValue(1.0);
                Entry::new(kind, Retained::into_super(p))
            }
            WidgetKind::Icon => {
                let iv = NSImageView::new(mtm);
                let mut e = Entry::new(kind, Retained::into_super(Retained::into_super(iv)));
                e.hints.halign = Align::Start;
                e
            }
            WidgetKind::Separator => {
                let b = NSBox::new(mtm);
                b.setBoxType(NSBoxType::Separator);
                Entry::new(kind, Retained::into_super(b))
            }
            WidgetKind::Native => Entry::new(kind, NSView::new(mtm)),
            WidgetKind::Spacer => Entry::new(kind, NSView::new(mtm)),
            WidgetKind::TextEdit
            | WidgetKind::Image
            | WidgetKind::ComboBox
            | WidgetKind::Segmented
            | WidgetKind::ItemList => {
                let b = match kind {
                    WidgetKind::TextEdit => extra::text_edit(mtm, id, emit),
                    WidgetKind::Image => extra::image(mtm),
                    WidgetKind::ComboBox => extra::combo(mtm, id, emit),
                    WidgetKind::Segmented => extra::segmented(mtm, id, emit),
                    _ => extra::item_list(mtm, id, emit),
                };
                let mut e = Entry::new(kind, b.view);
                e.inner = b.inner;
                e.retain = b.retain;
                e.source = b.source;
                if kind == WidgetKind::Segmented || kind == WidgetKind::ComboBox {
                    e.hints.halign = Align::Start;
                }
                e
            }
        };
        // La vue racine d'une fenêtre suit la fenêtre par son masque : sans lui,
        // rien ne lui donnait de taille et son contenu se réduisait à rien.
        if entry.window.is_none() {
            entry.view.setTranslatesAutoresizingMaskIntoConstraints(false);
        }
        look::apply_ui_font(&entry.view);
        self.entries.borrow_mut().insert(id, entry);
    }

    // ── Cartes ───────────────────────────────────────────────────────────

    /// (Ré)installe le fond d'une carte selon son matériau.
    pub(crate) fn install_card_background(&self, e: &mut Entry) {
        let mtm = self.mtm;
        let inner = e.host.clone().unwrap();
        deactivate(&e.bg_constraints);
        e.bg_constraints.clear();
        inner.removeFromSuperview();
        if let Some(old) = e.bg.take() {
            old.removeFromSuperview();
        }
        let root = e.view.clone();
        let bg: Retained<NSView> = match e.material {
            NativeMaterial::LiquidGlass(style) if self.major >= 26 => {
                let g = NSGlassEffectView::new(mtm);
                g.setStyle(match style {
                    GlassStyle::Regular => NSGlassEffectViewStyle::Regular,
                    GlassStyle::Clear => NSGlassEffectViewStyle::Clear,
                    _ => NSGlassEffectViewStyle::Regular,
                });
                g.setCornerRadius(e.radius.max(16.0));
                if let Some(t) = e.tint {
                    g.setTintColor(Some(&color(t)));
                }
                g.setContentView(Some(&inner));
                Retained::into_super(g)
            }
            NativeMaterial::Vibrancy(kind) => {
                let v = NSVisualEffectView::new(mtm);
                v.setMaterial(match kind {
                    VibrancyKind::Sidebar => NSVisualEffectMaterial::Sidebar,
                    VibrancyKind::WindowBackground => NSVisualEffectMaterial::WindowBackground,
                    VibrancyKind::HudWindow => NSVisualEffectMaterial::HUDWindow,
                    VibrancyKind::Popover => NSVisualEffectMaterial::Popover,
                    VibrancyKind::Menu => NSVisualEffectMaterial::Menu,
                    _ => NSVisualEffectMaterial::WindowBackground,
                });
                v.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
                v.setState(NSVisualEffectState::FollowsWindowActiveState);
                v.setWantsLayer(true);
                #[cfg(target_os = "macos")]
                if let Some(layer) = v.layer() {
                    layer.setCornerRadius(e.radius);
                    layer.setMasksToBounds(true);
                }
                v.addSubview(&inner);
                Retained::into_super(v)
            }
            _ => {
                // Carte standard : boîte remplie, comme les groupes des Réglages.
                let b = NSBox::new(mtm);
                b.setBoxType(NSBoxType::Custom);
                b.setTitlePosition(NSTitlePosition::NoTitle);
                b.setBorderWidth(0.0);
                b.setCornerRadius(e.radius);
                let fill = match e.tint {
                    Some(t) => color(t),
                    None if self.major >= 14 => NSColor::quaternarySystemFillColor(),
                    None => NSColor::controlBackgroundColor(),
                };
                b.setFillColor(&fill);
                root.addSubview(&b);
                root.addSubview(&inner);
                e.bg_constraints.extend(pin_edges(&inner, &root));
                e.bg_constraints.extend(pin_edges(&b, &root));
                e.bg = Some(Retained::into_super(b));
                return;
            }
        };
        root.addSubview(&bg);
        e.bg_constraints.extend(pin_edges(&bg, &root));
        e.bg_constraints.extend(pin_edges(&inner, &bg));
        e.bg = Some(bg);
    }

    // ── Propriétés ───────────────────────────────────────────────────────

    pub(crate) fn apply_tone(&self, e: &mut Entry, t: Tone) {
        e.tone = t;
        let c = tone_color(t);
        match e.kind {
            WidgetKind::Badge => {
                if let Some(b) = e.view.downcast_ref::<NSBox>() {
                    let fill = if t == Tone::Neutral { NSColor::quaternaryLabelColor() } else { c.colorWithAlphaComponent(0.2) };
                    b.setFillColor(&fill);
                }
                if let Some(l) = &e.label {
                    l.setTextColor(Some(&c));
                }
            }
            WidgetKind::Label => {
                if let Some(l) = e.view.downcast_ref::<NSTextField>() {
                    l.setTextColor(Some(&c));
                }
            }
            WidgetKind::Icon => {
                if let Some(i) = e.view.downcast_ref::<NSImageView>() {
                    i.setContentTintColor(if t == Tone::Neutral { None } else { Some(&c) });
                }
            }
            // macOS : les jauges suivent toujours l'accent de l'utilisateur.
            _ => {}
        }
    }

}
