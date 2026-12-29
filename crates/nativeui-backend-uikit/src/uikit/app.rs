//! Démarrage : `UIApplicationMain`, délégués d'application et de scène.

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_int};
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{define_class, ClassType, MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSNotification, NSNotificationCenter, NSString, NSValue};
use objc2_ui_kit::*;

use nativeui_platform::{LifecycleEvent, UiEvent};

use super::style::ns;
use super::{emit, emit_now, with};

thread_local! {
    static APP: Cell<Option<fn()>> = const { Cell::new(None) };
    static SCENE: RefCell<Option<Retained<UIWindowScene>>> = const { RefCell::new(None) };
    static SUSPENDED: Cell<bool> = const { Cell::new(false) };
}

/// Scène où ouvrir les fenêtres.
pub fn scene() -> Option<Retained<UIWindowScene>> {
    SCENE.with_borrow(Clone::clone)
}

/// Lance l'application : à appeler dans `main`. `app` est exécutée quand la
/// scène est prête et doit rendre la main (`Application::exec` le fait).
pub fn launch(app: fn()) -> ! {
    assert!(
        MainThreadMarker::new().is_some(),
        "NativeUI : launch doit être appelée sur le thread principal"
    );
    APP.set(Some(app));
    // La classe n'existe pour UIKit qu'une fois enregistrée.
    let _ = (AppDelegate::class(), SceneDelegate::class());
    let mut argv: [*mut c_char; 2] = [c"nativeui".as_ptr().cast_mut(), std::ptr::null_mut()];
    extern "C-unwind" {
        fn UIApplicationMain(
            argc: c_int,
            argv: NonNull<*mut c_char>,
            principal: Option<&NSString>,
            delegate: Option<&NSString>,
        ) -> c_int;
    }
    // SAFETY : `argv` compte un argument et finit par un pointeur nul.
    let code = unsafe {
        UIApplicationMain(
            1,
            NonNull::from(&mut argv).cast(),
            None,
            Some(&NSString::from_class(AppDelegate::class())),
        )
    };
    std::process::exit(code)
}

define_class!(
    #[unsafe(super(UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUIAppDelegate"]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl UIApplicationDelegate for AppDelegate {
        #[unsafe(method_id(application:configurationForConnectingSceneSession:options:))]
        fn configuration(
            &self,
            _app: &UIApplication,
            session: &UISceneSession,
            _options: &UISceneConnectionOptions,
        ) -> Retained<UISceneConfiguration> {
            let c = UISceneConfiguration::initWithName_sessionRole(
                UISceneConfiguration::alloc(self.mtm()),
                None,
                &session.role(),
            );
            // SAFETY : `SceneDelegate` suit `UIWindowSceneDelegate`.
            unsafe { c.setDelegateClass(Some(SceneDelegate::class())) };
            c
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _app: &UIApplication) {
            emit_now(UiEvent::Lifecycle(LifecycleEvent::ApplicationClosing));
        }
    }
);

define_class!(
    #[unsafe(super(UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUISceneDelegate"]
    struct SceneDelegate;

    unsafe impl NSObjectProtocol for SceneDelegate {}

    unsafe impl UISceneDelegate for SceneDelegate {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn will_connect(
            &self,
            scene: &UIScene,
            _session: &UISceneSession,
            _options: &UISceneConnectionOptions,
        ) {
            let Some(s) = scene.downcast_ref::<UIWindowScene>() else {
                return;
            };
            SCENE.set(Some(super::retain(s)));
            match APP.take() {
                Some(app) => {
                    observe_keyboard();
                    app();
                }
                // iOS a libéré la scène d'une application en arrière-plan :
                // les fenêtres existent encore, les remontrer.
                None => {
                    with(|b| b.reconnect(s));
                }
            }
        }

        #[unsafe(method(sceneDidDisconnect:))]
        fn did_disconnect(&self, _scene: &UIScene) {
            SCENE.set(None);
        }

        #[unsafe(method(sceneDidBecomeActive:))]
        fn did_become_active(&self, _scene: &UIScene) {
            with(|b| b.activated(true));
        }

        #[unsafe(method(sceneWillResignActive:))]
        fn will_resign_active(&self, _scene: &UIScene) {
            with(|b| b.activated(false));
        }

        #[unsafe(method(sceneDidEnterBackground:))]
        fn did_enter_background(&self, _scene: &UIScene) {
            SUSPENDED.set(true);
            // Tout de suite : l'application n'a que quelques secondes.
            emit_now(UiEvent::Lifecycle(LifecycleEvent::ApplicationSuspended));
        }

        #[unsafe(method(sceneWillEnterForeground:))]
        fn will_enter_foreground(&self, _scene: &UIScene) {
            // Aussi appelée au premier lancement.
            if SUSPENDED.replace(false) {
                emit(UiEvent::Lifecycle(LifecycleEvent::ApplicationResumed));
            }
        }
    }

    unsafe impl UIWindowSceneDelegate for SceneDelegate {}
);

/// Suit le cadre du clavier virtuel, animations et clavier flottant compris.
fn observe_keyboard() {
    let changed = RcBlock::new(|n: NonNull<NSNotification>| {
        // SAFETY : la notification est valide pendant l'appel ; la clé porte
        // un `NSValue` de `CGRect`.
        let frame = unsafe {
            let info = n.as_ref().userInfo();
            let value = info.and_then(|i| i.objectForKey(UIKeyboardFrameEndUserInfoKey));
            value
                .and_then(|v| v.downcast::<NSValue>().ok())
                .and_then(|v| v.get_rect())
        };
        with(|b| b.keyboard_moved(frame.unwrap_or(CGRect::ZERO)));
    });
    let hidden = RcBlock::new(|_: NonNull<NSNotification>| {
        with(|b| b.keyboard_moved(CGRect::ZERO));
    });
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY : constantes d'UIKit ; sans file, le bloc s'exécute sur le thread
    // qui publie, le principal. L'observation dure autant que le processus.
    unsafe {
        let a = center.addObserverForName_object_queue_usingBlock(
            Some(UIKeyboardWillChangeFrameNotification),
            None,
            None,
            &changed,
        );
        let b = center.addObserverForName_object_queue_usingBlock(
            Some(UIKeyboardWillHideNotification),
            None,
            None,
            &hidden,
        );
        std::mem::forget((a, b));
    }
}

/// Enregistre les polices de l'application pour ce processus.
pub fn register_fonts() {
    #[link(name = "CoreText", kind = "framework")]
    extern "C" {
        fn CTFontManagerRegisterFontsForURL(
            url: *const std::ffi::c_void,
            scope: u32,
            error: *mut *mut std::ffi::c_void,
        ) -> bool;
    }
    for file in nativeui_platform::look().font_files {
        let url = objc2_foundation::NSURL::fileURLWithPath(&ns(&file.to_string_lossy()));
        // SAFETY : `NSURL` est interchangeable avec `CFURLRef` ; portée 1 : processus.
        if !unsafe {
            CTFontManagerRegisterFontsForURL(Retained::as_ptr(&url).cast(), 1, std::ptr::null_mut())
        } {
            eprintln!("nativeui : police non chargée : {}", file.display());
        }
    }
}
