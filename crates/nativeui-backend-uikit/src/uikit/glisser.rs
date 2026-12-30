//! Fichiers glissés vers une autre application, ou déposés par elle.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_foundation::{NSArray, NSError, NSItemProvider, NSUUID, NSURL};
use objc2_ui_kit::*;

use nativeui_platform::{UiEvent, WidgetId};

use super::emit;
use super::style::ns;

pub struct Ivars {
    id: WidgetId,
    files: RefCell<Vec<PathBuf>>,
    accepts: Cell<bool>,
    drag: RefCell<Option<Retained<UIDragInteraction>>>,
    drop: RefCell<Option<Retained<UIDropInteraction>>>,
}

define_class!(
    // SAFETY: `NSObject` n'impose rien à ses sous-classes.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUIFiles"]
    #[ivars = Ivars]
    pub struct Files;

    unsafe impl NSObjectProtocol for Files {}

    unsafe impl UIDragInteractionDelegate for Files {
        /// Aucun élément : le geste reste au menu ou au défilement.
        #[unsafe(method_id(dragInteraction:itemsForBeginningSession:))]
        fn items(&self, _i: &UIDragInteraction, _s: &ProtocolObject<dyn UIDragSession>) -> Retained<NSArray<UIDragItem>> {
            let items: Vec<_> = self.ivars().files.borrow().iter().filter_map(|f| self.item(f)).collect();
            NSArray::from_retained_slice(&items)
        }
    }

    unsafe impl UIDropInteractionDelegate for Files {
        #[unsafe(method(dropInteraction:canHandleSession:))]
        fn can_handle(&self, _i: &UIDropInteraction, s: &ProtocolObject<dyn UIDropSession>) -> bool {
            self.ivars().accepts.get() && s.items().iter().any(|i| is_file(&i.itemProvider()))
        }

        #[unsafe(method_id(dropInteraction:sessionDidUpdate:))]
        fn updated(&self, _i: &UIDropInteraction, _s: &ProtocolObject<dyn UIDropSession>) -> Retained<UIDropProposal> {
            UIDropProposal::initWithDropOperation(UIDropProposal::alloc(self.mtm()), UIDropOperation::Copy)
        }

        #[unsafe(method(dropInteraction:performDrop:))]
        fn perform(&self, i: &UIDropInteraction, s: &ProtocolObject<dyn UIDropSession>) {
            let row = i.view().and_then(|v| {
                let table = v.downcast_ref::<UITableView>()?;
                Some(table.indexPathForRowAtPoint(s.locationInView(table))?.row() as usize)
            });
            receive(self.ivars().id, row, s.items().iter().map(|i| i.itemProvider()).filter(|p| is_file(p)).collect());
        }
    }
);

impl Files {
    pub fn new(mtm: MainThreadMarker, id: WidgetId) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { id, files: RefCell::default(), accepts: Cell::new(false), drag: RefCell::default(), drop: RefCell::default() });
        // SAFETY: initialisation héritée, sur un objet tout juste alloué.
        unsafe { msg_send![super(this), init] }
    }

    pub fn accept(&self, view: &UIView, on: bool) {
        self.ivars().accepts.set(on);
        let mut drop = self.ivars().drop.borrow_mut();
        if on && drop.is_none() {
            let i = UIDropInteraction::initWithDelegate(UIDropInteraction::alloc(self.mtm()), ProtocolObject::from_ref(self));
            view.addInteraction(ProtocolObject::from_ref(&*i));
            view.setUserInteractionEnabled(true);
            *drop = Some(i);
        }
    }

    pub fn carry(&self, view: &UIView, files: &[PathBuf]) {
        *self.ivars().files.borrow_mut() = files.to_vec();
        let mut drag = self.ivars().drag.borrow_mut();
        if !files.is_empty() && drag.is_none() {
            let i = UIDragInteraction::initWithDelegate(UIDragInteraction::alloc(self.mtm()), ProtocolObject::from_ref(self));
            // Désactivé d'office sur les iPhone.
            i.setEnabled(true);
            view.addInteraction(ProtocolObject::from_ref(&*i));
            view.setUserInteractionEnabled(true);
            *drag = Some(i);
        }
    }

    fn item(&self, file: &Path) -> Option<Retained<UIDragItem>> {
        let url = NSURL::fileURLWithPath(&ns(&file.to_string_lossy()));
        // SAFETY: une adresse de fichier.
        let provider = file.exists().then(|| unsafe { NSItemProvider::initWithContentsOfURL(NSItemProvider::alloc(), Some(&url)) });
        let Some(p) = provider.flatten() else {
            eprintln!("NativeUI (iOS) : fichier à glisser illisible : {}", file.display());
            return None;
        };
        // iOS remet lui-même l'extension.
        p.setSuggestedName(file.file_stem().map(|n| ns(&n.to_string_lossy())).as_deref());
        Some(UIDragItem::initWithItemProvider(UIDragItem::alloc(self.mtm()), &p))
    }
}

