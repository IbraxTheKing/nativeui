//! Contrat `Backend` : capacités, boucle d'événements, minuteurs, services du
//! système (presse-papiers, dialogues, corbeille, notifications, annonces).

use super::*;

impl Backend for GtkBackend {
    fn native(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            platform: Platform::Linux,
            os_version: OsVersion::new(
                gtk::major_version(),
                gtk::minor_version(),
                gtk::micro_version(),
            ),
            toolkit: format!(
                "GTK {}.{} / libadwaita {}.{}",
                gtk::major_version(),
                gtk::minor_version(),
                adw::major_version(),
                adw::minor_version()
            ),
            window_materials: vec![],
            surface_materials: vec![],
            sidebar_collapse: SidebarCollapse::Hide,
            features: BTreeMap::new(),
            // Suite commune `nativeui-conformance` réussie (CI Linux, Xvfb).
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
            C::SystemNotifications,
            C::Trash,
            C::RevealInFileManager,
            C::WidgetBounds,
            C::WindowCapture,
            C::CanvasIme,
            C::NativeAnimations,
            C::AdaptiveSidebar,
            C::ContextMenus,
            C::FileDrop,
            C::RichText,
            C::ViewportEvents,
            C::IncrementalLists,
            C::Accessibility,
            C::AccessibilityAnnouncements,
            C::NativeHandles,
        ])
        .with(
            C::NativeBlur,
            Support::unsupported("GNOME ne propose pas de matériau translucide"),
        )
    }

    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
        // Thème du système et réglage « animations » suivis en direct.
        let emit = self.emitter();
        let sm = adw::StyleManager::default();
        let e = emit.clone();
        sm.connect_dark_notify(move |_| e(UiEvent::Appearance(current_appearance())));
        let e = emit.clone();
        sm.connect_high_contrast_notify(move |_| e(UiEvent::Appearance(current_appearance())));
        if let Some(settings) = gtk::Settings::default() {
            let e = emit;
            settings.connect_gtk_enable_animations_notify(move |_| {
                e(UiEvent::Appearance(current_appearance()))
            });
        }
    }

    fn appearance(&self) -> Appearance {
        current_appearance()
    }

    fn bounds(&self, id: WidgetId) -> PlatformResult<Option<Rect>> {
        let entries = self.entries.borrow();
        let rect = (|| {
            let w = entries.get(&id)?.root();
            let root = w.root()?;
            let b = w.compute_bounds(root.upcast_ref::<gtk::Widget>())?;
            Some(Rect::new(
                b.x() as f64,
                b.y() as f64,
                b.width() as f64,
                b.height() as f64,
            ))
        })();
        Ok(rect)
    }

    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        gtk::UriLauncher::new(uri).launch(gtk::Window::NONE, gtk::gio::Cancellable::NONE, |_| {});
        Ok(())
    }

    /// Envoi asynchrone : `Ok` signifie « demande transmise » ; un bureau
    /// sans service de notifications l'ignore (comportement du système).
    fn announce(
        &self,
        source: Option<WidgetId>,
        text: &str,
        politeness: nativeui_platform::Politeness,
    ) -> PlatformResult<()> {
        let widget = source
            .and_then(|id| self.entries.borrow().get(&id).map(|e| e.widget.clone()))
            .or_else(|| {
                let tops = gtk::Window::list_toplevels();
                let active = tops
                    .iter()
                    .find(|w| {
                        w.downcast_ref::<gtk::Window>()
                            .is_some_and(|w| w.is_active())
                    })
                    .cloned();
                active.or_else(|| tops.into_iter().next())
            });
        match widget {
            Some(w) => {
                accessibility::announce(&w, text, politeness);
                Ok(())
            }
            None => Err(nativeui_platform::PlatformError::Failed(
                "aucune fenêtre pour porter l'annonce".into(),
            )),
        }
    }

    fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        // Service de notifications du bureau (org.freedesktop.Notifications).
        let (title, body) = (title.to_string(), body.to_string());
        gtk::gio::bus_get(
            gtk::gio::BusType::Session,
            gtk::gio::Cancellable::NONE,
            move |c| {
                let Ok(c) = c else { return };
                let hints = glib::VariantDict::new(None);
                let args = (
                    "",
                    0u32,
                    "preferences-system-notifications-symbolic",
                    title.as_str(),
                    body.as_str(),
                    Vec::<String>::new(),
                    hints.end(),
                    -1i32,
                )
                    .to_variant();
                c.call(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    "org.freedesktop.Notifications",
                    "Notify",
                    Some(&args),
                    None,
                    gtk::gio::DBusCallFlags::NONE,
                    -1,
                    gtk::gio::Cancellable::NONE,
                    |_| {},
                );
            },
        );
        Ok(())
    }

    fn locale(&self) -> String {
        // glib donne « fr_FR.UTF-8 », ou « C » sans réglage ; le contrat veut « fr-FR ».
        let name = glib::language_names()
            .first()
            .map(|s| s.to_string())
            .unwrap_or_default();
        match name.split(['.', '@']).next() {
            Some("" | "C" | "POSIX") | None => "en".into(),
            Some(n) => n.replace('_', "-"),
        }
    }

    fn apply(&self, mutation: Mutation) {
        self.applying.set(self.applying.get() + 1);
        self.apply_inner(mutation);
        self.applying.set(self.applying.get() - 1);
    }

    fn set_color_scheme(&self, scheme: ColorScheme) {
        adw::StyleManager::default().set_color_scheme(match scheme {
            ColorScheme::System => adw::ColorScheme::Default,
            ColorScheme::Light => adw::ColorScheme::ForceLight,
            ColorScheme::Dark => adw::ColorScheme::ForceDark,
        });
    }

    fn set_accent_color(&self, color: Option<Color>) {
        let css = match color {
            Some(c) => format!(
                "@define-color accent_bg_color {0};\n@define-color accent_color {0};\n@define-color accent_fg_color #ffffff;\n",
                c.to_hex()
            ),
            None => String::new(),
        };
        self.accent_provider.load_from_string(&css);
    }

    fn run(&self) {
        self.main_loop.run();
    }

    fn quit(&self) {
        self.main_loop.quit();
    }

    fn start_timer(&self, interval_ms: u64, mut callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        let key = self.next_timer.get();
        self.next_timer.set(key + 1);
        let timers = self.timers.clone();
        let sid = glib::timeout_add_local(Duration::from_millis(interval_ms.max(1)), move || {
            if callback() {
                glib::ControlFlow::Continue
            } else {
                timers.borrow_mut().remove(&key);
                glib::ControlFlow::Break
            }
        });
        self.timers.borrow_mut().insert(key, sid);
        TimerToken(key)
    }

    fn stop_timer(&self, token: TimerToken) {
        if let Some(sid) = self.timers.borrow_mut().remove(&token.0) {
            sid.remove();
        }
    }

    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        Arc::new(GlibDispatcher)
    }

    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        let d = gdk::Display::default().ok_or("aucun écran GDK")?;
        d.clipboard().set_text(text);
        Ok(())
    }

    fn request_clipboard_text(
        &self,
        callback: Box<dyn FnOnce(Option<String>)>,
    ) -> PlatformResult<()> {
        let d = gdk::Display::default().ok_or("aucun écran GDK")?;
        d.clipboard()
            .read_text_async(None::<&gtk::gio::Cancellable>, move |r| {
                callback(r.ok().flatten().map(|t| t.to_string()));
            });
        Ok(())
    }

    fn show_dialog(
        &self,
        parent: Option<WidgetId>,
        dialog: Dialog,
        done: Box<dyn FnOnce(DialogResponse)>,
    ) -> PlatformResult<()> {
        let w = self
            .parent_window(parent)
            .map(|w| w.upcast::<gtk::Widget>());
        system::show_dialog(w, dialog, done);
        Ok(())
    }

    fn show_file_dialog(
        &self,
        parent: Option<WidgetId>,
        dialog: FileDialog,
        done: Box<dyn FnOnce(Vec<PathBuf>)>,
    ) -> PlatformResult<()> {
        system::show_file_dialog(self.parent_window(parent), dialog, done);
        Ok(())
    }

    fn move_to_trash(&self, path: &Path) -> PlatformResult<()> {
        Ok(system::move_to_trash(path)?)
    }

    fn reveal_in_file_manager(&self, path: &Path) -> PlatformResult<()> {
        Ok(system::reveal(self.parent_window(None), path)?)
    }

    fn grab_to_png(&self, window: WidgetId, path: &Path) -> PlatformResult<()> {
        let entries = self.entries.borrow();
        let parts = entries
            .get(&window)
            .and_then(|e| e.window.as_ref())
            .ok_or("fenêtre inconnue")?;
        let w = parts.widget();
        let (width, height) = (w.width(), w.height());
        if width <= 0 || height <= 0 {
            return Err("fenêtre non affichée".into());
        }
        let paintable = gtk::WidgetPaintable::new(Some(&w));
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(&snapshot, width as f64, height as f64);
        let node = snapshot.to_node().ok_or("rendu vide")?;
        let renderer = w
            .native()
            .and_then(|n| n.renderer())
            .ok_or("aucun renderer")?;
        let texture = renderer.render_texture(
            &node,
            Some(&graphene::Rect::new(0.0, 0.0, width as f32, height as f32)),
        );
        texture.save_to_png(path).map_err(|e| e.to_string().into())
    }
}

fn current_appearance() -> Appearance {
    let sm = adw::StyleManager::default();
    let animations = gtk::Settings::default()
        .map(|s| s.is_gtk_enable_animations())
        .unwrap_or(true);
    Appearance {
        dark: sm.is_dark(),
        accent: None,
        reduced_motion: !animations,
        high_contrast: sm.is_high_contrast(),
    }
}

struct GlibDispatcher;

impl Dispatcher for GlibDispatcher {
    fn invoke(&self, f: Box<dyn FnOnce() + Send + 'static>) {
        glib::MainContext::default().invoke(f);
    }
}
