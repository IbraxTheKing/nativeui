//! Contrat [`Backend`] et services du système.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio, AVMediaTypeVideo};
use objc2_core_graphics::{CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo};
use objc2_core_location::{CLAuthorizationStatus, CLLocationManager, CLLocationManagerDelegate};
use objc2_foundation::*;
use objc2_photos::{PHAccessLevel, PHAuthorizationStatus, PHPhotoLibrary};
use objc2_ui_kit::*;
use objc2_uniform_type_identifiers::{UTType, UTTypeItem};
use objc2_user_notifications::*;

use nativeui_platform::{Capability as C, *};

use super::classes::{Picker, ORIENTATIONS};
use super::style::{self, ns};
use super::{app, emit, UiKitBackend};

/// Transporte une closure créée sur le thread principal jusqu'à la file
/// principale, donc jusqu'à ce même thread.
struct MainOnly<F>(F);
// SAFETY: voir ci-dessus ; `on_main` et `MainReply` sont les seuls usages.
unsafe impl<F> Send for MainOnly<F> {}

impl<F: FnOnce()> MainOnly<F> {
    fn call(self) {
        (self.0)()
    }
}

/// Closure à donner à la file principale, depuis le thread principal.
pub fn on_main(f: impl FnOnce() + 'static) -> impl FnOnce() + Send + 'static {
    debug_assert!(MainThreadMarker::new().is_some());
    let f = MainOnly(f);
    move || f.call()
}

type Done<T> = Rc<RefCell<Option<Box<dyn FnOnce(T)>>>>;

/// Réponse attendue d'un service qui rappelle depuis n'importe quel thread :
/// la closure reste sur le thread principal, seule la valeur voyage.
fn reply<T: Send + 'static>(done: Box<dyn FnOnce(T)>) -> impl Fn(T) + 'static {
    let slot: Done<T> = Rc::new(RefCell::new(Some(done)));
    // Le système ne libère le bloc qu'après l'appel : la dernière référence
    // est toujours rendue par la file principale.
    let slot = std::mem::ManuallyDrop::new(slot);
    let raw = Rc::as_ptr(&slot) as usize;
    move |v| {
        DispatchQueue::main().exec_async(move || {
            // SAFETY: `slot` n'est jamais libérée et n'est lue qu'ici, sur le
            // thread principal.
            let slot = unsafe { &*(raw as *const RefCell<Option<Box<dyn FnOnce(T)>>>) };
            if let Some(f) = slot.borrow_mut().take() {
                f(v);
            }
        });
    }
}

pub fn capabilities(mtm: MainThreadMarker) -> Capabilities {
    use NativeMaterial as N;
    let v = NSProcessInfo::processInfo().operatingSystemVersion();
    let os = OsVersion::new(v.majorVersion as u32, v.minorVersion as u32, v.patchVersion as u32);
    let device = UIDevice::currentDevice(mtm).systemName();
    let mut caps = Capabilities::new(Platform::IOS, os, format!("UIKit ({device} {}.{})", v.majorVersion, v.minorVersion))
        .with_supported(&[
            C::Widgets,
            C::Windows,
            C::MessageDialogs,
            C::ClipboardWrite,
            C::ClipboardRead,
            C::OpenUri,
            C::SystemAppearance,
            C::Timers,
            C::Canvas,
            C::CanvasIme,
            C::NativeBlur,
            C::SystemNotifications,
            C::WidgetBounds,
            C::WindowCapture,
            C::NativeAnimations,
            C::AdaptiveSidebar,
            C::ContextMenus,
            C::RichText,
            C::WindowFocusEvents,
            C::Printing,
            C::Share,
            C::ViewportEvents,
            C::IncrementalLists,
            C::Accessibility,
            C::AccessibilityAnnouncements,
            C::AppSuspendResume,
            C::ScreenMetrics,
            C::Touch,
            C::SoftKeyboard,
            C::OrientationLock,
            C::Permissions,
            C::NativeHandles,
        ])
        .with(C::AccessibilityInspection, Support::partial("les contrôles d'UIKit ne se décrivent que si une aide technique (VoiceOver, un inspecteur) est active"))
        .with(C::FocusEvents, Support::partial("champs et vues dessinées ; les autres contrôles n'ont pas de focus clavier que l'application puisse lire"))
        .with(C::FileDialogs, Support::partial("ouverture seulement : iOS donne une copie du fichier choisi ; ni dossier, ni enregistrement"))
        .with(C::Trash, Support::unsupported("iOS n'a pas de corbeille pour les chemins de fichiers"))
        .with(C::RevealInFileManager, Support::unsupported("iOS ne permet pas d'ouvrir Fichiers sur un chemin"))
        .with(C::GlobalShortcuts, Support::unsupported("iOS ne donne pas le clavier aux applications en arrière-plan"))
        .with(C::FileDrag, Support::unsupported("glisser-déposer de fichiers non implémenté"))
        .with(C::FileDrop, Support::unsupported("glisser-déposer de fichiers non implémenté"));
    caps.surface_materials = vec![N::Vibrancy(VibrancyKind::Sidebar), N::Vibrancy(VibrancyKind::Popover), N::Vibrancy(VibrancyKind::Menu), N::Vibrancy(VibrancyKind::HudWindow)];
    if v.majorVersion >= 26 {
        caps.surface_materials.insert(0, N::LiquidGlass(GlassStyle::Regular));
        caps.surface_materials.insert(1, N::LiquidGlass(GlassStyle::Clear));
    }
    // Les types sont vérifiés ; rien n'a encore tourné.
    caps.validation = Validation::Starts;
    caps
}

struct MainQueue;

impl Dispatcher for MainQueue {
    fn invoke(&self, f: Box<dyn FnOnce() + Send + 'static>) {
        DispatchQueue::main().exec_async(f);
    }
}

impl UiKitBackend {
    pub(crate) fn activated(&self, on: bool) {
        if let Some(w) = self.windows.borrow().last().copied() {
            emit(UiEvent::Lifecycle(LifecycleEvent::WindowActivated(w, on)));
        }
    }

    /// Nouvelle scène, mêmes fenêtres.
    pub(crate) fn reconnect(&self, scene: &UIWindowScene) {
        for id in self.windows.borrow().iter() {
            if let Some(w) = self.window(Some(*id)) {
                w.setWindowScene(Some(scene));
                w.makeKeyAndVisible();
            }
        }
        self.invalidate();
    }

    fn unsupported_because(&self, c: Capability, what: String, why: &'static str) -> PlatformError {
        Unsupported::new(Platform::IOS, c, what).with_reason(why).into()
    }
}

impl Backend for UiKitBackend {
    fn native(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn capabilities(&self) -> Capabilities {
        self.caps.clone()
    }

    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.borrow_mut() = Some(sink);
    }

    fn apply(&self, m: Mutation) {
        self.mutate(m);
    }

    fn set_color_scheme(&self, scheme: ColorScheme) {
        self.scheme.set(scheme);
        {
            let _busy = self.work();
            for id in self.windows.borrow().iter() {
                if let Some(w) = self.window(Some(*id)) {
                    w.setOverrideUserInterfaceStyle(self.interface_style());
                }
            }
        }
        self.traits_changed();
    }

    fn set_accent_color(&self, color: Option<Color>) {
        style::set_accent(color);
        for id in self.windows.borrow().iter() {
            if let Some(w) = self.window(Some(*id)) {
                style::tint(&w, &style::accent());
            }
        }
        self.traits_changed();
    }

    /// Rien à faire : `UIApplicationMain` tient la boucle.
    fn run(&self) {}

    fn has_external_loop(&self) -> bool {
        true
    }

    /// Une application iOS ne se ferme pas elle-même : Apple le refuse, et
    /// l'utilisateur y verrait un plantage.
    fn quit(&self) {
        eprintln!("NativeUI (iOS) : quit ignoré, le système ferme l'application");
    }

    fn start_timer(&self, interval_ms: u64, callback: Box<dyn FnMut() -> bool>) -> TimerToken {
        let key = self.next_timer.get();
        self.next_timer.set(key + 1);
        let (cb, timers) = (RefCell::new(callback), self.timers.clone());
        let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
            if !(cb.borrow_mut())() {
                // SAFETY: le minuteur est valide pendant son appel.
                unsafe { timer.as_ref().invalidate() };
                timers.borrow_mut().remove(&key);
            }
        });
        // SAFETY: créé et exécuté sur le thread principal. Mode commun :
        // les minuteurs continuent pendant un défilement.
        let timer = unsafe {
            let t = NSTimer::timerWithTimeInterval_repeats_block(interval_ms.max(1) as f64 / 1000.0, true, &block);
            NSRunLoop::mainRunLoop().addTimer_forMode(&t, NSRunLoopCommonModes);
            t
        };
        self.timers.borrow_mut().insert(key, timer);
        TimerToken(key)
    }

    fn stop_timer(&self, token: TimerToken) {
        let t = self.timers.borrow_mut().remove(&token.0);
        if let Some(t) = t {
            t.invalidate();
        }
    }

    fn dispatcher(&self) -> Arc<dyn Dispatcher> {
        Arc::new(MainQueue)
    }

    fn appearance(&self) -> Appearance {
        let now = self.current_appearance();
        self.last_appearance.set(Some(now));
        now
    }

    fn grab_to_png(&self, window: WidgetId, path: &Path) -> PlatformResult<()> {
        let w = self.window(Some(window)).ok_or("fenêtre inconnue")?;
        let bounds = UIView::bounds(&w);
        if bounds.size.width <= 0.0 {
            return Err(PlatformError::Failed("fenêtre non affichée".into()));
        }
        let image = style::draw(bounds.size, move || {
            w.drawViewHierarchyInRect_afterScreenUpdates(bounds, true);
        });
        let data = image.png_representation().ok_or("encodage PNG impossible")?;
        Ok(std::fs::write(path, data.to_vec())?)
    }

    fn set_clipboard_text(&self, text: &str) -> PlatformResult<()> {
        // SAFETY: valeur non nulle.
        unsafe { UIPasteboard::generalPasteboard().setString(Some(&ns(text))) };
        Ok(())
    }

    fn request_clipboard_text(&self, callback: Box<dyn FnOnce(Option<String>)>) -> PlatformResult<()> {
        // iOS peut demander l'accord de l'utilisateur pendant cet appel.
        // SAFETY: simple lecture.
        callback(unsafe { UIPasteboard::generalPasteboard().string() }.map(|s| s.to_string()));
        Ok(())
    }

    fn show_dialog(&self, _parent: Option<WidgetId>, d: Dialog, done: Box<dyn FnOnce(DialogResponse)>) -> PlatformResult<()> {
        let mtm = self.mtm;
        let top = self.top_controller().ok_or("aucune fenêtre affichée")?;
        let alert = UIAlertController::alertControllerWithTitle_message_preferredStyle(Some(&ns(&d.title)), Some(&ns(&d.message)), UIAlertControllerStyle::Alert, mtm);
        let field: Rc<RefCell<Option<Retained<UITextField>>>> = Rc::default();
        if let Some(input) = &d.input {
            let (slot, input) = (field.clone(), input.clone());
            alert.addTextFieldWithConfigurationHandler(Some(&RcBlock::new(move |f: NonNull<UITextField>| {
                // SAFETY: le champ est valide pendant l'appel.
                let f = unsafe { f.as_ref() };
                f.setText(Some(&ns(&input.text)));
                f.setPlaceholder(Some(&ns(&input.placeholder)));
                *slot.borrow_mut() = Some(super::retain(f));
            })));
        }
        let done = Rc::new(Cell::new(Some(done)));
        let add = |title: &str, index: Option<usize>, role: ButtonRole| {
            let (done, field) = (done.clone(), field.clone());
            let block = RcBlock::new(move |_: NonNull<UIAlertAction>| {
                let text = field.borrow_mut().take().and_then(|f| f.text()).map(|t| t.to_string()).unwrap_or_default();
                if let Some(f) = done.take() {
                    f(DialogResponse { button: index, text });
                }
            });
            let style = match role {
                ButtonRole::Cancel => UIAlertActionStyle::Cancel,
                ButtonRole::Destructive => UIAlertActionStyle::Destructive,
                _ => UIAlertActionStyle::Default,
            };
            let a = UIAlertAction::actionWithTitle_style_handler(Some(&ns(title)), style, Some(&block), mtm);
            alert.addAction(&a);
            if role == ButtonRole::Default {
                alert.setPreferredAction(Some(&a));
            }
        };
        let mut cancel = false;
        for (i, b) in d.buttons.iter().enumerate() {
            // Un seul bouton « Annuler », sinon UIKit lève une exception.
            let role = if b.role == ButtonRole::Cancel && std::mem::replace(&mut cancel, true) { ButtonRole::Normal } else { b.role };
            add(&b.label, Some(i), role);
        }
        if d.buttons.is_empty() {
            add("OK", None, ButtonRole::Default);
        }
        top.presentViewController_animated_completion(&alert, true, None);
        Ok(())
    }

    fn show_file_dialog(&self, _parent: Option<WidgetId>, d: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) -> PlatformResult<()> {
        if !matches!(d.mode, FileDialogMode::OpenFile | FileDialogMode::OpenFiles) {
            let what = format!("FileDialogMode::{:?}", d.mode);
            return Err(self.unsupported_because(C::FileDialogs, what, "iOS ne donne pas de chemin où écrire : utiliser le dossier de l'application ou une extension native"));
        }
        let top = self.top_controller().ok_or("aucune fenêtre affichée")?;
        let mut types: Vec<Retained<UTType>> =
            d.filters.iter().flat_map(|f| &f.extensions).filter_map(|e| UTType::typeWithFilenameExtension(&ns(e.trim_start_matches(['*', '.'])))).collect();
        if types.is_empty() {
            // SAFETY: constante du système.
            types.push(super::retain(unsafe { UTTypeItem }));
        }
        let p = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(UIDocumentPickerViewController::alloc(self.mtm), &NSArray::from_retained_slice(&types), true);
        p.setAllowsMultipleSelection(d.mode == FileDialogMode::OpenFiles);
        let delegate = Picker::new(self.mtm, done);
        p.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        *self.picker.borrow_mut() = Some(delegate);
        top.presentViewController_animated_completion(&p, true, None);
        Ok(())
    }

    fn accessible_info(&self, id: WidgetId) -> PlatformResult<Option<AccessibleInfo>> {
        let mtm = self.mtm;
        let Some(v) = self.entries.borrow().get(&id).map(super::widgets::focus_view) else { return Ok(None) };
        let text = |s: Option<Retained<NSString>>| s.map(|s| s.to_string()).unwrap_or_default();
        // SAFETY: constantes d'UIKit.
        let traits = unsafe {
            [
                (UIAccessibilityTraitButton, "bouton"),
                (UIAccessibilityTraitLink, "lien"),
                (UIAccessibilityTraitHeader, "titre"),
                (UIAccessibilityTraitImage, "image"),
                (UIAccessibilityTraitStaticText, "texte"),
                (UIAccessibilityTraitSearchField, "recherche"),
                (UIAccessibilityTraitAdjustable, "réglable"),
            ]
        };
        let has = v.accessibilityTraits(mtm);
        // UIKit ne charge la description de ses contrôles qu'avec une aide
        // technique : sans elle, un bouton paraîtrait caché et sans nom.
        if has == 0 && v.downcast_ref::<UIControl>().is_some() && !v.isAccessibilityElement(mtm) && !v.accessibilityElementsHidden(mtm) {
            return Err(PlatformError::Failed("UIKit ne décrit ses contrôles que si une aide technique (VoiceOver, un inspecteur) est active".into()));
        }
        let mut info = AccessibleInfo::default();
        info.role = traits.iter().filter(|(t, _)| has & t == *t).map(|(_, n)| *n).collect::<Vec<_>>().join(" ");
        info.name = text(v.accessibilityLabel(mtm));
        info.description = text(v.accessibilityHint(mtm));
        info.value = text(v.accessibilityValue(mtm));
        info.hidden = v.accessibilityElementsHidden(mtm) || !v.isAccessibilityElement(mtm);
        Ok(Some(info))
    }

    fn bounds(&self, id: WidgetId) -> PlatformResult<Option<Rect>> {
        let Some(v) = self.view(id) else { return Ok(None) };
        let mut hidden = v.window().is_none();
        let mut at = Some(v.clone());
        while let Some(x) = at {
            hidden |= x.isHidden();
            at = x.superview();
        }
        if hidden {
            return Ok(None);
        }
        let r = v.convertRect_toView(v.bounds(), None);
        Ok(Some(Rect::new(r.origin.x, r.origin.y, r.size.width, r.size.height)))
    }

    fn open_uri(&self, uri: &str) -> PlatformResult<()> {
        let url = NSURL::URLWithString(&ns(uri)).ok_or("adresse invalide")?;
        // SAFETY: aucune option.
        unsafe { UIApplication::sharedApplication(self.mtm).openURL_options_completionHandler(&url, &NSDictionary::new(), None) };
        Ok(())
    }

    fn print_pdf(&self, parent: Option<WidgetId>, title: &str, pdf: &Path, done: Box<dyn FnOnce(PlatformResult<bool>)>) -> PlatformResult<()> {
        let mtm = self.mtm;
        let url = NSURL::fileURLWithPath(&ns(&pdf.to_string_lossy()));
        if !UIPrintInteractionController::isPrintingAvailable(mtm) {
            return Err("cet appareil n'imprime pas".into());
        }
        if !UIPrintInteractionController::canPrintURL(&url, mtm) {
            return Err("PDF illisible".into());
        }
        let anchor = parent.and_then(|id| self.view(id)).or_else(|| self.top_controller()?.view()).ok_or("aucune fenêtre affichée")?;
        let c = UIPrintInteractionController::sharedPrintController(mtm);
        let info = UIPrintInfo::printInfo(mtm);
        info.setJobName(&ns(title));
        c.setPrintInfo(Some(&info));
        // SAFETY: une adresse de fichier est un élément imprimable.
        unsafe { c.setPrintingItem(Some(&url)) };
        let done = Rc::new(Cell::new(Some(done)));
        let slot = done.clone();
        let end = RcBlock::new(move |_: NonNull<UIPrintInteractionController>, printed: Bool, error: *mut NSError| {
            let Some(done) = slot.take() else { return };
            // SAFETY: nul ou valide pendant l'appel.
            done(match unsafe { error.as_ref() } {
                Some(e) => Err(PlatformError::Failed(format!("impression : {}", e.localizedDescription()))),
                None => Ok(printed.as_bool()),
            });
        });
        // Sur iPad, le panneau est une bulle qui doit savoir d'où elle part.
        // SAFETY: la vue est affichée, le bloc copié par UIKit.
        let shown = unsafe {
            if UIDevice::currentDevice(mtm).userInterfaceIdiom() == UIUserInterfaceIdiom::Pad {
                c.presentFromRect_inView_animated_completionHandler(anchor.bounds(), &anchor, true, RcBlock::as_ptr(&end))
            } else {
                c.presentAnimated_completionHandler(true, RcBlock::as_ptr(&end))
            }
        };
        if !shown {
            done.take();
            return Err("le panneau d'impression n'a pas pu s'ouvrir".into());
        }
        Ok(())
    }

    fn share(&self, parent: Option<WidgetId>, content: &ShareContent) -> PlatformResult<()> {
        let top = self.top_controller().ok_or("aucune fenêtre affichée")?;
        let mut items: Vec<Retained<objc2::runtime::AnyObject>> = Vec::new();
        if let Some(t) = &content.text {
            items.push(ns(t).into());
        }
        if let Some(u) = &content.url {
            items.push(NSURL::URLWithString(&ns(u)).ok_or("adresse invalide")?.into());
        }
        items.extend(content.files.iter().map(|f| NSURL::fileURLWithPath(&ns(&f.to_string_lossy())).into()));
        // SAFETY: textes et adresses, les types que la feuille accepte.
        let c = unsafe { UIActivityViewController::initWithActivityItems_applicationActivities(UIActivityViewController::alloc(self.mtm), &NSArray::from_retained_slice(&items), None) };
        if !content.title.is_empty() {
            c.setTitle(Some(&ns(&content.title)));
        }
        if let (Some(p), Some(v)) = (c.popoverPresentationController(), parent.and_then(|id| self.view(id)).or_else(|| top.view())) {
            p.setSourceView(Some(&v));
            p.setSourceRect(v.bounds());
        }
        top.presentViewController_animated_completion(&c, true, None);
        Ok(())
    }

    fn system_info(&self) -> SystemInfo {
        let device = UIDevice::currentDevice(self.mtm);
        let mut info = SystemInfo::basic(device.systemName().to_string());
        info.device_model = Some(device.model().to_string());
        info.memory_bytes = Some(NSProcessInfo::processInfo().physicalMemory());
        if let Some(s) = self.window(None).map(|w| w.screen()) {
            let r = s.bounds();
            info.screens.push(Screen {
                bounds: Rect::new(r.origin.x, r.origin.y, r.size.width, r.size.height),
                scale: s.scale(),
                refresh_rate: Some(s.maximumFramesPerSecond() as f64).filter(|r| *r > 0.0),
            });
        }
        info
    }

    fn notify(&self, title: &str, body: &str) -> PlatformResult<()> {
        let c = UNMutableNotificationContent::new();
        c.setTitle(&ns(title));
        c.setBody(&ns(body));
        // Sans déclencheur : tout de suite. iOS ne montre rien si
        // l'application est au premier plan ou sans autorisation.
        let r = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSUUID::UUID().UUIDString(), &c, None);
        UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&r, None);
        Ok(())
    }

    fn announce(&self, _source: Option<WidgetId>, text: &str, politeness: Politeness) -> PlatformResult<()> {
        // SAFETY: une chaîne attribuée est un argument accepté ; la priorité
        // est un attribut d'UIKit.
        unsafe {
            let priority = if politeness == Politeness::Assertive { UIAccessibilityPriorityHigh } else { UIAccessibilityPriorityDefault };
            let attrs = NSDictionary::from_slices(&[UIAccessibilitySpeechAttributeAnnouncementPriority], &[AsRef::<objc2::runtime::AnyObject>::as_ref(priority)]);
            let s = NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &ns(text), Some(&attrs));
            UIAccessibilityPostNotification(UIAccessibilityAnnouncementNotification, Some(&s));
        }
        Ok(())
    }

    fn set_soft_keyboard(&self, window: WidgetId, visible: bool) -> PlatformResult<()> {
        // iOS montre le clavier avec le focus d'un champ : rien à forcer.
        if !visible {
            self.window(Some(window)).ok_or("fenêtre inconnue")?.endEditing(true);
        }
        Ok(())
    }

    fn set_orientation_lock(&self, _window: WidgetId, lock: OrientationLock) -> PlatformResult<()> {
        let mask = match lock {
            OrientationLock::Portrait => UIInterfaceOrientationMask::Portrait,
            OrientationLock::Landscape => UIInterfaceOrientationMask::Landscape,
            _ => UIInterfaceOrientationMask::AllButUpsideDown,
        };
        ORIENTATIONS.set(mask);
        if let Some(c) = self.window(None).and_then(|w| w.rootViewController()) {
            c.setNeedsUpdateOfSupportedInterfaceOrientations();
        }
        if let Some(s) = app::scene() {
            let p = UIWindowSceneGeometryPreferencesIOS::initWithInterfaceOrientations(UIWindowSceneGeometryPreferencesIOS::alloc(), mask);
            s.requestGeometryUpdateWithPreferences_errorHandler(&p, None);
        }
        Ok(())
    }

    fn request_permission(&self, permission: Permission, done: Box<dyn FnOnce(PermissionStatus)>) -> PlatformResult<()> {
        // Sans phrase d'explication dans l'Info.plist, iOS tue l'application.
        let key = match permission {
            Permission::Camera => Some("NSCameraUsageDescription"),
            Permission::Microphone => Some("NSMicrophoneUsageDescription"),
            Permission::Location => Some("NSLocationWhenInUseUsageDescription"),
            Permission::Photos => Some("NSPhotoLibraryUsageDescription"),
            _ => None,
        };
        if let Some(k) = key.filter(|k| NSBundle::mainBundle().objectForInfoDictionaryKey(&ns(k)).is_none()) {
            return Err(PlatformError::Failed(format!("{k} absente de l'Info.plist")));
        }
        match permission {
            Permission::Camera | Permission::Microphone => {
                // SAFETY: constantes d'AVFoundation.
                unsafe {
                    let media = if permission == Permission::Camera { AVMediaTypeVideo } else { AVMediaTypeAudio }.ok_or("AVFoundation indisponible")?;
                    // Déjà refusée : iOS ne redemandera pas, il faut les réglages.
                    if AVCaptureDevice::authorizationStatusForMediaType(media) == AVAuthorizationStatus::Denied {
                        self.later(move || done(PermissionStatus::Blocked));
                        return Ok(());
                    }
                    let answer = reply(done);
                    let block = RcBlock::new(move |ok: Bool| answer(granted(ok.as_bool())));
                    AVCaptureDevice::requestAccessForMediaType_completionHandler(media, &block);
                }
            }
            Permission::Notifications => {
                let answer = reply(done);
                let options = UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound | UNAuthorizationOptions::Badge;
                let block = RcBlock::new(move |ok: Bool, _: *mut NSError| answer(granted(ok.as_bool())));
                UNUserNotificationCenter::currentNotificationCenter().requestAuthorizationWithOptions_completionHandler(options, &block);
            }
            Permission::Photos => {
                let answer = reply(done);
                let block = RcBlock::new(move |s: PHAuthorizationStatus| {
                    answer(match s {
                        PHAuthorizationStatus::Authorized => PermissionStatus::Granted,
                        PHAuthorizationStatus::Limited => PermissionStatus::Limited,
                        _ => PermissionStatus::Blocked,
                    })
                });
                // SAFETY: le bloc peut être appelé depuis n'importe quel thread.
                unsafe { PHPhotoLibrary::requestAuthorizationForAccessLevel_handler(PHAccessLevel::ReadWrite, &block) };
            }
            Permission::Location => {
                let l = LocationDelegate::create(self.mtm, done);
                *self.location.borrow_mut() = Some(l.clone());
                l.ask();
            }
            p => return Err(self.unsupported_because(C::Permissions, format!("Permission::{p:?}"), "autorisation inconnue de ce backend")),
        }
        Ok(())
    }

    fn locale(&self) -> String {
        NSLocale::preferredLanguages().firstObject().map_or_else(|| "en".into(), |l| l.to_string())
    }
}

