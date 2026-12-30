//! Services du système sous Windows : apparence (thème, accent, animations,
//! contraste élevé), ouverture d'adresses, langue, notifications du centre
//! de notifications et conversions de dates locales.
//!
//! Les notifications passent par `Windows.UI.Notifications` (toasts). Une
//! application non empaquetée doit avoir un AppUserModelID déclaré : il est
//! inscrit sous `HKCU\Software\Classes\AppUserModelId` au premier envoi
//! (nom affiché = titre de la première fenêtre), comme le fait le Windows
//! App SDK.

use std::cell::RefCell;

use windows_core::{Interface, Result, PCWSTR};

use nativeui_platform::{Appearance, Color, ColorScheme};

use crate::bindings_ext::*;

windows_core::link!("shell32.dll" "system" fn ShellExecuteW(hwnd : *mut core::ffi::c_void, op : PCWSTR, file : PCWSTR, params : PCWSTR, dir : PCWSTR, show : i32) -> isize);
windows_core::link!("shell32.dll" "system" fn SetCurrentProcessExplicitAppUserModelID(id : PCWSTR) -> windows_core::HRESULT);
windows_core::link!("user32.dll" "system" fn SystemParametersInfoW(action : u32, param : u32, pv : *mut core::ffi::c_void, winini : u32) -> windows_core::BOOL);
windows_core::link!("advapi32.dll" "system" fn RegGetValueW(hkey : isize, subkey : PCWSTR, value : PCWSTR, flags : u32, kind : *mut u32, data : *mut core::ffi::c_void, cb : *mut u32) -> i32);
windows_core::link!("advapi32.dll" "system" fn RegSetKeyValueW(hkey : isize, subkey : PCWSTR, value : PCWSTR, kind : u32, data : *const core::ffi::c_void, cb : u32) -> i32);
windows_core::link!("kernel32.dll" "system" fn FileTimeToLocalFileTime(ft : *const u64, local : *mut u64) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn LocalFileTimeToFileTime(local : *const u64, ft : *mut u64) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn GetUserDefaultLocaleName(name : *mut u16, len : i32) -> i32);

windows_core::link!("kernel32.dll" "system" fn GetPhysicallyInstalledSystemMemory(kib : *mut u64) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn EnumDisplayMonitors(hdc : *mut core::ffi::c_void, clip : *const [i32; 4], each : MonitorProc, data : isize) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn GetMonitorInfoW(monitor : *mut core::ffi::c_void, info : *mut MonitorInfo) -> windows_core::BOOL);
windows_core::link!("shcore.dll" "system" fn GetDpiForMonitor(monitor : *mut core::ffi::c_void, kind : i32, x : *mut u32, y : *mut u32) -> windows_core::HRESULT);
windows_core::link!("gdi32.dll" "system" fn CreateDCW(driver : PCWSTR, device : PCWSTR, port : PCWSTR, mode : *const core::ffi::c_void) -> *mut core::ffi::c_void);
windows_core::link!("gdi32.dll" "system" fn GetDeviceCaps(hdc : *mut core::ffi::c_void, index : i32) -> i32);
windows_core::link!("gdi32.dll" "system" fn DeleteDC(hdc : *mut core::ffi::c_void) -> windows_core::BOOL);

type MonitorProc = unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, *mut [i32; 4], isize) -> windows_core::BOOL;

/// `MONITORINFOEXW`.
#[repr(C)]
struct MonitorInfo {
    size: u32,
    /// Gauche, haut, droite, bas, en pixels physiques.
    monitor: [i32; 4],
    work: [i32; 4],
    flags: u32,
    device: [u16; 32],
}

const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
const RRF_RT_REG_SZ: u32 = 0x02;
const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
const RRF_RT_REG_DWORD: u32 = 0x10;
const REG_SZ: u32 = 1;
const SPI_GETHIGHCONTRAST: u32 = 0x0042;
const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
const HCF_HIGHCONTRASTON: u32 = 1;
const SW_SHOWNORMAL: i32 = 1;

#[repr(C)]
struct HighContrast {
    size: u32,
    flags: u32,
    scheme: *mut u16,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn reg_dword(key: &str, value: &str) -> Option<u32> {
    let (k, v) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut cb = 4u32;
    // SAFETY: tampons valides pour la durée de l'appel.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(k.as_ptr()),
            PCWSTR(v.as_ptr()),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut _,
            &mut cb,
        )
    };
    (r == 0).then_some(data)
}

fn reg_set_string(key: &str, value: &str, data: &str) {
    let (k, v, d) = (wide(key), wide(value), wide(data));
    // SAFETY: chaînes terminées par zéro ; taille en octets.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(k.as_ptr()),
            PCWSTR(v.as_ptr()),
            REG_SZ,
            d.as_ptr() as *const _,
            (d.len() * 2) as u32,
        );
    }
}

