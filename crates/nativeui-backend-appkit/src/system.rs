//! Services du système sous macOS : dialogues (`NSAlert` en feuille),
//! sélecteurs de fichiers (`NSOpenPanel`, `NSSavePanel`), corbeille
//! (`NSFileManager.trashItem`) et « Afficher dans le Finder ».

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAlert, NSAlertStyle, NSModalResponse, NSModalResponseOK, NSOpenPanel, NSPrintInfo, NSPrintOperation, NSSavePanel,
    NSSharingServicePicker, NSTextField, NSView, NSWindow, NSWorkspace,
};
use objc2_foundation::{NSArray, NSFileManager, NSPoint, NSRange, NSRect, NSRectEdge, NSSize, NSString, NSTimer, NSURL};

use nativeui_platform::{ButtonRole, Dialog, DialogKind, DialogResponse, FileDialog, FileDialogMode};

use crate::util::ns;

/// Rappelle `f` au tour suivant de la boucle d'évènements.
pub(crate) fn later(f: impl FnOnce() + 'static) {
    let f = RefCell::new(Some(f));
    let block = RcBlock::new(move |_t: NonNull<NSTimer>| {
        if let Some(f) = f.borrow_mut().take() {
            f();
        }
    });
    // SAFETY: le bloc est appelé sur ce thread, le principal.
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.0, false, &block) };
}

/// `NSAlert` : bouton par défaut à droite (ajouté en premier), Annuler à sa
/// gauche (Échap), les autres à l'écart, comme le veut macOS.
pub(crate) fn show_dialog(mtm: MainThreadMarker, parent: Option<Retained<NSWindow>>, d: Dialog, done: Box<dyn FnOnce(DialogResponse)>) {
    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(match d.kind {
        DialogKind::Error | DialogKind::Warning => NSAlertStyle::Warning,
        _ => NSAlertStyle::Informational,
    });
    alert.setMessageText(&ns(&d.title));
    alert.setInformativeText(&ns(&d.message));
    let mut order: Vec<usize> = Vec::new();
    order.extend(d.buttons.iter().position(|b| b.role == ButtonRole::Default));
    order.extend(d.buttons.iter().position(|b| b.role == ButtonRole::Cancel));
    let rest: Vec<usize> = (0..d.buttons.len()).filter(|i| !order.contains(i)).collect();
    order.extend(rest);
    for &i in &order {
        let b = &d.buttons[i];
        let button = alert.addButtonWithTitle(&ns(&b.label));
        match b.role {
            ButtonRole::Cancel => button.setKeyEquivalent(&ns("\u{1b}")),
            ButtonRole::Destructive => button.setHasDestructiveAction(true),
            _ => {}
        }
    }
    let field = d.input.as_ref().map(|input| {
        let f = NSTextField::initWithFrame(NSTextField::alloc(mtm), NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(300.0, 24.0)));
        f.setStringValue(&ns(&input.text));
        if !input.placeholder.is_empty() {
            f.setPlaceholderString(Some(&ns(&input.placeholder)));
        }
        alert.setAccessoryView(Some(&f));
        alert.window().setInitialFirstResponder(Some(&f));
        f
    });
    let selection = d.input.as_ref().map(|i| {
        let chars: Vec<char> = i.text.chars().collect();
        let (a, b) = i.selection.unwrap_or((0, chars.len()));
        let utf16 = |n: usize| chars[..n.min(chars.len())].iter().map(|c| c.len_utf16()).sum::<usize>();
        NSRange::new(utf16(a), utf16(b).saturating_sub(utf16(a)))
    });
    let f2 = field.clone();
    let finish = move |response: NSModalResponse| {
        let idx = (response - 1000) as usize;
        let text = f2.as_ref().map(|f| f.stringValue().to_string()).unwrap_or_default();
        done(DialogResponse { button: order.get(idx).copied(), text });
    };
    let select = move || {
        if let (Some(f), Some(r)) = (&field, selection) {
            // SAFETY: un émetteur absent est permis.
            unsafe { f.selectText(None) };
            if let Some(editor) = f.currentEditor() {
                editor.setSelectedRange(r);
            }
        }
    };
    match parent {
        Some(w) => {
            let finish = RefCell::new(Some(finish));
            let block = RcBlock::new(move |r: NSModalResponse| {
                if let Some(f) = finish.borrow_mut().take() {
                    f(r);
                }
            });
            alert.beginSheetModalForWindow_completionHandler(&w, Some(&block));
            select();
        }
        None => later(move || {
            select();
            let r = alert.runModal();
            finish(r);
        }),
    }
}

fn url(p: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&ns(&p.to_string_lossy()))
}

fn path_of(u: &NSURL) -> Option<PathBuf> {
    u.path().map(|p| PathBuf::from(p.to_string()))
}

