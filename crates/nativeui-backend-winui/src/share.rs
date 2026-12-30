//! Feuille de partage de Windows (`DataTransferManager`).
//!
//! Une application de bureau l'ouvre pour une fenêtre, par
//! `IDataTransferManagerInterop`. Windows demande alors le contenu par
//! `DataRequested` ; les fichiers se lisent de façon asynchrone, sous un
//! report de la demande.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use windows_core::{EventRevoker, Interface, Result};

use nativeui_platform::{PlatformError, PlatformResult, ShareContent};

use crate::bindings::*;
use crate::dnd::{fetch, put_files, Item};

thread_local! {
    /// Abonnement du dernier partage : Windows peut redemander le contenu
    /// tant que la feuille est ouverte.
    static ASKED: RefCell<Option<EventRevoker>> = const { RefCell::new(None) };
}

/// Titre de la feuille. Windows refuse un partage qui n'en a pas : à
/// défaut, le nom du premier fichier, l'adresse ou le début du texte.
fn title(content: &ShareContent) -> String {
    let file = content.files.first().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
    let text = content.text.as_deref().and_then(|t| t.lines().map(str::trim).find(|l| !l.is_empty()));
    [Some(content.title.trim().to_owned()), file, content.url.clone(), text.map(|t| t.chars().take(80).collect())]
        .into_iter()
        .flatten()
        .find(|t| !t.is_empty())
        .unwrap_or_else(|| "…".into())
}

/// Adresse que Windows range parmi les pages web ; les autres sont des
/// liens d'application.
fn is_web(url: &str) -> bool {
    let scheme = url.split(':').next().unwrap_or_default();
    scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
}

fn failed(what: &str, e: windows_core::Error) -> PlatformError {
    PlatformError::Failed(format!("{what} : {e}"))
}

/// Contenu vérifié, prêt à être mis dans le paquet que Windows demande.
struct Parcel {
    title: String,
    text: Option<String>,
    /// L'adresse, et si c'est une page web.
    url: Option<(bool, Uri)>,
    files: Vec<PathBuf>,
}

impl Parcel {
    fn new(content: &ShareContent) -> PlatformResult<Self> {
        let url = match &content.url {
            Some(url) => Some((is_web(url), Uri::CreateUri(url).map_err(|e| failed(&format!("adresse {url}"), e))?)),
            None => None,
        };
        Ok(Self {
            title: title(content),
            // Une application qui ne lit que du texte reçoit au moins l'adresse.
            text: content.text.clone().or_else(|| content.url.clone()),
            url,
            // Windows ne prend que des chemins complets.
            files: content.files.iter().map(std::path::absolute).collect::<std::io::Result<_>>().map_err(|e| PlatformError::Failed(e.to_string()))?,
        })
    }

    /// Remplit `data`, puis appelle `done` une fois, d'un thread quelconque
    /// s'il y a des fichiers à lire.
    fn fill(&self, data: &DataPackage, done: impl Fn(Result<()>) + Send + Sync + 'static) {
        let ready = self.fill_text(data);
        if ready.is_err() || self.files.is_empty() {
            return done(ready);
        }
        let read: Arc<Mutex<Vec<Option<Result<Item>>>>> = Arc::new(Mutex::new(self.files.iter().map(|_| None).collect()));
        let done = Arc::new(done);
        for (i, path) in self.files.iter().enumerate() {
            let (read, data, done) = (read.clone(), data.clone(), done.clone());
            fetch(path, move |item| {
                let all = {
                    let mut read = read.lock().unwrap_or_else(|e| e.into_inner());
                    read[i] = Some(item);
                    if read.iter().any(Option::is_none) {
                        return;
                    }
                    read.iter_mut().filter_map(Option::take).collect::<Result<Vec<Item>>>()
                };
                // Un fichier illisible arrête le partage : en envoyer une
                // partie sans le dire serait pire.
                done(all.and_then(|items| put_files(&data, &items)));
            });
        }
    }

    fn fill_text(&self, data: &DataPackage) -> Result<()> {
        data.Properties()?.SetTitle(&self.title)?;
        if let Some(text) = &self.text {
            data.SetText(text)?;
        }
        match &self.url {
            Some((true, url)) => data.cast::<IDataPackage2>()?.SetWebLink(url)?,
            Some((false, url)) => data.cast::<IDataPackage2>()?.SetApplicationLink(url)?,
            None => {}
        }
        data.SetRequestedOperation(DataPackageOperation::Copy)
    }
}

