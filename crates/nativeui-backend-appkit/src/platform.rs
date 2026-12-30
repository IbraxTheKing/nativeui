//! Contrat `Backend` : capacités, boucle d'événements, minuteurs, services du
//! système (presse-papiers, dialogues, corbeille, notifications, annonces).

use nativeui_platform::{AccessibleInfo, GlobalShortcutToken, Screen, ShareContent, Shortcut, SystemInfo};
use super::*;

impl Backend for AppKitBackend {
    fn native(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn appearance(&self) -> nativeui_platform::Appearance {
        more::appearance(&self.app)
    }

    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        Ok(more::open_uri(uri)?)
    }

    fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        Ok(more::notify(title, body)?)
    }

    fn announce(&self, source: Option<WidgetId>, text: &str, politeness: nativeui_platform::Politeness) -> PlatformResult<()> {
        let view = source.and_then(|id| self.entries.borrow().get(&id).map(|e| e.view.clone()));
        accessibility::announce(self.mtm, view.as_deref(), text, politeness);
        Ok(())
    }

    fn locale(&self) -> String {
        more::locale()
    }

    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        canvas::clipboard_set(text);
        Ok(())
    }

    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        callback(canvas::clipboard_get());
        Ok(())
    }

    fn capabilities(&self) -> Capabilities {
        use NativeMaterial as N;
        let mut surface = vec![
            N::Vibrancy(VibrancyKind::Sidebar),
            N::Vibrancy(VibrancyKind::WindowBackground),
            N::Vibrancy(VibrancyKind::HudWindow),
            N::Vibrancy(VibrancyKind::Popover),
            N::Vibrancy(VibrancyKind::Menu),
        ];
        if self.major >= 26 {
            surface.insert(0, N::LiquidGlass(GlassStyle::Regular));
            surface.insert(1, N::LiquidGlass(GlassStyle::Clear));
        }
        let v = NSProcessInfo::processInfo().operatingSystemVersion();
        Capabilities {
            platform: Platform::MacOS,
            os_version: OsVersion::new(v.majorVersion as u32, v.minorVersion as u32, v.patchVersion as u32),
            toolkit: format!("AppKit (macOS {}.{})", v.majorVersion, v.minorVersion),
            // Le fond de fenêtre standard est celui du système ; la barre
            // latérale reçoit son matériau d'AppKit directement.
            window_materials: vec![],
            surface_materials: surface,
            sidebar_collapse: SidebarCollapse::Hide,
            features: Default::default(),
            // Compilé en CI ; pas encore lancé sur un Mac.
            validation: Validation::Conformance,
        }
        .with_supported(&[
            C::Widgets,
            C::Windows,
            C::MessageDialogs,
            C::FileDialogs,
            C::ClipboardWrite,
            C::ClipboardRead,
            C::OpenUri,
            C::SystemAppearance,
            C::Timers,
            C::Canvas,
            C::NativeBlur,
            C::SystemNotifications,
            C::Trash,
            C::RevealInFileManager,
            C::WindowCapture,
            C::WidgetBounds,
            C::CanvasIme,
            C::AdaptiveSidebar,
            C::ContextMenus,
            C::FileDrop,
            C::NativeAnimations,
            C::SwipeNavigation,
            C::RichText,
            C::WindowFocusEvents,
            C::Printing,
            C::Share,
            C::GlobalShortcuts,
            C::FileDrag,
            C::AccessibilityInspection,
            C::FocusEvents,
            C::ViewportEvents,
            C::IncrementalLists,
            C::AccessibilityAnnouncements,
            C::NativeHandles,
        ])
        .with(C::Accessibility, Support::partial("AccessibleHidden ne retire que la vue (pas son sous-arbre)"))
    }

    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
        SINK.with(|s| *s.borrow_mut() = Some(self.emitter()));
        self.watch_focus();
    }

    fn apply(&self, mutation: Mutation) {
        let _applying = Applying::enter(&self.applying);
        if matches!(mutation, Mutation::Set { prop: Prop::Focus, .. } | Mutation::Remove { .. } | Mutation::Present { .. } | Mutation::Close { .. }) {
            self.focus_may_move();
        }
        match mutation {
            Mutation::Create { id, kind } => self.create(id, kind),
            Mutation::Set { id, prop } => self.set_prop(id, prop),
            Mutation::Insert { parent, child, index } => self.insert(parent, child, index),
            Mutation::Remove { parent, child } => self.remove(parent, child),
            Mutation::Destroy { id } => self.destroy(id),
            Mutation::Present { window } if self.is_popup(window) => {
                let entries = self.entries.borrow();
                let Some(e) = entries.get(&window) else { return };
                let owner = more::owner(e);
                let anchor = owner.and_then(|o| entries.get(&o)).map(|o| o.view.clone());
                let owner_window = anchor.as_ref().and_then(|a| a.window()).or_else(|| {
                    entries.values().find_map(|x| x.window.as_ref().map(|w| w.window.clone()))
                });
                more::present(e, owner_window, anchor);
            }
            Mutation::Close { window } if self.is_popup(window) => {
                if let Some(e) = self.entries.borrow().get(&window) {
                    more::hide(e);
                }
            }
            Mutation::Present { window } => {
                let w = self.entries.borrow().get(&window).and_then(|e| e.window.clone());
                if let Some(w) = w {
                    w.present();
                    self.place_pending_splits(&w);
                }
            }
            Mutation::Close { window } => {
                let w = self.entries.borrow().get(&window).and_then(|e| e.window.clone());
                if let Some(w) = w {
                    w.window.orderOut(None);
                }
            }
        }
    }

    fn set_color_scheme(&self, scheme: ColorScheme) {
        let name = match scheme {
            ColorScheme::System => None,
            // SAFETY: constante du système, toujours définie.
            ColorScheme::Light => Some(unsafe { NSAppearanceNameAqua }),
            // SAFETY: constante du système, toujours définie.
            ColorScheme::Dark => Some(unsafe { NSAppearanceNameDarkAqua }),
        };
        let appearance = name.and_then(NSAppearance::appearanceNamed);
        self.app.setAppearance(appearance.as_deref());
        (self.emitter())(UiEvent::Appearance(more::appearance(&self.app)));
    }

    /// Convention macOS : l'accent est choisi par l'utilisateur dans les
    /// Réglages Système ; une app ne le remplace pas à l'exécution.
    fn set_accent_color(&self, _color: Option<Color>) {}

    fn run(&self) {
        self.install_menu();
        #[allow(deprecated)]
        self.app.activateIgnoringOtherApps(true);
        self.app.run();
    }

    fn quit(&self) {
        self.app.stop(None);
        // `stop:` n'agit qu'au prochain événement : on en poste un.
        if let Some(ev) = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined,
            NSPoint::new(0.0, 0.0),
            NSEventModifierFlags::empty(),
            0.0,
            0,
            None,
            0,
            0,
            0,
        ) {
            self.app.postEvent_atStart(&ev, true);
        }
    }

    fn show_dialog(&self, parent: Option<WidgetId>, dialog: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        system::show_dialog(self.mtm, self.parent_window(parent), dialog, done);
        Ok(())
    }

    fn show_file_dialog(&self, parent: Option<WidgetId>, dialog: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        system::show_file_dialog(self.mtm, self.parent_window(parent), dialog, done);
        Ok(())
    }

    fn accessible_info(&self, id: WidgetId) -> PlatformResult<Option<AccessibleInfo>> {
        let entries = self.entries.borrow();
        let view: Option<Retained<NSView>> = entries.get(&id).map(|e| match (&e.canvas, &e.inner) {
            (Some(c), _) => Retained::into_super(c.clone()),
            (None, Some(i)) => i.clone(),
            _ => e.view.clone(),
        });
        drop(entries);
        Ok(view.map(|v| crate::accessibility::info(&v)))
    }

    fn bounds(&self, id: WidgetId) -> PlatformResult<Option<Rect>> {
        let v = {
            let entries = self.entries.borrow();
            let Some(e) = entries.get(&id) else { return Ok(None) };
            // Une fenêtre : la zone de son contenu.
            match &e.window {
                Some(w) => w.window.contentView(),
                None => Some(e.view.clone()),
            }
        };
        let Some(v) = v else { return Ok(None) };
        let Some(content) = v.window().and_then(|w| w.contentView()) else { return Ok(None) };
        if v.isHiddenOrHasHiddenAncestor() {
            return Ok(None);
        }
        // Avant la mise en page, une vue a déjà une taille mais pas de place.
        // `entries` est libre : la mise en page peut émettre des événements.
        content.layoutSubtreeIfNeeded();
        let r = v.convertRect_toView(v.bounds(), Some(&content));
        // Origine en haut à gauche, comme sur les autres systèmes.
        let y = if content.isFlipped() { r.origin.y } else { content.bounds().size.height - r.origin.y - r.size.height };
        Ok(Some(Rect::new(r.origin.x, y, r.size.width, r.size.height)))
    }

    fn move_to_trash(&self, path: &Path) -> PlatformResult<()> {
        Ok(system::move_to_trash(path)?)
    }

    fn reveal_in_file_manager(&self, path: &Path) -> PlatformResult<()> {
        Ok(system::reveal(path)?)
    }

    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        let key = self.next_timer.get();
        self.next_timer.set(key + 1);
        let cb = RefCell::new(callback);
        let timers = self.timers.clone();
        let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
            let keep = (cb.borrow_mut())();
            if !keep {
                // SAFETY: AppKit donne un pointeur valide pendant l'appel du bloc.
                unsafe { timer.as_ref().invalidate() };
                timers.borrow_mut().remove(&key);
            }
        });
        // SAFETY: le bloc est appelé sur ce thread, le principal.
        let timer = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_repeats_block(interval_ms.max(1) as f64 / 1000.0, true, &block)
        };
        self.timers.borrow_mut().insert(key, timer);
        TimerToken(key)
    }

    fn stop_timer(&self, token: TimerToken) {
        if let Some(t) = self.timers.borrow_mut().remove(&token.0) {
            t.invalidate();
        }
    }

    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        Arc::new(MainQueue)
    }

    fn print_pdf(&self, parent: Option<WidgetId>, title: &str, pdf: &Path, done: Box<dyn FnOnce(PlatformResult<bool>)>) -> PlatformResult<()> {
        let op = system::print_operation(self.mtm, title, pdf)?;
        // Le panneau est modal et rend la main une fois fermé : l'ouvrir au
        // tour suivant, pour ne pas bloquer l'appelant.
        let _ = parent;
        system::later(move || done(Ok(op.runOperation())));
        Ok(())
    }

    fn share(&self, parent: Option<WidgetId>, content: &ShareContent) -> PlatformResult<()> {
        let window = self.parent_window(parent).ok_or("aucune fenêtre d'où partager")?;
        let view = parent.and_then(|id| self.native_view(id)).or_else(|| window.contentView()).ok_or("aucune vue d'où partager")?;
        system::share(self.mtm, &view, content);
        Ok(())
    }

    fn register_global_shortcut(&self, shortcut: &Shortcut, _description: &str, pressed: Rc<dyn Fn()>, ready: Box<dyn FnOnce(PlatformResult<()>)>) -> PlatformResult<GlobalShortcutToken> {
        let token = hotkeys::register(shortcut, pressed)?;
        system::later(move || ready(Ok(())));
        Ok(token)
    }

    fn unregister_global_shortcut(&self, token: GlobalShortcutToken) {
        hotkeys::unregister(token);
    }

    fn system_info(&self) -> SystemInfo {
        let mut info = SystemInfo::basic("macOS");
        info.device_model = system::device_model();
        info.memory_bytes = Some(NSProcessInfo::processInfo().physicalMemory());
        let screens = NSScreen::screens(self.mtm);
        // Origine en haut à gauche de l'écran principal, comme ailleurs.
        let top = screens.firstObject().map_or(0.0, |s| s.frame().size.height);
        for s in screens.iter() {
            let f = s.frame();
            info.screens.push(Screen {
                bounds: Rect::new(f.origin.x, top - f.origin.y - f.size.height, f.size.width, f.size.height),
                scale: s.backingScaleFactor(),
                refresh_rate: Some(s.maximumFramesPerSecond() as f64).filter(|r| *r > 0.0),
            });
        }
        info
    }

    fn grab_to_png(&self, window: WidgetId, path: &Path) -> PlatformResult<()> {
        let w = self.entries.borrow().get(&window).and_then(|e| e.window.clone()).ok_or("fenêtre inconnue")?;
        let content = w.window.contentView().ok_or("pas de contenu")?;
        // La vue de cadre inclut la barre de titre et la toolbar.
        // SAFETY: la vue parente garde la vue : elle est vivante.
        let frame = unsafe { content.superview() }.unwrap_or(content);
        let bounds = frame.bounds();
        let rep = frame.bitmapImageRepForCachingDisplayInRect(bounds).ok_or("rendu impossible")?;
        frame.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
        // SAFETY: sans propriété, rien à typer.
        let data = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }
            .ok_or("encodage PNG impossible")?;
        Ok(std::fs::write(path, data.to_vec())?)
    }
}

struct MainQueue;

impl Dispatcher for MainQueue {
    fn invoke(&self, f: Box<dyn FnOnce() + Send + 'static>) {
        dispatch2::DispatchQueue::main().exec_async(f);
    }
}