pub(crate) fn show_file_dialog(mtm: MainThreadMarker, parent: Option<Retained<NSWindow>>, d: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) {
    let save = d.mode == FileDialogMode::Save;
    let panel: Retained<NSSavePanel> = if save {
        NSSavePanel::savePanel(mtm)
    } else {
        let p = NSOpenPanel::openPanel(mtm);
        let folders = d.mode == FileDialogMode::OpenFolder;
        p.setCanChooseDirectories(folders);
        p.setCanChooseFiles(!folders);
        p.setCanCreateDirectories(true);
        p.setAllowsMultipleSelection(d.mode == FileDialogMode::OpenFiles);
        Retained::into_super(p)
    };
    if !d.title.is_empty() {
        panel.setMessage(Some(&ns(&d.title)));
    }
    if let Some(l) = &d.accept_label {
        panel.setPrompt(Some(&ns(l)));
    }
    if let Some(dir) = &d.directory {
        panel.setDirectoryURL(Some(&url(dir)));
    }
    if let Some(name) = &d.file_name {
        panel.setNameFieldStringValue(&ns(name));
    }
    let p2 = panel.clone();
    let finish = move |r: NSModalResponse| {
        let mut out = Vec::new();
        if r == NSModalResponseOK {
            match p2.downcast_ref::<NSOpenPanel>() {
                Some(open) => out.extend(open.URLs().iter().filter_map(|u| path_of(&u))),
                None => out.extend(p2.URL().and_then(|u| path_of(&u))),
            }
        }
        done(out);
    };
    match parent {
        Some(w) => {
            let finish = RefCell::new(Some(finish));
            let block = RcBlock::new(move |r: NSModalResponse| {
                if let Some(f) = finish.borrow_mut().take() {
                    f(r);
                }
            });
            panel.beginSheetModalForWindow_completionHandler(&w, &block);
        }
        None => later(move || {
            let r = panel.runModal();
            finish(r);
        }),
    }
}

pub(crate) fn move_to_trash(path: &Path) -> Result<(), String> {
    NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url(path), None).map_err(|e| e.localizedDescription().to_string())
}

pub(crate) fn reveal(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{} n'existe pas", path.display()));
    }
    let urls = NSArray::from_retained_slice(&[url(path)]);
    NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&urls);
    Ok(())
}

#[allow(dead_code)]
fn _s(s: &str) -> Retained<NSString> {
    ns(s)
}

// ── Impression, partage, machine ────────────────────────────────────────

/// Opération d'impression d'un PDF, par PDFKit.
pub(crate) fn print_operation(mtm: MainThreadMarker, title: &str, pdf: &Path) -> Result<Retained<NSPrintOperation>, String> {
    use objc2::runtime::AnyObject;
    #[cfg_attr(target_os = "macos", link(name = "PDFKit", kind = "framework"))]
    extern "C" {}
    let class = objc2::runtime::AnyClass::get(c"PDFDocument").ok_or("PDFKit introuvable")?;
    let url = NSURL::fileURLWithPath(&ns(&pdf.to_string_lossy()));
    let info = NSPrintInfo::sharedPrintInfo();
    // SAFETY: signatures de PDFDocument (macOS 10.4 et 10.7) ; le
    // document est retenu par l'opération.
    let op: Option<Retained<NSPrintOperation>> = unsafe {
        let doc: objc2::rc::Allocated<AnyObject> = objc2::msg_send![class, alloc];
        let doc: Option<Retained<AnyObject>> = objc2::msg_send![doc, initWithURL: &*url];
        let doc = doc.ok_or("PDF illisible")?;
        // 0 : à l'échelle du document.
        objc2::msg_send![&*doc, printOperationForPrintInfo: &*info, scalingMode: 0isize, autoRotate: true]
    };
    let op = op.ok_or("impression impossible")?;
    op.setJobTitle(Some(&ns(title)));
    let _ = mtm;
    Ok(op)
}

/// Sélecteur de partage sous `view`.
pub(crate) fn share(mtm: MainThreadMarker, view: &NSView, content: &nativeui_platform::ShareContent) {
    use objc2::runtime::AnyObject;
    let mut items: Vec<Retained<AnyObject>> = Vec::new();
    if let Some(t) = &content.text {
        items.push(Retained::into_super(Retained::into_super(ns(t))));
    }
    if let Some(u) = content.url.as_ref().and_then(|u| NSURL::URLWithString(&ns(u))) {
        items.push(Retained::into_super(Retained::into_super(u)));
    }
    for f in &content.files {
        items.push(Retained::into_super(Retained::into_super(NSURL::fileURLWithPath(&ns(&f.to_string_lossy())))));
    }
    let _ = mtm;
    let items = NSArray::from_retained_slice(&items);
    // SAFETY: textes et adresses, les types que le sélecteur accepte.
    let picker = unsafe { NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items) };
    picker.showRelativeToRect_ofView_preferredEdge(view.bounds(), view, NSRectEdge::MinY);
}

/// Modèle de l'ordinateur : « MacBookPro18,3 ».
pub(crate) fn device_model() -> Option<String> {
    extern "C" {
        fn sysctlbyname(name: *const std::ffi::c_char, out: *mut std::ffi::c_void, len: *mut usize, new: *const std::ffi::c_void, new_len: usize) -> i32;
    }
    let mut buf = [0u8; 128];
    let mut len = buf.len();
    // SAFETY: le tampon a la taille annoncée.
    let r = unsafe { sysctlbyname(c"hw.model".as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null(), 0) };
    (r == 0).then(|| String::from_utf8_lossy(&buf[..len.min(buf.len())]).trim_end_matches('\0').to_string()).filter(|s| !s.is_empty())
}