// ── Apparence ───────────────────────────────────────────────────────────

/// Thème des apps choisi par l'utilisateur (Paramètres > Couleurs).
pub(crate) fn system_dark() -> bool {
    reg_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "AppsUseLightTheme",
    )
    .map(|v| v == 0)
    .unwrap_or(false)
}

/// Couleur d'accent (DWM, `0xAABBGGRR`).
pub(crate) fn accent() -> Option<Color> {
    let v = reg_dword("Software\\Microsoft\\Windows\\DWM", "AccentColor")?;
    Some(Color::rgb((v & 0xff) as u8, ((v >> 8) & 0xff) as u8, ((v >> 16) & 0xff) as u8))
}

pub(crate) fn appearance(scheme: ColorScheme) -> Appearance {
    let dark = match scheme {
        ColorScheme::Dark => true,
        ColorScheme::Light => false,
        ColorScheme::System => system_dark(),
    };
    let mut animations: windows_core::BOOL = true.into();
    let mut hc = HighContrast { size: std::mem::size_of::<HighContrast>() as u32, flags: 0, scheme: std::ptr::null_mut() };
    // SAFETY: structures de la taille attendue par chaque action.
    let (anim_ok, hc_ok) = unsafe {
        (
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut animations as *mut _ as *mut _, 0).as_bool(),
            SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.size, &mut hc as *mut _ as *mut _, 0).as_bool(),
        )
    };
    Appearance {
        dark,
        accent: accent(),
        reduced_motion: anim_ok && !animations.as_bool(),
        high_contrast: hc_ok && hc.flags & HCF_HIGHCONTRASTON != 0,
    }
}

// ── Adresses et langue ──────────────────────────────────────────────────

pub(crate) fn open_uri(uri: &str) -> std::result::Result<(), String> {
    let (op, file) = (wide("open"), wide(uri));
    // SAFETY: chaînes terminées par zéro.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            PCWSTR(op.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if r > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecute : code {r}"))
    }
}

/// Remet un PDF à l'application associée, qui l'imprime sur l'imprimante par
/// défaut.
pub(crate) fn print(path: &std::path::Path) -> std::result::Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    // L'application PDF lit le fichier quand elle veut, sans le dire :
    // imprimer une copie, et effacer celles de la veille.
    let dir = std::env::temp_dir().join("nativeui-impression");
    std::fs::create_dir_all(&dir).map_err(|e| format!("impression : {e}"))?;
    let day = std::time::Duration::from_secs(24 * 3600);
    for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if old.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > day)) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    let stamp = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos());
    let copy = dir.join(format!("{}-{stamp}.pdf", std::process::id()));
    std::fs::write(&copy, std::fs::read(path).map_err(|e| format!("impression : {e}"))?).map_err(|e| format!("impression : {e}"))?;

    let op = wide("print");
    let file: Vec<u16> = copy.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY : chaînes terminées par zéro.
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), PCWSTR(op.as_ptr()), PCWSTR(file.as_ptr()), PCWSTR::null(), PCWSTR::null(), 0) };
    match r {
        33.. => Ok(()),
        // SE_ERR_NOASSOC, SE_ERR_ASSOCINCOMPLETE
        31 | 27 => Err("aucune application installée ne sait imprimer un PDF".into()),
        r => Err(format!("impression : ShellExecute, code {r}")),
    }
}

/// Modèle de la machine, écrit par le constructeur.
pub(crate) fn device_model() -> Option<String> {
    let (k, v) = (wide("HARDWARE\\DESCRIPTION\\System\\BIOS"), wide("SystemProductName"));
    let mut buf = [0u16; 128];
    let mut cb = (buf.len() * 2) as u32;
    // SAFETY : la taille annoncée est celle du tampon, en octets.
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut cb) };
    let s = String::from_utf16_lossy(&buf).split('\0').next().unwrap_or_default().trim().to_string();
    (r == 0 && !s.is_empty()).then_some(s)
}

pub(crate) fn memory_bytes() -> Option<u64> {
    let mut kib = 0;
    // SAFETY : simple lecture.
    unsafe { GetPhysicallyInstalledSystemMemory(&mut kib) }.as_bool().then_some(kib * 1024)
}

