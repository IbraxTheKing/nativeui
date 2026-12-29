//! Services du système sous Windows : menus contextuels (`MenuFlyout`),
//! dialogues (`ContentDialog`), sélecteurs de fichiers (`IFileOpenDialog`,
//! `IFileSaveDialog`), corbeille (`SHFileOperationW` avec `FOF_ALLOWUNDO`)
//! et « Afficher dans l'Explorateur ».

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

use windows_core::{EventRevoker, IInspectable, Interface, Result, HSTRING, PCWSTR};
use windows_future::{AsyncOperationCompletedHandler, AsyncStatus};

use nativeui_platform::{
    ButtonRole, Dialog, DialogResponse, FileDialog, FileDialogMode, Menu, UiEvent, WidgetId,
};

use crate::bindings::*;
use crate::{emit, workbench, xaml};

struct PendingDialog {
    done: Box<dyn FnOnce(DialogResponse)>,
    input: Option<TextBox>,
    /// Indice dans `Dialog::buttons` du bouton principal et du secondaire.
    primary: Option<usize>,
    secondary: Option<usize>,
    close: Option<usize>,
}

thread_local! {
    /// Gestionnaires du dernier menu contextuel (libérés au suivant).
    static POPUP: RefCell<Vec<EventRevoker>> = const { RefCell::new(Vec::new()) };
    static DIALOGS: RefCell<HashMap<u64, PendingDialog>> = RefCell::new(HashMap::new());
    static NEXT: Cell<u64> = const { Cell::new(1) };
    /// Dialogues en attente : WinUI n'ouvre qu'un ContentDialog à la fois
    /// (ShowAsync échoue sinon, et le dialogue serait perdu).
    static QUEUED: RefCell<std::collections::VecDeque<(Option<XamlRoot>, Dialog, Box<dyn FnOnce(DialogResponse)>)>> = RefCell::new(std::collections::VecDeque::new());
}

// ── Menus contextuels ───────────────────────────────────────────────────

/// Ouvre `menu` au point `(x, y)` de `target` ; les entrées remontent en
/// `ActionTriggered(id, entrée)`. Les raccourcis sont seulement affichés.
pub(crate) fn popup_menu(
    target: &UIElement,
    id: WidgetId,
    menu: &Menu,
    x: f32,
    y: f32,
) -> Result<()> {
    let flyout = MenuFlyout::new()?;
    let mut rv = Vec::new();
    workbench::fill_flyout_display(
        &flyout.cast::<IMenuFlyout>()?.Items()?,
        &menu.entries,
        id,
        &mut rv,
    )?;
    if x < 0.0 || y < 0.0 {
        // Sous le widget (bouton à menu, entrée de navigation).
        let fb = flyout.cast::<IFlyoutBase>()?;
        fb.SetPlacement(FlyoutPlacementMode::BottomEdgeAlignedLeft)?;
        fb.ShowAt(&target.cast::<FrameworkElement>()?)?;
    } else {
        flyout
            .cast::<IMenuFlyout>()?
            .ShowAt(target, Point { x, y })?;
    }
    POPUP.with(|p| *p.borrow_mut() = rv);
    Ok(())
}

/// Clic droit, touche Menu et Maj+F10 sur une `ListView` : ligne visée
/// (repérée par le nom « nuirow-N » de son contenu) et point dans la liste.
pub(crate) fn list_context(list: &ListView, id: WidgetId) -> Result<EventRevoker> {
    list.cast::<IUIElement>()?
        .ContextRequested(move |sender, args| {
            let (Ok(sender), Ok(args)) = (sender.ok(), args.ok()) else {
                return;
            };
            let _ = args.SetHandled(true);
            let mut p = Point { x: 24.0, y: 24.0 };
            let positioned = args.TryGetPosition(sender, &mut p).unwrap_or(false);
            let mut row = args
                .cast::<IRoutedEventArgs>()
                .and_then(|a| a.OriginalSource())
                .ok()
                .and_then(|src| row_of(&src));
            if row.is_none() && !positioned {
                // Clavier : la ligne sélectionnée.
                row = sender
                    .cast::<ISelector>()
                    .and_then(|s| s.SelectedIndex())
                    .ok()
                    .filter(|i| *i >= 0)
                    .map(|i| i as usize);
            }
            emit(UiEvent::ContextMenuRequested {
                id,
                row,
                x: p.x,
                y: p.y,
            });
        })
}

