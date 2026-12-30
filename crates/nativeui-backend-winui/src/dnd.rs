//! Glisser-déposer WinUI : fichiers de l'Explorateur déposés sur la fenêtre
//! ou sur une liste (`AllowDrop`, `DragOver`, `Drop`, éléments de stockage
//! lus de façon asynchrone), lignes d'une `ListView` glissées sur une autre
//! (`CanDragItems`, `DragItemsStarting`) ; `ScrollViewer` qui suit la fin.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use windows_core::{EventRevoker, Interface, Result};
use windows_future::{AsyncOperationCompletedHandler, AsyncStatus};

use nativeui_platform::{UiEvent, WidgetId};

use crate::bindings::*;
use crate::emit;

thread_local! {
    /// Ligne en cours de glissement : (liste, indice).
    static DRAGGED_ROW: Cell<Option<(WidgetId, usize)>> = const { Cell::new(None) };
    /// Abonnements des fenêtres (gardés pour toute la vie de l'application).
    static KEEP: RefCell<Vec<EventRevoker>> = const { RefCell::new(Vec::new()) };
}

/// Texte posé dans le paquet d'une ligne glissée (exigé par WinUI pour
/// qu'un dépôt soit proposé).
const ROW_TEXT: &str = "nativeui-row";

/// Indice de ligne d'un élément d'une liste NativeUI (nom « nuirow-N »).
fn row_index(item: &windows_core::IInspectable) -> Option<usize> {
    item.cast::<IFrameworkElement>().ok()?.Name().ok()?.to_string().strip_prefix("nuirow-")?.parse().ok()
}

/// Accepte les fichiers déposés sur `el` (fenêtre, canvas) ; `list` : la
/// liste elle-même, pour viser une ligne et glisser les lignes.
pub(crate) fn install(el: &UIElement, id: WidgetId, list: Option<&ListView>) -> Result<Vec<EventRevoker>> {
    let u = el.cast::<IUIElement>()?;
    u.SetAllowDrop(true)?;
    let mut revokers = Vec::new();
    let is_list_over = list.is_some();
    revokers.push(u.DragOver(move |_, args| {
        let Ok(args) = args.ok() else { return };
        let files = args.DataView().and_then(|v| v.Contains(&StandardDataFormats::StorageItems()?)).unwrap_or(false);
        let row = DRAGGED_ROW.with(|d| d.get()).filter(|(list, _)| *list == id).is_some();
        let op = if files { DataPackageOperation::Copy } else if row { DataPackageOperation::Move } else { DataPackageOperation::None };
        let _ = args.SetAcceptedOperation(op);
        // Une liste traite le dépôt elle-même (la fenêtre ne le revoit pas).
        if is_list_over && op != DataPackageOperation::None {
            let _ = args.SetHandled(true);
        }
    })?);
    let is_list = list.is_some();
    revokers.push(u.Drop(move |_, args| {
        let Ok(args) = args.ok() else { return };
        if is_list {
            let _ = args.SetHandled(true);
        }
        let target = if is_list {
            args.cast::<IRoutedEventArgs>().and_then(|a| a.OriginalSource()).ok().and_then(|src| crate::system::row_of_pub(&src))
        } else {
            None
        };
        if let Some((list, from)) = DRAGGED_ROW.with(|d| d.take()) {
            if list == id {
                if Some(from) != target {
                    emit(UiEvent::RowDropped { id, from, to: target });
                }
                return;
            }
        }
        let Ok(view) = args.DataView() else { return };
        if !view.Contains(&StandardDataFormats::StorageItems().unwrap_or_default()).unwrap_or(false) {
            return;
        }
        // Les éléments se lisent de façon asynchrone : le report garde le
        // paquet valide jusqu'à la fin.
        let deferral = args.GetDeferral().ok();
        let Ok(op) = view.GetStorageItemsAsync() else { return };
        let deferral = std::sync::Mutex::new(deferral);
        let _ = op.SetCompleted(&AsyncOperationCompletedHandler::new(move |op: windows_core::Ref<windows_future::IAsyncOperation<windows_collections::IVectorView<IStorageItem>>>, status| {
            let mut paths = Vec::new();
            if let (Some(op), AsyncStatus::Completed) = (op.as_ref(), status) {
                if let Ok(items) = op.GetResults() {
                    for i in 0..items.Size().unwrap_or(0) {
                        if let Ok(path) = items.GetAt(i).and_then(|it| it.Path()) {
                            if !path.is_empty() {
                                paths.push(std::path::PathBuf::from(path.to_string()));
                            }
                        }
                    }
                }
            }
            if let Some(d) = deferral.lock().ok().and_then(|mut d| d.take()) {
                let _ = d.Complete();
            }
            if !paths.is_empty() {
                crate::backend::post(Box::new(move || emit(UiEvent::FilesDropped { id, row: target, paths })));
            }
            Ok(())
        }));
    })?);
    if let Some(l) = list {
        let base = l.cast::<IListViewBase>()?;
        base.SetCanDragItems(true)?;
        revokers.push(base.DragItemsStarting(move |_, args| {
            let Ok(args) = args.ok() else { return };
            let row = args.Items().ok().and_then(|v| v.GetAt(0).ok()).and_then(|it| row_index(&it));
            match row {
                Some(r) => {
                    DRAGGED_ROW.with(|d| d.set(Some((id, r))));
                    if let Ok(data) = args.Data() {
                        let _ = data.SetText(ROW_TEXT);
                        let _ = data.SetRequestedOperation(DataPackageOperation::Move);
                    }
                }
                None => {
                    let _ = args.SetCancel(true);
                }
            }
        })?);
    }
    Ok(revokers)
}

