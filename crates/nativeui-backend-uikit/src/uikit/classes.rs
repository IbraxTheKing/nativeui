//! Classes Objective-C définies en Rust : délégués, cibles, contrôleurs.
//!
//! Aucune ne connaît le backend : elles tiennent des closures ou un
//! identifiant de widget, et passent par `emit` et `with`.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, DefinedClass, DowncastTarget, MainThreadMarker, MainThreadOnly, Message};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSArray, NSString, NSURL};
use objc2_ui_kit::*;

use nativeui_platform::{Shortcut, UiEvent, WidgetId};

use super::{emit, keys, menus, with};

/// Appelle `f` avec le contrôle, à chaque événement. Le contrôle vient de
/// l'action : le garder dans la closure le retiendrait pour toujours.
pub fn on<C: Message + DowncastTarget>(c: &UIControl, events: UIControlEvents, f: impl Fn(&C) + 'static) {
    let block = RcBlock::new(move |a: NonNull<UIAction>| {
        // SAFETY: l'action est valide pendant son appel.
        let sender = unsafe { a.as_ref().sender() };
        if let Some(c) = sender.as_deref().and_then(|s: &AnyObject| s.downcast_ref::<C>()) {
            f(c);
        }
    });
    // SAFETY: UIKit copie le bloc.
    let action = unsafe { UIAction::actionWithHandler(RcBlock::as_ptr(&block), c.mtm()) };
    c.addAction_forControlEvents(&action, events);
}

// ── Cible de geste ──────────────────────────────────────────────────────

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUITarget"]
    #[ivars = Box<dyn Fn(&UIGestureRecognizer)>]
    pub struct Target;

    impl Target {
        #[unsafe(method(fire:))]
        fn fire(&self, g: &UIGestureRecognizer) {
            (self.ivars())(g);
        }
    }

    unsafe impl NSObjectProtocol for Target {}
);

impl Target {
    pub fn new(mtm: MainThreadMarker, f: impl Fn(&UIGestureRecognizer) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Box::new(f) as Box<dyn Fn(&UIGestureRecognizer)>);
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }

    pub fn action() -> objc2::runtime::Sel {
        sel!(fire:)
    }
}

// ── Texte multiligne, défilement, menus, présentations ──────────────────

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUIDelegate"]
    #[ivars = WidgetId]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UIScrollViewDelegate for Delegate {
        #[unsafe(method(scrollViewDidScroll:))]
        fn did_scroll(&self, s: &UIScrollView) {
            let offset = (s.contentOffset().y + s.contentInset().top).max(0.0);
            emit(UiEvent::ViewportChanged { id: *self.ivars(), offset, height: UIView::bounds(s).size.height });
        }
    }

    unsafe impl UITextViewDelegate for Delegate {
        #[unsafe(method(textViewDidChange:))]
        fn text_changed(&self, t: &UITextView) {
            emit(UiEvent::TextChanged(*self.ivars(), t.text().to_string()));
        }
    }

    unsafe impl UIContextMenuInteractionDelegate for Delegate {
        #[unsafe(method_id(contextMenuInteraction:configurationForMenuAtLocation:))]
        fn context_menu(&self, _i: &UIContextMenuInteraction, at: CGPoint) -> Option<Retained<UIContextMenuConfiguration>> {
            menus::context(self.mtm(), *self.ivars(), None, at)
        }
    }

    unsafe impl UIAdaptivePresentationControllerDelegate for Delegate {
        /// Une bulle reste une bulle, même sur un iPhone.
        #[unsafe(method(adaptivePresentationStyleForPresentationController:))]
        fn adaptive_style(&self, _c: &UIPresentationController) -> UIModalPresentationStyle {
            UIModalPresentationStyle::None
        }

        #[unsafe(method(presentationControllerDidDismiss:))]
        fn dismissed(&self, _c: &UIPresentationController) {
            emit(UiEvent::CloseRequested(*self.ivars()));
        }

        /// Dialogue balayé vers le bas : la couche métier décide, et ferme
        /// par `Mutation::Close`.
        #[unsafe(method(presentationControllerDidAttemptToDismiss:))]
        fn attempted(&self, _c: &UIPresentationController) {
            emit(UiEvent::CloseRequested(*self.ivars()));
        }
    }

    unsafe impl UIPopoverPresentationControllerDelegate for Delegate {}

    unsafe impl UITabBarControllerDelegate for Delegate {
        #[unsafe(method(tabBarController:shouldSelectTab:))]
        fn should_select_tab(&self, _c: &UITabBarController, tab: &UITab) -> bool {
            let w = with(|b| b.window_parts(*self.ivars())).flatten();
            w.is_none_or(|w| {
                if tab.downcast_ref::<UISearchTab>().is_some() {
                    w.search_tapped();
                    return false;
                }
                w.tab_tapped(&tab.identifier().to_string())
            })
        }

        /// Avant iOS 18 ; ensuite, `shouldSelectTab` a déjà répondu.
        #[unsafe(method(tabBarController:shouldSelectViewController:))]
        fn should_select_controller(&self, c: &UITabBarController, v: &UIViewController) -> bool {
            objc2::available!(ios = 18.0) || self.old_tab(c, v)
        }
    }

    unsafe impl UISearchResultsUpdating for Delegate {
        #[unsafe(method(updateSearchResultsForSearchController:))]
        fn search(&self, c: &UISearchController) {
            let text = c.searchBar().text().map(|t| t.to_string()).unwrap_or_default();
            emit(UiEvent::SearchChanged(*self.ivars(), text));
        }
    }
);