/// Ligne d'une liste visée par `src` (glisser-déposer).
pub(crate) fn row_of_pub(src: &IInspectable) -> Option<usize> {
    row_of(src)
}

/// Remonte l'arbre visuel depuis `src` jusqu'au contenu d'une ligne.
fn row_of(src: &IInspectable) -> Option<usize> {
    let mut cur: DependencyObject = src.cast().ok()?;
    for _ in 0..16 {
        if let Ok(fe) = cur.cast::<IFrameworkElement>() {
            if let Some(n) = fe.Name().ok().and_then(|n| {
                n.to_string()
                    .strip_prefix("nuirow-")
                    .and_then(|i| i.parse().ok())
            }) {
                return Some(n);
            }
            if cur.cast::<IListViewBase>().is_ok() {
                return None;
            }
        }
        cur = VisualTreeHelper::GetParent(&cur).ok()?;
    }
    None
}

// ── Dialogues ───────────────────────────────────────────────────────────

/// `ContentDialog` : boutons non-Annuler en principal puis secondaire,
/// Annuler en bouton de fermeture (Échap), à droite comme le veut Windows.
pub(crate) fn show_dialog(
    root: Option<XamlRoot>,
    d: Dialog,
    done: Box<dyn FnOnce(DialogResponse)>,
) -> Result<()> {
    if DIALOGS.with(|m| !m.borrow().is_empty()) {
        QUEUED.with(|q| q.borrow_mut().push_back((root, d, done)));
        return Ok(());
    }
    let dialog = ContentDialog::new()?;
    let cd = dialog.cast::<IContentDialog>()?;
    cd.SetTitle(&xaml::boxed(&d.title)?)?;
    let body = StackPanel::new()?;
    body.cast::<IStackPanel>()?.SetSpacing(12.0)?;
    if !d.message.is_empty() {
        let t = xaml::text_block(&d.message)?;
        t.cast::<ITextBlock>()?
            .SetTextWrapping(TextWrapping::Wrap)?;
        xaml::append(&body, &t)?;
    }
    let input = match &d.input {
        Some(i) => {
            let tb = TextBox::new()?;
            let t = tb.cast::<ITextBox>()?;
            t.SetText(&i.text)?;
            if !i.placeholder.is_empty() {
                t.SetPlaceholderText(&i.placeholder)?;
            }
            let chars: Vec<char> = i.text.chars().collect();
            let (a, b) = i.selection.unwrap_or((0, chars.len()));
            // Positions en unités UTF-16 (TextBox).
            let utf16 = |n: usize| {
                chars[..n.min(chars.len())]
                    .iter()
                    .map(|c| c.len_utf16())
                    .sum::<usize>() as i32
            };
            let (start, len) = (utf16(a), utf16(b) - utf16(a));
            let loaded = xaml::fe(&tb)?.Loaded(move |sender, _| {
                if let Ok(s) = sender.ok() {
                    if let Ok(t) = s.cast::<ITextBox>() {
                        let _ = s
                            .cast::<IUIElement>()
                            .and_then(|u| u.Focus(FocusState::Programmatic));
                        let _ = t.Select(start, len.max(0));
                    }
                }
            })?;
            std::mem::forget(loaded);
            xaml::append(&body, &tb)?;
            Some(tb)
        }
        None => None,
    };
    dialog
        .cast::<IContentControl>()?
        .SetContent(&body.cast::<IInspectable>()?)?;

    let mut pending = PendingDialog {
        done,
        input,
        primary: None,
        secondary: None,
        close: None,
    };
    let mut default = None;
    for (i, b) in d.buttons.iter().enumerate() {
        if b.role == ButtonRole::Cancel {
            if pending.close.is_none() {
                cd.SetCloseButtonText(&b.label)?;
                pending.close = Some(i);
            }
            continue;
        }
        let which = if pending.primary.is_none() {
            cd.SetPrimaryButtonText(&b.label)?;
            pending.primary = Some(i);
            ContentDialogButton::Primary
        } else if pending.secondary.is_none() {
            cd.SetSecondaryButtonText(&b.label)?;
            pending.secondary = Some(i);
            ContentDialogButton::Secondary
        } else {
            continue;
        };
        if b.role == ButtonRole::Default {
            default = Some(which);
        }
    }
    cd.SetDefaultButton(default.unwrap_or(ContentDialogButton::None))?;
    if let Some(r) = root {
        xaml::ui(&dialog)?.SetXamlRoot(&r)?;
    }
    if let Some(s) = xaml::style("DefaultContentDialogStyle") {
        xaml::fe(&dialog)?.SetStyle(&s)?;
    }

    let key = NEXT.with(|n| {
        let k = n.get();
        n.set(k + 1);
        k
    });
    DIALOGS.with(|m| m.borrow_mut().insert(key, pending));
    let op = cd.ShowAsync()?;
    op.SetCompleted(&AsyncOperationCompletedHandler::new(move |op, status| {
        let result = match (op.as_ref(), status) {
            (Some(op), AsyncStatus::Completed) => op
                .GetResults()
                .map(|r: ContentDialogResult| r.0)
                .unwrap_or(0),
            _ => 0,
        };
        // Terminé sur le thread UI ; repassé par la file pour ne pas
        // rappeler la couche métier pendant le traitement XAML.
        crate::backend::post(Box::new(move || finish_dialog(key, result)));
        Ok(())
    }))?;
    Ok(())
}

