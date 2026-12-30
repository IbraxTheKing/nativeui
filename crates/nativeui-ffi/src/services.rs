//! Services du système. Une réponse vient toujours plus tard, par un rappel.

use std::ffi::{c_char, c_void};

use nativeui::system::{self, DialogButton, DialogInput, FileDialog};
use nativeui::{clipboard, FileFilter, Widget};

use crate::event::{Callback, Data, NuiCallback, NuiDestroy, NUI_EVENT_CLIPBOARD_TEXT, NUI_EVENT_FILES_CHOSEN, NUI_EVENT_RESPONSE};
use crate::registry::{self, get, opt, AnyWidget};
use crate::status::{invalid, status, NuiStatus, Res};
use crate::text::{opt_path, opt_text, path, slice, text, texts};
use crate::types::*;

fn parent(w: &Option<AnyWidget>) -> Option<&dyn Widget> {
    w.as_ref().map(|w| w as &dyn Widget)
}

fn show(owner: *mut NuiWidget, dialog: system::Dialog, cb: Callback) -> Res<()> {
    let owner = opt(owner)?;
    let pending = registry::wait(cb.check()?)?;
    system::show_dialog(parent(&owner), dialog, move |r| {
        pending.answer(NUI_EVENT_RESPONSE, Data { text: Some(r.text), ..Data::index(r.button) });
    })?;
    Ok(())
}

/// Affiche un message du système. `callback` reçoit `NUI_EVENT_RESPONSE`.
///
/// `owner` : la fenêtre concernée, ou NULL. De un à trois boutons, du plus
/// recommandé au moins recommandé, celui qui renonce en dernier ; `roles` a
/// autant d'éléments que `labels`. Le système les range à sa façon.
#[no_mangle]
pub unsafe extern "C" fn nui_show_message(
    owner: *mut NuiWidget,
    kind: NuiDialogKind,
    title: *const c_char,
    message: *const c_char,
    labels: *const *const c_char,
    roles: *const NuiButtonRole,
    button_count: usize,
    callback: NuiCallback,
    user_data: *mut c_void,
    destroy: NuiDestroy,
) -> NuiStatus {
    let cb = Callback::new(callback, user_data, destroy);
    status(|| {
        registry::ready()?;
        if !(1..=3).contains(&button_count) {
            return invalid(format!("{button_count} boutons : il en faut de un à trois"));
        }
        let labels = texts(labels, button_count, "labels")?;
        let roles = slice(roles, button_count, "roles")?;
        let mut buttons = Vec::new();
        for (label, role) in labels.into_iter().zip(roles) {
            buttons.push(DialogButton { label, role: button_role(*role)? });
        }
        let dialog = system::Dialog {
            kind: dialog_kind(kind)?,
            title: text(title, "title")?,
            message: opt_text(message, "message")?.unwrap_or_default(),
            buttons,
            input: None,
        };
        show(owner, dialog, cb)
    })
}

/// Demande un texte. `callback` reçoit `NUI_EVENT_RESPONSE` : `index` vaut 0 si
/// l'utilisateur valide, et `text` est sa réponse.
#[no_mangle]
pub unsafe extern "C" fn nui_show_text_prompt(
    owner: *mut NuiWidget,
    title: *const c_char,
    message: *const c_char,
    initial_text: *const c_char,
    accept_label: *const c_char,
    cancel_label: *const c_char,
    callback: NuiCallback,
    user_data: *mut c_void,
    destroy: NuiDestroy,
) -> NuiStatus {
    let cb = Callback::new(callback, user_data, destroy);
    status(|| {
        registry::ready()?;
        let dialog = system::Dialog {
            kind: nativeui_platform::DialogKind::Question,
            title: text(title, "title")?,
            message: opt_text(message, "message")?.unwrap_or_default(),
            buttons: vec![
                DialogButton { label: text(accept_label, "accept_label")?, role: nativeui::ButtonRole::Default },
                DialogButton { label: text(cancel_label, "cancel_label")?, role: nativeui::ButtonRole::Cancel },
            ],
            input: Some(DialogInput { text: opt_text(initial_text, "initial_text")?.unwrap_or_default(), ..Default::default() }),
        };
        show(owner, dialog, cb)
    })
}