/// iOS ne demande qu'une fois : un refus est définitif, sauf dans Réglages.
fn granted(ok: bool) -> PermissionStatus {
    if ok { PermissionStatus::Granted } else { PermissionStatus::Blocked }
}

// ── Position ────────────────────────────────────────────────────────────

type Answer = RefCell<Option<Box<dyn FnOnce(PermissionStatus)>>>;

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUILocation"]
    #[ivars = (Retained<CLLocationManager>, Answer)]
    pub struct LocationDelegate;

    unsafe impl NSObjectProtocol for LocationDelegate {}

    unsafe impl CLLocationManagerDelegate for LocationDelegate {
        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn changed(&self, m: &CLLocationManager) {
            // SAFETY: simple lecture.
            let s = match unsafe { m.authorizationStatus() } {
                CLAuthorizationStatus::AuthorizedAlways | CLAuthorizationStatus::AuthorizedWhenInUse => PermissionStatus::Granted,
                // Appelé aussi à la création, avant la réponse.
                CLAuthorizationStatus::NotDetermined => return,
                _ => PermissionStatus::Blocked,
            };
            let done = self.ivars().1.borrow_mut().take();
            if let Some(f) = done {
                f(s);
            }
        }
    }
);

pub type Location = Retained<LocationDelegate>;