/// Fichiers prêts à partir. Windows ne donne un fichier que de façon
/// asynchrone, et le glissement n'attend pas : ils sont lus d'avance. Le
/// numéro distingue deux listes demandées coup sur coup.
pub(crate) type DragFiles = Arc<std::sync::Mutex<(u64, Vec<Option<Item>>)>>;

/// Fichier ou dossier de Windows.
#[derive(Clone)]
pub(crate) struct Item(IStorageItem);
// SAFETY: `StorageFile` et `StorageFolder` sont des classes agiles
// (`MarshalingBehavior(Agile)`), utilisables de tout thread.
unsafe impl Send for Item {}

/// Fait partir de `el` les fichiers de [`load`].
pub(crate) fn offer(el: &UIElement) -> Result<(DragFiles, EventRevoker)> {
    let files = DragFiles::default();
    let ready = files.clone();
    let r = el.cast::<IUIElement>()?.DragStarting(move |_, args| {
        let Ok(args) = args.ok() else { return };
        let items: Vec<Item> = ready.lock().map(|f| f.1.iter().flatten().cloned().collect()).unwrap_or_default();
        let put = || -> Result<()> {
            let data = args.Data()?;
            put_files(&data, &items)?;
            data.SetRequestedOperation(DataPackageOperation::Copy)
        };
        if items.is_empty() || put().is_err() {
            let _ = args.SetCancel(true);
        }
    })?;
    Ok((files, r))
}

pub(crate) fn load(to: &DragFiles, paths: Vec<std::path::PathBuf>) {
    let Ok(turn) = to.lock().map(|mut f| {
        *f = (f.0 + 1, vec![None; paths.len()]);
        f.0
    }) else {
        return;
    };
    for (i, path) in paths.into_iter().enumerate() {
        let (to, name) = (to.clone(), path.display().to_string());
        fetch(&path, move |item| match item {
            Ok(item) => {
                if let Ok(mut f) = to.lock() {
                    if f.0 == turn {
                        f.1[i] = Some(item);
                    }
                }
            }
            Err(e) => eprintln!("NativeUI (WinUI) : {name} ne pourra pas être glissé : {e}"),
        });
    }
}

/// Demande à Windows le fichier ou le dossier `path` ; `done` est appelé une
/// fois, d'un thread quelconque.
pub(crate) fn fetch(path: &std::path::Path, done: impl Fn(Result<Item>) + Send + Sync + 'static) {
    let name = path.to_string_lossy().into_owned();
    let done = Arc::new(done);
    macro_rules! fetch {
        ($class:ident, $get:ident) => {{
            let later = done.clone();
            let asked = $class::$get(&name).and_then(|op| {
                op.SetCompleted(&AsyncOperationCompletedHandler::new(move |op: windows_core::Ref<windows_future::IAsyncOperation<$class>>, _| {
                    later(op.ok().and_then(|op| op.GetResults()).and_then(|f| f.cast()).map(Item));
                    Ok(())
                }))
            });
            if let Err(e) = asked {
                done(Err(e));
            }
        }};
    }
    if path.is_dir() {
        fetch!(StorageFolder, GetFolderFromPathAsync);
    } else {
        fetch!(StorageFile, GetFileFromPathAsync);
    }
}

/// Met les fichiers `items` dans le paquet `data`, en lecture seule.
pub(crate) fn put_files(data: &DataPackage, items: &[Item]) -> Result<()> {
    let items: Vec<_> = items.iter().map(|i| Some(i.0.clone())).collect();
    data.SetStorageItems(&windows_collections::IIterable::from_marshaled(items)?, true)
}