fn finish_dialog(key: u64, result: i32) {
    let Some(p) = DIALOGS.with(|m| m.borrow_mut().remove(&key)) else {
        return;
    };
    let text = p
        .input
        .as_ref()
        .and_then(|t| t.cast::<ITextBox>().ok()?.Text().ok())
        .map(|s| s.to_string())
        .unwrap_or_default();
    let button = match ContentDialogResult(result) {
        ContentDialogResult::Primary => p.primary,
        ContentDialogResult::Secondary => p.secondary,
        _ => p.close,
    };
    (p.done)(DialogResponse { button, text });
    // Dialogue suivant, s'il y en a un en attente.
    if DIALOGS.with(|m| m.borrow().is_empty()) {
        if let Some((root, d, done)) = QUEUED.with(|q| q.borrow_mut().pop_front()) {
            if let Err(e) = show_dialog(root, d, done) {
                eprintln!("NativeUI : dialogue impossible : {e}");
            }
        }
    }
}

// ── Sélecteurs de fichiers ──────────────────────────────────────────────

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Boîte de dialogue de fichiers du shell Windows (modale, bloquante).
pub(crate) fn pick(owner: HWND, d: &FileDialog) -> Vec<PathBuf> {
    unsafe { pick_inner(owner, d) }.unwrap_or_default()
}

unsafe fn create<T: Interface>(clsid: &windows_core::GUID) -> Result<T> {
    let mut ptr = std::ptr::null_mut();
    CoCreateInstance(
        clsid,
        std::ptr::null_mut(),
        CLSCTX_INPROC_SERVER as _,
        &T::IID,
        &mut ptr,
    )
    .ok()?;
    Ok(T::from_raw(ptr))
}