impl LocationDelegate {
    fn create(mtm: MainThreadMarker, done: Box<dyn FnOnce(PermissionStatus)>) -> Location {
        // SAFETY: créé sur le thread principal, dont la boucle tourne.
        let manager = unsafe { CLLocationManager::new() };
        let this = Self::alloc(mtm).set_ivars((manager, RefCell::new(Some(done))));
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }

    fn ask(&self) {
        // SAFETY: le délégué est retenu par le backend.
        unsafe {
            self.ivars().0.setDelegate(Some(ProtocolObject::from_ref(self)));
            self.ivars().0.requestWhenInUseAuthorization();
        }
    }
}

// ── Images ──────────────────────────────────────────────────────────────

/// Pixels RVBA (alpha non prémultiplié) en image native.
pub fn image(d: &ImageData) -> Option<Retained<UIImage>> {
    let (w, h) = (d.width as usize, d.height as usize);
    if w == 0 || h == 0 || d.rgba.len() < w * h * 4 {
        return None;
    }
    let data = NSData::with_bytes(&d.rgba[..w * h * 4]);
    // SAFETY: `NSData` est interchangeable avec `CFData` ; les dimensions
    // correspondent aux octets fournis.
    unsafe {
        let cf = &*(Retained::as_ptr(&data).cast::<objc2_core_foundation::CFData>());
        let provider = CGDataProvider::with_cf_data(Some(cf))?;
        let space = CGColorSpace::new_device_rgb()?;
        let image = CGImage::new(w, h, 8, 32, w * 4, Some(&space), CGBitmapInfo(CGImageAlphaInfo::Last.0), Some(&provider), std::ptr::null(), true, CGColorRenderingIntent::RenderingIntentDefault)?;
        // Un pixel de l'image vaut un point, comme sur les autres backends.
        Some(UIImage::imageWithCGImage(&image))
    }
}
