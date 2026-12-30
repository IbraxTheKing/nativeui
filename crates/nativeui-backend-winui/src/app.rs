//! Démarrage de WinUI 3 dans un exécutable Rust « non empaqueté » :
//!
//! 1. sensibilité DPI par moniteur (v2) et appartement WinRT monothread ;
//! 2. bootstrap du Windows App Runtime 2.x (`MddBootstrapInitialize2`,
//!    chargé dynamiquement depuis `Microsoft.WindowsAppRuntime.Bootstrap.dll`
//!    placé à côté de l'exécutable par `build.rs`), sauf dans une application
//!    autonome, qui apporte WinUI avec elle (`tools/windows/autonome.py`) ;
//! 3. `Application.Start` avec une classe dérivée d'`Application`
//!    (agrégation COM) qui implémente `OnLaunched` et
//!    `IXamlMetadataProvider` — indispensable pour que XAML résolve les
//!    contrôles de `Microsoft.UI.Xaml.Controls` (NavigationView…).

use windows_core::{implement, Array, Interface, Ref, Result, HSTRING, PCSTR, PCWSTR};

use crate::bindings::*;

/// Version du Windows App Runtime visée (`WINDOWSAPPSDK_RELEASE_MAJORMINOR`).
pub(crate) const RUNTIME_MAJOR_MINOR: u32 = 0x0002_0007;
pub(crate) const RUNTIME_LABEL: &str = "2.7";

const BOOTSTRAP_DLL: &str = "Microsoft.WindowsAppRuntime.Bootstrap.dll";
/// `MddBootstrapInitializeOptions_OnNoMatch_ShowUI | _OnPackageIdentity_NOOP`.
const BOOTSTRAP_OPTIONS: i32 = 0x0008 | 0x0010;
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;

type MddBootstrapInitialize2 =
    unsafe extern "system" fn(u32, PCWSTR, u64, i32) -> windows_core::HRESULT;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Prépare le processus. À appeler une seule fois, avant toute API WinUI.
pub(crate) fn bootstrap() -> std::result::Result<(), String> {
    // SAFETY: chaînes terminées par un zéro et vivantes pendant les appels ;
    // la fonction prise dans la DLL a la signature de sa documentation.
    unsafe {
        // Échoue sans conséquence si un manifeste a déjà fixé le mode DPI.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let hr = RoInitialize(0 /* RO_INIT_SINGLETHREADED */);
        if hr.0 == RPC_E_CHANGED_MODE {
            return Err("le thread UI est déjà en appartement multithread (MTA) ; \
                        WinUI exige un thread STA : créez l'Application sur le thread principal"
                .into());
        }

        if let Some(result) = beside_the_app() {
            return result;
        }

        let dll = wide(BOOTSTRAP_DLL);
        let module = LoadLibraryW(PCWSTR(dll.as_ptr()));
        if module.is_null() {
            return Err(format!(
                "{BOOTSTRAP_DLL} introuvable. Elle est copiée à côté de l'exécutable par la \
                 compilation (voir crates/nativeui-backend-winui/README.md)"
            ));
        }
        let Some(proc) = GetProcAddress(module, PCSTR(c"MddBootstrapInitialize2".as_ptr().cast()))
        else {
            return Err(format!(
                "{BOOTSTRAP_DLL} : MddBootstrapInitialize2 absente (version trop ancienne ?)"
            ));
        };
        let init: MddBootstrapInitialize2 = std::mem::transmute(proc);
        let tag = [0u16];
        init(
            RUNTIME_MAJOR_MINOR,
            PCWSTR(tag.as_ptr()),
            0,
            BOOTSTRAP_OPTIONS,
        )
        .ok()
        .map_err(|e| {
            format!(
                "Windows App Runtime {RUNTIME_LABEL} indisponible ({e}). Installez-le depuis \
                 https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe"
            )
        })
    }
}

/// Application autonome (`tools/windows/autonome.py`) : WinUI est à côté de
/// l'exécutable et son manifeste en déclare les classes ; rien à chercher sur
/// le PC. `None` : application ordinaire.
unsafe fn beside_the_app() -> Option<std::result::Result<(), String>> {
    const RUNTIME_DLL: &str = "Microsoft.WindowsAppRuntime.dll";
    let path = std::env::current_exe().ok()?.with_file_name(RUNTIME_DLL);
    if !path.exists() {
        return None;
    }
    let name = wide(&path.to_string_lossy());
    let module = LoadLibraryW(PCWSTR(name.as_ptr()));
    if module.is_null() {
        return Some(Err(format!("{RUNTIME_DLL} illisible : réinstallez l'application")));
    }
    // Prépare la recherche des classes ; sans cet export, le manifeste suffit.
    if let Some(f) = GetProcAddress(module, PCSTR(c"WindowsAppRuntime_EnsureIsLoaded".as_ptr().cast())) {
        let load: unsafe extern "system" fn() -> windows_core::HRESULT = std::mem::transmute(f);
        if let Err(e) = load().ok() {
            return Some(Err(format!("WinUI ne démarre pas ({e}) : réinstallez l'application")));
        }
    }
    Some(Ok(()))
}

/// Classe dérivée d'`Application` (agrégation WinRT).
#[implement(IApplicationOverrides, IXamlMetadataProvider, Compose = true)]
struct App {
    provider: XamlControlsXamlMetaDataProvider,
}

impl IApplicationOverrides_Impl for App_Impl {
    fn OnLaunched(&self, _args: Ref<LaunchActivatedEventArgs>) -> Result<()> {
        crate::on_launched();
        Ok(())
    }
}

impl IXamlMetadataProvider_Impl for App_Impl {
    fn GetXamlType(&self, r#type: &TypeName) -> Result<IXamlType> {
        self.provider
            .cast::<IXamlMetadataProvider>()?
            .GetXamlType(r#type)
    }

    fn GetXamlTypeByFullName(&self, full_name: &HSTRING) -> Result<IXamlType> {
        self.provider
            .cast::<IXamlMetadataProvider>()?
            .GetXamlTypeByFullName(&full_name.to_string_lossy())
    }

    fn GetXmlnsDefinitions(&self) -> Result<Array<XmlnsDefinition>> {
        self.provider
            .cast::<IXamlMetadataProvider>()?
            .GetXmlnsDefinitions()
    }
}

/// Boucle XAML bloquante : rend la main après `Application.Exit()`.
pub(crate) fn start() -> Result<()> {
    Application::Start(&ApplicationInitializationCallback::new(|_| {
        let _ = XamlControlsXamlMetaDataProvider::Initialize();
        let app = XamlControlsXamlMetaDataProvider::new()
            .and_then(|provider| Application::compose(App { provider }));
        match app {
            Ok(app) => {
                // Sinon WinUI s'arrête avec sa dernière fenêtre, même quand l'application
                // a demandé à continuer (`set_quit_on_last_window_closed`) : le cœur décide.
                if let Err(e) = app.cast::<IApplication3>().and_then(|a| a.SetDispatcherShutdownMode(DispatcherShutdownMode::OnExplicitShutdown)) {
                    eprintln!("NativeUI (WinUI) : arrêt explicite indisponible : {e}");
                }
                crate::store_application(app)
            }
            Err(e) => eprintln!("NativeUI (WinUI) : création de l'application impossible : {e}"),
        }
    }))
}