/// Un texte ou un lien glissé n'est pas un fichier : lui n'a pas de nom.
fn is_file(p: &NSItemProvider) -> bool {
    let is = |t: &str| p.hasItemConformingToTypeIdentifier(&ns(t));
    is("public.item") && (p.suggestedName().is_some() || !(is("public.text") || is("public.url")))
}

/// Copies en cours, dans l'ordre du dépôt.
struct Copies {
    paths: Vec<Option<PathBuf>>,
    left: usize,
}

/// iOS prête chaque fichier le temps d'un appel, sur un autre thread : il est
/// déplacé dans le dossier temporaire de l'application.
fn receive(id: WidgetId, row: Option<usize>, providers: Vec<Retained<NSItemProvider>>) {
    let copies = Arc::new(Mutex::new(Copies { paths: vec![None; providers.len()], left: providers.len() }));
    for (i, p) in providers.iter().enumerate() {
        let copies = copies.clone();
        let done = RcBlock::new(move |url: *mut NSURL, error: *mut NSError| {
            // SAFETY: nuls ou valides pendant l'appel.
            let (url, error) = unsafe { (url.as_ref(), error.as_ref()) };
            let kept = url.and_then(|u| u.path()).ok_or_else(|| error.map_or_else(|| "sans contenu".into(), |e| e.localizedDescription().to_string())).and_then(|p| keep(Path::new(&p.to_string())).map_err(|e| e.to_string()));
            let mut c = copies.lock().unwrap_or_else(|e| e.into_inner());
            match kept {
                Ok(p) => c.paths[i] = Some(p),
                Err(e) => eprintln!("NativeUI (iOS) : fichier déposé illisible : {e}"),
            }
            c.left -= 1;
            let paths: Vec<PathBuf> = if c.left == 0 { c.paths.drain(..).flatten().collect() } else { Vec::new() };
            if !paths.is_empty() {
                DispatchQueue::main().exec_async(move || emit(UiEvent::FilesDropped { id, row, paths }));
            }
        });
        let kind = p.registeredTypeIdentifiers().firstObject().unwrap_or_else(|| ns("public.item"));
        // SAFETY: le bloc ne retient que des valeurs partageables entre threads.
        unsafe { p.loadFileRepresentationForTypeIdentifier_completionHandler(&kind, &done) };
    }
}

/// Chaque fichier dans son propre dossier : deux peuvent avoir le même nom.
fn keep(file: &Path) -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join("nativeui").join(NSUUID::UUID().UUIDString().to_string());
    std::fs::create_dir_all(&dir)?;
    let to = dir.join(file.file_name().unwrap_or("fichier".as_ref()));
    if std::fs::rename(file, &to).is_err() {
        std::fs::copy(file, &to)?;
    }
    Ok(to)
}