impl Delegate {
    pub fn new(mtm: MainThreadMarker, id: WidgetId) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(id);
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }

    fn old_tab(&self, c: &UITabBarController, v: &UIViewController) -> bool {
        let at = c.viewControllers().and_then(|l| l.iter().position(|x| std::ptr::eq(&*x, v)));
        let w = with(|b| b.window_parts(*self.ivars())).flatten();
        match (at, w) {
            (Some(i), Some(w)) => w.tab_at(i),
            _ => true,
        }
    }

    /// Menu contextuel natif : appui long, ou clic droit d'une souris.
    pub fn add_context_menu(&self, view: &UIView) {
        let i = UIContextMenuInteraction::initWithDelegate(UIContextMenuInteraction::alloc(self.mtm()), ProtocolObject::from_ref(self));
        view.addInteraction(ProtocolObject::from_ref(&*i));
    }
}

// ── Choix de fichiers ───────────────────────────────────────────────────

type Picked = Box<dyn FnOnce(Vec<std::path::PathBuf>)>;

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUIPicker"]
    #[ivars = RefCell<Option<Picked>>]
    pub struct Picker;

    unsafe impl NSObjectProtocol for Picker {}

    unsafe impl UIDocumentPickerDelegate for Picker {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn picked(&self, _p: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            self.finish(urls.iter().filter_map(|u| u.path()).map(|p| p.to_string().into()).collect());
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn cancelled(&self, _p: &UIDocumentPickerViewController) {
            self.finish(Vec::new());
        }
    }
);

impl Picker {
    pub fn new(mtm: MainThreadMarker, done: Picked) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RefCell::new(Some(done)));
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }

    fn finish(&self, paths: Vec<std::path::PathBuf>) {
        let done = self.ivars().borrow_mut().take();
        with(|b| b.forget_picker());
        if let Some(f) = done {
            f(paths);
        }
    }
}

// ── Contrôleurs de vue ──────────────────────────────────────────────────

pub struct PageIvars {
    id: WidgetId,
    shortcuts: RefCell<Vec<(Shortcut, String)>>,
}

define_class!(
    /// Contenu d'une fenêtre, d'un dialogue ou d'une bulle.
    #[unsafe(super(UIViewController, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUIPage"]
    #[ivars = PageIvars]
    pub struct Page;

    impl Page {
        #[unsafe(method(viewDidLayoutSubviews))]
        fn did_layout(&self) {
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let _: () = unsafe { msg_send![super(self), viewDidLayoutSubviews] };
            with(|b| b.page_resized(self.ivars().id));
        }

        #[unsafe(method(viewSafeAreaInsetsDidChange))]
        fn insets_changed(&self) {
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let _: () = unsafe { msg_send![super(self), viewSafeAreaInsetsDidChange] };
            with(|b| b.invalidate());
        }

        #[unsafe(method(traitCollectionDidChange:))]
        fn traits_changed(&self, old: Option<&UITraitCollection>) {
            // SAFETY: méthode héritée, appelée avec les arguments reçus.
            let _: () = unsafe { msg_send![super(self), traitCollectionDidChange: old] };
            with(|b| b.traits_changed());
        }

        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method_id(keyCommands))]
        fn key_commands(&self) -> Option<Retained<NSArray<UIKeyCommand>>> {
            let list: Vec<_> = self
                .ivars()
                .shortcuts
                .borrow()
                .iter()
                .filter_map(|(s, _)| {
                    let input = keys::input(s.key)?;
                    // SAFETY: `nuiShortcut:` est défini ci-dessous.
                    Some(unsafe { UIKeyCommand::keyCommandWithInput_modifierFlags_action(&input, keys::flags(s), sel!(nuiShortcut:), self.mtm()) })
                })
                .collect();
            Some(NSArray::from_retained_slice(&list))
        }

        #[unsafe(method(nuiShortcut:))]
        fn shortcut(&self, c: &UIKeyCommand) {
            let (input, flags) = (c.input(), c.modifierFlags());
            let id = self.ivars().shortcuts.borrow().iter().find(|(s, _)| keys::input(s.key) == input && keys::flags(s) == flags).map(|(_, id)| id.clone());
            if let Some(id) = id {
                emit(UiEvent::ActionTriggered(self.ivars().id, id));
            }
        }
    }
);

impl Page {
    pub fn new(mtm: MainThreadMarker, id: WidgetId) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PageIvars { id, shortcuts: RefCell::default() });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), initWithNibName: None::<&NSString>, bundle: None::<&AnyObject>] }
    }

    pub fn set_shortcuts(&self, list: Vec<(Shortcut, String)>) {
        *self.ivars().shortcuts.borrow_mut() = list;
    }
}

thread_local! {
    /// Orientations permises par `Backend::set_orientation_lock`.
    pub static ORIENTATIONS: Cell<UIInterfaceOrientationMask> = const { Cell::new(UIInterfaceOrientationMask::AllButUpsideDown) };
}

define_class!(
    /// `UINavigationController` qui suit le verrou d'orientation.
    #[unsafe(super(UINavigationController, UIViewController, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUINavigation"]
    pub struct Navigation;

    impl Navigation {
        #[unsafe(method(supportedInterfaceOrientations))]
        fn orientations(&self) -> UIInterfaceOrientationMask {
            ORIENTATIONS.get()
        }
    }
);

impl Navigation {
    pub fn new(mtm: MainThreadMarker, root: &UIViewController) -> Retained<Self> {
        // SAFETY: initialisation héritée de `UINavigationController`.
        unsafe { msg_send![Self::alloc(mtm), initWithRootViewController: root] }
    }
}