/// Ouvre la feuille de partage au-dessus de `hwnd`.
pub(crate) fn share(hwnd: HWND, content: &ShareContent) -> PlatformResult<()> {
    if !DataTransferManager::IsSupported().map_err(|e| failed("partage", e))? {
        return Err("cette édition de Windows n'a pas de feuille de partage".into());
    }
    let parcel = Parcel::new(content)?;
    let open = || -> Result<()> {
        let interop = windows_core::factory::<DataTransferManager, IDataTransferManagerInterop>()?;
        // SAFETY: `hwnd` est celui d'une fenêtre ouverte de ce thread, et
        // `DataTransferManager` est la classe que rend cet appel.
        let manager: DataTransferManager = unsafe { interop.GetForWindow(hwnd)? };
        // L'abonnement précédent part avant : une seule réponse par demande.
        ASKED.with(|a| a.take());
        let asked = manager.DataRequested(move |_, args| {
            let Ok(request) = args.ok().and_then(|a| a.Request()) else { return };
            let Ok(deferral) = request.GetDeferral() else { return };
            let answer = request.clone();
            let done = move |r: Result<()>| {
                if let Err(e) = r {
                    let _ = answer.FailWithDisplayText(&e.message().to_string());
                }
                let _ = deferral.Complete();
            };
            match request.Data() {
                Ok(data) => parcel.fill(&data, done),
                Err(e) => done(Err(e)),
            }
        })?;
        ASKED.with(|a| a.replace(Some(asked)));
        // SAFETY: `hwnd`, comme plus haut ; aucun emprunt n'est en cours si
        // Windows demande le contenu pendant l'appel.
        unsafe { interop.ShowShareUIForWindow(hwnd) }.ok()
    };
    open().map_err(|e| failed("feuille de partage", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_partage_a_toujours_un_titre() {
        let content = |title: &str, text: Option<&str>, url: Option<&str>, files: &[&str]| ShareContent {
            title: title.into(),
            text: text.map(Into::into),
            url: url.map(Into::into),
            files: files.iter().map(PathBuf::from).collect(),
        };
        assert_eq!(title(&content("Notes", Some("a"), None, &["b.txt"])), "Notes");
        assert_eq!(title(&content(" ", Some("a"), None, &["dossier/b.txt"])), "b.txt");
        assert_eq!(title(&content("", Some("a"), Some("https://a.fr"), &[])), "https://a.fr");
        assert_eq!(title(&content("", Some("\n  première ligne \nseconde"), None, &[])), "première ligne");
        assert_eq!(title(&content("", Some(&"é".repeat(200)), None, &[])).chars().count(), 80);
        assert!(!title(&content("", Some(" "), None, &[])).is_empty());
    }

    /// Le vrai paquet de Windows, sans ouvrir la feuille.
    #[test]
    fn le_paquet_contient_tout() {
        // SAFETY: ce thread de test n'a pas encore d'appartement COM.
        let _ = unsafe { RoInitialize(1) };
        let file = std::env::temp_dir().join(format!("nativeui-partage-{}.txt", std::process::id()));
        std::fs::write(&file, "bonjour").unwrap();
        let fill = |content: &ShareContent| {
            let data = DataPackage::new().unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            let tx = Mutex::new(tx);
            Parcel::new(content).unwrap().fill(&data, move |r| tx.lock().unwrap().send(r).unwrap());
            (data, rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap())
        };
        let mut content = ShareContent {
            text: Some("texte".into()),
            url: Some("https://example.invalid/a".into()),
            files: vec![file.clone(), std::env::temp_dir()],
            ..Default::default()
        };
        let (data, r) = fill(&content);
        r.unwrap();
        assert_eq!(data.Properties().unwrap().Title().unwrap(), file.file_name().unwrap().to_string_lossy());
        let view = data.GetView().unwrap();
        for format in [StandardDataFormats::Text(), StandardDataFormats::WebLink()].map(Result::unwrap) {
            assert!(view.Contains(&format).unwrap(), "{format}");
        }
        let items = view.GetStorageItemsAsync().unwrap().join().unwrap();
        assert_eq!(items.Size().unwrap(), 2);
        // Windows rend le nom long d'un chemin donné en nom court (`RUNNER~1`).
        let shared = PathBuf::from(items.GetAt(0).unwrap().Path().unwrap().to_string());
        assert_eq!(shared.canonicalize().unwrap(), file.canonicalize().unwrap());

        content.files.push(std::env::temp_dir().join("nativeui-inexistant"));
        assert!(fill(&content).1.is_err(), "un fichier absent arrête tout");
        let _ = std::fs::remove_file(&file);
        assert!(Parcel::new(&ShareContent { url: Some("pas une adresse".into()), ..Default::default() }).is_err());
    }

    #[test]
    fn les_adresses_web_sont_reconnues() {
        assert!(is_web("https://a.fr") && is_web("HTTP://a.fr"));
        assert!(!is_web("mailto:a@b.fr") && !is_web("httpx://a"));
    }
}