unsafe fn shell_item(path: &Path) -> Option<IShellItem> {
    let w = wide_path(path);
    let mut ptr = std::ptr::null_mut();
    SHCreateItemFromParsingName(
        PCWSTR(w.as_ptr()),
        std::ptr::null_mut(),
        &IShellItem::IID,
        &mut ptr,
    )
    .ok()
    .ok()?;
    Some(IShellItem::from_raw(ptr))
}

unsafe fn item_path(item: &IShellItem) -> Option<PathBuf> {
    let mut name = windows_core::PWSTR::null();
    item.GetDisplayName(SIGDN_FILESYSPATH, &mut name)
        .ok()
        .ok()?;
    let s = name.to_string().ok();
    CoTaskMemFree(name.0 as _);
    s.map(PathBuf::from)
}

unsafe fn pick_inner(owner: HWND, d: &FileDialog) -> Result<Vec<PathBuf>> {
    let save = d.mode == FileDialogMode::Save;
    let dialog: IFileDialog = if save {
        create::<IFileSaveDialog>(&FileSaveDialog)?.cast()?
    } else {
        create::<IFileOpenDialog>(&FileOpenDialog)?.cast()?
    };
    let mut opts = 0;
    dialog.GetOptions(&mut opts).ok()?;
    opts |= FOS_FORCEFILESYSTEM as u32;
    match d.mode {
        FileDialogMode::OpenFolder => opts |= FOS_PICKFOLDERS as u32,
        FileDialogMode::OpenFiles => opts |= FOS_ALLOWMULTISELECT as u32,
        FileDialogMode::Save => opts |= FOS_OVERWRITEPROMPT as u32,
        FileDialogMode::OpenFile => {}
    }
    dialog.SetOptions(opts).ok()?;
    if !d.title.is_empty() {
        let t = wide(&d.title);
        dialog.SetTitle(PCWSTR(t.as_ptr())).ok()?;
    }
    if let Some(l) = &d.accept_label {
        let t = wide(l);
        dialog.SetOkButtonLabel(PCWSTR(t.as_ptr())).ok()?;
    }
    if let Some(name) = &d.file_name {
        let t = wide(name);
        dialog.SetFileName(PCWSTR(t.as_ptr())).ok()?;
    }
    if let Some(item) = d.directory.as_deref().and_then(|p| shell_item(p)) {
        dialog.SetFolder(&item).ok()?;
    }
    // Annulation : HRESULT_FROM_WIN32(ERROR_CANCELLED), liste vide.
    if dialog.Show(Some(owner)).is_err() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    if d.mode == FileDialogMode::OpenFiles {
        let items = dialog.cast::<IFileOpenDialog>()?.GetResults()?;
        let mut n = 0;
        items.GetCount(&mut n).ok()?;
        for i in 0..n {
            if let Some(p) = items.GetItemAt(i).ok().and_then(|it| item_path(&it)) {
                out.push(p);
            }
        }
    } else if let Some(p) = dialog.GetResult().ok().and_then(|it| item_path(&it)) {
        out.push(p);
    }
    Ok(out)
}

// ── Fichiers ────────────────────────────────────────────────────────────

/// Corbeille de Windows (annulable depuis l'Explorateur).
pub(crate) fn move_to_trash(owner: HWND, path: &Path) -> std::result::Result<(), String> {
    // Liste de chemins terminée par deux zéros.
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        hwnd: owner,
        wFunc: FO_DELETE as _,
        pFrom: from.as_ptr(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as _,
        ..Default::default()
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 {
        return Err(format!("la corbeille a refusé l'élément (code {r:#x})"));
    }
    if op.fAnyOperationsAborted.as_bool() {
        return Err("opération annulée".into());
    }
    Ok(())
}

pub(crate) fn reveal(path: &Path) -> std::result::Result<(), String> {
    if !path.exists() {
        return Err(format!("{} n'existe pas", path.display()));
    }
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[allow(dead_code)]
fn _hstring(s: &str) -> HSTRING {
    HSTRING::from(s)
}