/// Ouvre le sélecteur de fichiers du système. `callback` reçoit
/// `NUI_EVENT_FILES_CHOSEN`.
///
/// `directory` : dossier de départ, ou NULL. `file_name` : nom proposé pour
/// enregistrer, ou NULL. Sans filtre, tous les fichiers sont proposés.
#[no_mangle]
pub unsafe extern "C" fn nui_show_file_dialog(
    owner: *mut NuiWidget,
    mode: NuiFileDialogMode,
    title: *const c_char,
    directory: *const c_char,
    file_name: *const c_char,
    filters: *const NuiFileFilter,
    filter_count: usize,
    callback: NuiCallback,
    user_data: *mut c_void,
    destroy: NuiDestroy,
) -> NuiStatus {
    let cb = Callback::new(callback, user_data, destroy);
    status(|| {
        registry::ready()?;
        let mut all = Vec::new();
        for f in slice(filters, filter_count, "filters")? {
            let extensions = text(f.extensions, "extensions")?;
            let extensions: Vec<&str> = extensions.split(';').map(str::trim).filter(|e| !e.is_empty()).collect();
            all.push(FileFilter::new(&text(f.name, "name")?, &extensions));
        }
        let dialog = FileDialog {
            mode: file_mode(mode)?,
            title: opt_text(title, "title")?.unwrap_or_default(),
            directory: opt_path(directory, "directory")?,
            file_name: opt_text(file_name, "file_name")?,
            accept_label: None,
            filters: all,
        };
        let owner = opt(owner)?;
        let pending = registry::wait(cb.check()?)?;
        system::show_file_dialog(parent(&owner), dialog, move |p| pending.answer(NUI_EVENT_FILES_CHOSEN, Data::paths(p)))?;
        Ok(())
    })
}

/// Copie un texte dans le presse-papiers.
#[no_mangle]
pub unsafe extern "C" fn nui_application_set_clipboard_text(app: *mut NuiApplication, content: *const c_char) -> NuiStatus {
    status(|| Ok(get(app)?.set_clipboard_text(&text(content, "content")?)?))
}

/// Lit le texte du presse-papiers. `callback` reçoit
/// `NUI_EVENT_CLIPBOARD_TEXT`.
#[no_mangle]
pub unsafe extern "C" fn nui_application_request_clipboard_text(
    app: *mut NuiApplication,
    callback: NuiCallback,
    user_data: *mut c_void,
    destroy: NuiDestroy,
) -> NuiStatus {
    let cb = Callback::new(callback, user_data, destroy);
    status(|| {
        let app = get(app).and(registry::context())?;
        let pending = registry::wait(cb.check()?)?;
        clipboard::request_text(move |t| {
            // Certains systèmes répondent tout de suite ; un rappel, jamais.
            let mut answer = Some((pending, t));
            app.start_timer(
                0,
                Box::new(move || {
                    if let Some((p, t)) = answer.take() {
                        p.answer(NUI_EVENT_CLIPBOARD_TEXT, Data { text: t, ..Data::default() });
                    }
                    false
                }),
            );
        })?;
        Ok(())
    })
}

/// Ouvre une adresse dans l'application prévue par le système.
#[no_mangle]
pub unsafe extern "C" fn nui_application_open_uri(app: *mut NuiApplication, uri: *const c_char) -> NuiStatus {
    status(|| Ok(get(app)?.open_url(&text(uri, "uri")?)?))
}

/// Envoie une notification.
#[no_mangle]
pub unsafe extern "C" fn nui_application_notify(app: *mut NuiApplication, title: *const c_char, body: *const c_char) -> NuiStatus {
    status(|| Ok(get(app)?.notify(&text(title, "title")?, &opt_text(body, "body")?.unwrap_or_default())?))
}

/// Met un fichier ou un dossier à la corbeille.
#[no_mangle]
pub unsafe extern "C" fn nui_application_move_to_trash(app: *mut NuiApplication, file: *const c_char) -> NuiStatus {
    status(|| {
        get(app)?;
        Ok(system::move_to_trash(&path(file, "file")?)?)
    })
}

/// Montre un fichier dans le gestionnaire de fichiers.
#[no_mangle]
pub unsafe extern "C" fn nui_application_reveal_file(app: *mut NuiApplication, file: *const c_char) -> NuiStatus {
    status(|| {
        get(app)?;
        Ok(system::reveal_in_file_manager(&path(file, "file")?)?)
    })
}