/// Fenêtre : la cible couvre toute sa grille racine.
pub(crate) fn install_window(root: &Grid, id: WidgetId) -> Result<()> {
    let el: UIElement = root.cast()?;
    let r = install(&el, id, None)?;
    KEEP.with(|k| k.borrow_mut().extend(r));
    Ok(())
}

/// Signale la partie visible du `ScrollViewer` (`UiEvent::ViewportChanged`)
/// au défilement et au redimensionnement, seulement si elle change.
pub(crate) fn report_viewport(s: &ScrollViewer, id: WidgetId) -> Result<Vec<EventRevoker>> {
    let last = Arc::new(std::sync::Mutex::new((f64::NAN, f64::NAN)));
    let send = move |sv: &IScrollViewer| {
        let now = (sv.VerticalOffset().unwrap_or(0.0), sv.ViewportHeight().unwrap_or(0.0));
        let mut l = last.lock().unwrap_or_else(|e| e.into_inner());
        if now != *l && now.1 > 0.0 {
            *l = now;
            drop(l);
            emit(UiEvent::ViewportChanged { id, offset: now.0, height: now.1 });
        }
    };
    let sv = s.cast::<IScrollViewer>()?;
    let s1 = send.clone();
    let viewed = sv.ViewChanged(move |sender, _| {
        if let Some(sv) = sender.ok().ok().and_then(|s| s.cast::<IScrollViewer>().ok()) {
            s1(&sv);
        }
    })?;
    let resized = s.cast::<IFrameworkElement>()?.SizeChanged(move |sender, _| {
        if let Some(sv) = sender.ok().ok().and_then(|s| s.cast::<IScrollViewer>().ok()) {
            send(&sv);
        }
    })?;
    Ok(vec![viewed, resized])
}

/// Le `ScrollViewer` revient en bas quand son contenu grandit, tant que
/// l'utilisateur n'est pas remonté.
pub(crate) fn follow_end(s: &ScrollViewer) -> Result<Vec<EventRevoker>> {
    let at_end = Arc::new(AtomicBool::new(true));
    let sv = s.cast::<IScrollViewer>()?;
    let flag = at_end.clone();
    let viewed = sv.ViewChanged(move |sender, _| {
        if let Ok(sv) = sender.ok().and_then(|s| s.cast::<IScrollViewer>()) {
            let (off, max) = (sv.VerticalOffset().unwrap_or(0.0), sv.ScrollableHeight().unwrap_or(0.0));
            flag.store(off >= max - 4.0, Ordering::Relaxed);
        }
    })?;
    let cb = DependencyPropertyChangedCallback::new(move |obj, _| {
        if !at_end.load(Ordering::Relaxed) {
            return;
        }
        if let Ok(sv) = obj.ok().and_then(|o| o.cast::<IScrollViewer>()) {
            let max = sv.ScrollableHeight().unwrap_or(0.0);
            let _ = sv.ScrollToVerticalOffset(max);
        }
    });
    let dobj = s.cast::<IDependencyObject>()?;
    let _token = dobj.RegisterPropertyChangedCallback(&ScrollViewer::ExtentHeightProperty()?, &cb)?;
    Ok(vec![viewed])
}

/// Fait défiler jusqu'à `y`. Tant que le contenu n'est pas assez haut (pas
/// encore mis en page), la demande est reprise toutes les 16 ms pendant 2 s :
/// un `ScrollOffset` envoyé juste après la création n'est pas perdu.
///
/// Un minuteur, et non des tours de boucle : la file du dispatcher peut se
/// vider des dizaines de fois avant la première mise en page. Une demande plus
/// récente (`Entry::scroll_target`) remplace celle-ci.
pub(crate) fn scroll_to(id: WidgetId, s: &ScrollViewer, y: f64) -> Result<()> {
    let sv = s.cast::<IScrollViewer>()?;
    sv.ScrollToVerticalOffset(y.max(0.0))?;
    if sv.ScrollableHeight()? + 0.5 >= y {
        return Ok(());
    }
    use nativeui_platform::Backend as _;
    let Some(b) = crate::backend::current() else { return Ok(()) };
    let mut tries = 125;
    b.start_timer(
        16,
        Box::new(move || {
            tries -= 1;
            // `None` : arbre en cours de modification, on repasse.
            let sv = match crate::backend::with_entry(id, |e| (e.scroll_target == Some(y)).then(|| e.scroll.clone()).flatten()) {
                Some(Some(s)) => s.cast::<IScrollViewer>(),
                Some(None) => return false,
                None => return tries > 0,
            };
            let Ok(sv) = sv else { return false };
            if tries > 0 && sv.ScrollableHeight().unwrap_or(0.0) + 0.5 < y {
                return true;
            }
            let _ = sv.ScrollToVerticalOffset(y);
            false
        }),
    );
    Ok(())
}
