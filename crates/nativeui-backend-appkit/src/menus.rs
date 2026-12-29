//! Menus contextuels et barre de menus de l'application.

use super::*;

impl AppKitBackend {
    /// Remplit le menu contextuel en cours d'ouverture, ou ouvre `menu` au
    /// point `(x, y)` de `view` au tour suivant de la boucle (le suivi d'un
    /// menu est bloquant : pas pendant le traitement d'un évènement).
    pub(crate) fn popup_menu(&self, id: WidgetId, view: &NSView, menu: &Menu, x: f32, y: f32) {
        let mut targets = Vec::new();
        let opening = OPENING
            .with(|o| o.borrow().clone())
            .filter(|(w, _)| *w == id);
        match opening {
            Some((_, m)) => self.fill_menu(&m, &menu.entries, id, &mut targets),
            None => {
                let m = NSMenu::new(self.mtm);
                self.fill_menu(&m, &menu.entries, id, &mut targets);
                let view = view.retain();
                let block = RcBlock::new(move |_t: NonNull<NSTimer>| {
                    m.popUpMenuPositioningItem_atLocation_inView(
                        None,
                        NSPoint::new(x as f64, y as f64),
                        Some(&view),
                    );
                });
                unsafe {
                    NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.0, false, &block)
                };
            }
        }
        *self.popup_targets.borrow_mut() = targets;
    }

    pub(crate) fn fill_menu(
        &self,
        menu: &NSMenu,
        entries: &[MenuEntry],
        window: WidgetId,
        targets: &mut Vec<Retained<Target>>,
    ) {
        let mtm = self.mtm;
        for e in entries {
            match e {
                MenuEntry::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
                MenuEntry::Submenu(m) => {
                    let sub = NSMenu::initWithTitle(NSMenu::alloc(mtm), &ns(&m.title));
                    self.fill_menu(&sub, &m.entries, window, targets);
                    let holder = unsafe {
                        NSMenuItem::initWithTitle_action_keyEquivalent(
                            NSMenuItem::alloc(mtm),
                            &ns(&m.title),
                            None,
                            &ns(""),
                        )
                    };
                    holder.setSubmenu(Some(&sub));
                    menu.addItem(&holder);
                }
                MenuEntry::Item(it) => {
                    let emit = self.emitter();
                    let aid = it.id.clone();
                    let t =
                        self.target(move |_| emit(UiEvent::ActionTriggered(window, aid.clone())));
                    let (key, mask) = it
                        .shortcut
                        .and_then(workbench::key_equivalent)
                        .unwrap_or((String::new(), NSEventModifierFlags::empty()));
                    let mi = unsafe {
                        NSMenuItem::initWithTitle_action_keyEquivalent(
                            NSMenuItem::alloc(mtm),
                            &ns(&it.title),
                            Some(Target::action()),
                            &ns(&key),
                        )
                    };
                    if !key.is_empty() {
                        mi.setKeyEquivalentModifierMask(mask);
                    }
                    unsafe { mi.setTarget(Some(&t)) };
                    mi.setEnabled(it.enabled);
                    menu.addItem(&mi);
                    targets.push(t);
                }
                other => {
                    nativeui_platform::report_unhandled(nativeui_platform::Platform::MacOS, other)
                }
            }
        }
        // Les entrées grisées le restent : pas de validation automatique.
        menu.setAutoenablesItems(false);
    }

    /// Volets dont la poignée attendait une taille (volet gardé en fin).
    pub(crate) fn place_pending_splits(&self, w: &MacWindow) {
        if let Some(c) = w.window.contentView() {
            c.layoutSubtreeIfNeeded();
        }
        for e in self.entries.borrow_mut().values_mut() {
            if let (Some((keep, Some(px))), Some(sv)) =
                (e.split, e.view.downcast_ref::<NSSplitView>())
            {
                if workbench::place(sv, keep, px) {
                    e.split = Some((keep, None));
                }
            }
        }
    }

    pub(crate) fn install_menu(&self) {
        let mtm = self.mtm;
        let name = NSProcessInfo::processInfo().processName().to_string();
        let bar = NSMenu::new(mtm);
        let item = |title: &str, action: Option<objc2::runtime::Sel>, key: &str| unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &ns(title),
                action,
                &ns(key),
            )
        };
        let submenu = |title: &str, items: Vec<Retained<NSMenuItem>>| {
            let m = NSMenu::initWithTitle(NSMenu::alloc(mtm), &ns(title));
            for i in items {
                m.addItem(&i);
            }
            let holder = item(title, None, "");
            holder.setSubmenu(Some(&m));
            bar.addItem(&holder);
            m
        };
        let sep = || NSMenuItem::separatorItem(mtm);
        submenu(
            &name,
            vec![
                item(
                    &format!("À propos de {name}"),
                    Some(sel!(orderFrontStandardAboutPanel:)),
                    "",
                ),
                sep(),
                item(&format!("Masquer {name}"), Some(sel!(hide:)), "h"),
                sep(),
                item(&format!("Quitter {name}"), Some(sel!(terminate:)), "q"),
            ],
        );
        let edit = submenu(
            "Édition",
            vec![
                item("Annuler", Some(sel!(undo:)), "z"),
                item("Rétablir", Some(sel!(redo:)), "Z"),
                sep(),
                item("Couper", Some(sel!(cut:)), "x"),
                item("Copier", Some(sel!(copy:)), "c"),
                item("Coller", Some(sel!(paste:)), "v"),
                item("Tout sélectionner", Some(sel!(selectAll:)), "a"),
            ],
        );
        // Menus de l'application ; un menu « Édition » complète le menu
        // standard (Annuler, Copier… restent gérés par AppKit).
        let mut targets = Vec::new();
        if let Some((window, menus)) = self.menus.borrow().clone() {
            for m in &menus {
                if m.title == "Édition" || m.title == "Edit" {
                    edit.addItem(&sep());
                    self.fill_menu(&edit, &m.entries, window, &mut targets);
                } else {
                    let menu = submenu(&m.title, vec![]);
                    self.fill_menu(&menu, &m.entries, window, &mut targets);
                }
            }
        }
        *self.menu_targets.borrow_mut() = targets;
        let view = submenu(
            "Présentation",
            vec![
                item(
                    "Afficher la barre latérale",
                    Some(sel!(toggleSidebar:)),
                    "s",
                ),
                item("Plein écran", Some(sel!(toggleFullScreen:)), "f"),
            ],
        );
        for i in view.itemArray().iter() {
            i.setKeyEquivalentModifierMask(
                NSEventModifierFlags::Control | NSEventModifierFlags::Command,
            );
        }
        let windows = submenu(
            "Fenêtre",
            vec![
                item("Réduire", Some(sel!(performMiniaturize:)), "m"),
                item("Zoom", Some(sel!(performZoom:)), ""),
            ],
        );
        self.app.setMainMenu(Some(&bar));
        self.app.setWindowsMenu(Some(&windows));
    }
}