unsafe extern "system" fn add_screen(monitor: *mut core::ffi::c_void, _dc: *mut core::ffi::c_void, _r: *mut [i32; 4], out: isize) -> windows_core::BOOL {
    // SAFETY : `out` est le vecteur de `screens`, sur la pile de l'appelant.
    let out = &mut *(out as *mut Vec<nativeui_platform::Screen>);
    let mut info = MonitorInfo { size: size_of::<MonitorInfo>() as u32, monitor: [0; 4], work: [0; 4], flags: 0, device: [0; 32] };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return true.into();
    }
    let (mut x, mut y) = (96, 96);
    let _ = GetDpiForMonitor(monitor, 0, &mut x, &mut y);
    let scale = x as f64 / 96.0;
    let dc = CreateDCW(PCWSTR::null(), PCWSTR(info.device.as_ptr()), PCWSTR::null(), std::ptr::null());
    // 0 et 1 : « fréquence par défaut du matériel ».
    let rate = if dc.is_null() { 0 } else { GetDeviceCaps(dc, 116) };
    if !dc.is_null() {
        let _ = DeleteDC(dc);
    }
    let [l, t, r, b] = info.monitor.map(|v| v as f64 / scale);
    out.push(nativeui_platform::Screen { bounds: nativeui_platform::Rect::new(l, t, r - l, b - t), scale, refresh_rate: (rate > 1).then_some(rate as f64) });
    true.into()
}

pub(crate) fn screens() -> Vec<nativeui_platform::Screen> {
    let mut out: Vec<nativeui_platform::Screen> = Vec::new();
    // SAFETY : la fonction rappelle avant de rendre la main.
    let _ = unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), add_screen, &raw mut out as isize) };
    out
}

pub(crate) fn locale() -> String {
    let mut buf = [0u16; 85];
    // SAFETY: tampon de LOCALE_NAME_MAX_LENGTH caractères.
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n > 1 {
        String::from_utf16_lossy(&buf[..n as usize - 1])
    } else {
        "en-US".into()
    }
}

// ── Notifications ───────────────────────────────────────────────────────

thread_local! {
    static AUMID: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Identité de l'app pour le centre de notifications (inscrite une fois).
fn aumid(display: &str) -> String {
    AUMID.with(|a| {
        if let Some(id) = &*a.borrow() {
            return id.clone();
        }
        let exe = std::env::current_exe().ok();
        let stem = exe
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "app".into());
        let id = format!("NativeUI.{stem}");
        let key = format!("Software\\Classes\\AppUserModelId\\{id}");
        let name = if display.is_empty() { stem.as_str() } else { display };
        reg_set_string(&key, "DisplayName", name);
        if let Some(icon) = exe.as_ref().and_then(|p| p.to_str()) {
            reg_set_string(&key, "IconUri", icon);
        }
        let w = wide(&id);
        // SAFETY: chaîne terminée par zéro.
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(w.as_ptr()));
        }
        *a.borrow_mut() = Some(id.clone());
        id
    })
}

pub(crate) fn notify(app_name: &str, title: &str, body: &str) -> Result<()> {
    let id = aumid(app_name);
    let xml = format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title),
        escape(body)
    );
    let doc: IXmlDocumentIO = activate::<XmlDocumentClass, IXmlDocumentIO>()?;
    doc.LoadXml(&xml)?;
    let factory: IToastNotificationFactory = statics::<ToastNotificationClass, _>()?;
    let toast = factory.CreateToastNotification(&doc.cast::<windows_core::IInspectable>()?)?;
    let manager: IToastNotificationManagerStatics = statics::<ToastNotificationManagerClass, _>()?;
    manager.CreateToastNotifierWithId(&id)?.Show(&toast)
}

// ── Dates (jour civil local ↔ DateTime WinRT) ───────────────────────────

const TICKS_PER_DAY: i64 = 864_000_000_000;

/// Jours depuis le 1er janvier 1601 (calendrier grégorien proleptique).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    // 719468 : du 0000-03-01 au 1970-01-01 ; 134774 : de 1601 à 1970.
    era * 146097 + doe - 719468 + 134774
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days - 134774 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}

/// Midi local du jour donné, en temps universel (unités de 100 ns).
pub(crate) fn date_to_ticks(y: i32, m: u32, d: u32) -> i64 {
    let local = (days_from_civil(y, m, d) * TICKS_PER_DAY + TICKS_PER_DAY / 2) as u64;
    let mut utc = local;
    // SAFETY: deux FILETIME (64 bits).
    unsafe {
        let _ = LocalFileTimeToFileTime(&local, &mut utc);
    }
    utc as i64
}

pub(crate) fn ticks_to_date(ticks: i64) -> (i32, u32, u32) {
    let utc = ticks.max(0) as u64;
    let mut local = utc;
    // SAFETY: deux FILETIME (64 bits).
    unsafe {
        let _ = FileTimeToLocalFileTime(&utc, &mut local);
    }
    civil_from_days(local as i64 / TICKS_PER_DAY)
}
