//! Fichiers glissés vers une autre application (`Prop::DragFiles`).

use std::cell::RefCell;
use std::path::PathBuf;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession, NSDraggingSource, NSGestureRecognizerState, NSPanGestureRecognizer, NSView,
    NSWorkspace,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString, NSURL};

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUIFileDrag"]
    #[ivars = RefCell<Vec<PathBuf>>]
    pub(crate) struct FileDrag;

    unsafe impl NSObjectProtocol for FileDrag {}

    unsafe impl NSDraggingSource for FileDrag {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operations(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
            NSDragOperation::Copy
        }
    }

    impl FileDrag {
        #[unsafe(method(nuiDrag:))]
        fn drag(&self, pan: &NSPanGestureRecognizer) {
            if pan.state() == NSGestureRecognizerState::Began {
                if let Some(v) = pan.view() {
                    self.begin(&v);
                }
            }
        }
    }
);

impl FileDrag {
    /// Rend `view` glissable ; à garder aussi longtemps qu'elle.
    pub(crate) fn new(mtm: MainThreadMarker, view: &NSView, files: Vec<PathBuf>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RefCell::new(files));
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        // SAFETY: la cible est gardée par l'entrée du widget.
        let pan = unsafe { NSPanGestureRecognizer::initWithTarget_action(NSPanGestureRecognizer::alloc(mtm), Some(&this), Some(sel!(nuiDrag:))) };
        view.addGestureRecognizer(&pan);
        this
    }

    pub(crate) fn set(&self, files: Vec<PathBuf>) {
        *self.ivars().borrow_mut() = files;
    }

    fn begin(&self, view: &NSView) {
        let Some(event) = NSApplication::sharedApplication(self.mtm()).currentEvent() else { return };
        let at = view.convertPoint_fromView(event.locationInWindow(), None);
        let items: Vec<Retained<NSDraggingItem>> = self
            .ivars()
            .borrow()
            .iter()
            .map(|f| {
                let path = NSString::from_str(&f.to_string_lossy());
                let url = NSURL::fileURLWithPath(&path);
                let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), ProtocolObject::from_ref(&*url));
                let icon = NSWorkspace::sharedWorkspace().iconForFile(&path);
                let frame = NSRect::new(NSPoint::new(at.x - 16.0, at.y - 16.0), NSSize::new(32.0, 32.0));
                // SAFETY: une image est un contenu permis.
                unsafe { item.setDraggingFrame_contents(frame, Some(&icon)) };
                item
            })
            .collect();
        if !items.is_empty() {
            view.beginDraggingSessionWithItems_event_source(&NSArray::from_retained_slice(&items), &event, ProtocolObject::from_ref(self));
        }
    }
}
