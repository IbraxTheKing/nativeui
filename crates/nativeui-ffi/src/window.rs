//! Fenêtres, dialogues et bulles.

use std::ffi::c_char;

use nativeui::{Action, Dialog, MainWindow, Menu, MenuEntry, MenuModel, NavItem, Popover, Widget};

use crate::event::{Data, NUI_EVENT_ACTION};
use crate::registry::{self, adopt, get, register, replace_child, set_presented, Object};
use crate::status::{err, invalid, pointer, status, NuiStatus, Res, NUI_ERROR_INVALID_STATE, NUI_ERROR_UNSUPPORTED};
use crate::text::{give, opt_text, path, slice, text};
use crate::types::*;

/// Crée une fenêtre cachée. Elle appartient à l'application et disparaît quand
/// elle se ferme : son handle et ceux de son contenu ne valent alors plus rien.
#[no_mangle]
pub unsafe extern "C" fn nui_window_create(title: *const c_char) -> *mut NuiWindow {
    pointer(|| {
        registry::ready()?;
        let title = text(title, "title")?;
        let w = MainWindow::new();
        w.set_window_title(&title);
        crate::mobile::keep_clear(&w)?;
        register(Object::Window(w))
    })
}

/// Change le titre.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_title(window: *mut NuiWindow, title: *const c_char) -> NuiStatus {
    status(|| {
        get(window)?.set_window_title(&text(title, "title")?);
        Ok(())
    })
}

/// Change le sous-titre.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_subtitle(window: *mut NuiWindow, subtitle: *const c_char) -> NuiStatus {
    status(|| {
        get(window)?.set_subtitle(&text(subtitle, "subtitle")?);
        Ok(())
    })
}

/// Taille du contenu, en pixels logiques.
#[no_mangle]
pub unsafe extern "C" fn nui_window_resize(window: *mut NuiWindow, width: i32, height: i32) -> NuiStatus {
    status(|| {
        let w = get(window)?;
        if width <= 0 || height <= 0 {
            return invalid(format!("taille {width} × {height}"));
        }
        w.resize(width, height);
        Ok(())
    })
}

/// Taille en dessous de laquelle la fenêtre ne se réduit pas.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_minimum_size(window: *mut NuiWindow, width: i32, height: i32) -> NuiStatus {
    status(|| {
        get(window)?.set_minimum_window_size(width, height);
        Ok(())
    })
}

/// Place le contenu de la fenêtre, à la place du précédent. Une fenêtre a soit
/// un contenu, soit des pages.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_child(window: *mut NuiWindow, child: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (w, child) = (get(window)?, get(child)?);
        if w.current_page().is_some() {
            return err(NUI_ERROR_INVALID_STATE, "cette fenêtre a des pages");
        }
        replace_child(w.widget_id(), child, |c| w.set_central_widget(c))
    })
}

/// Ajoute une page à la navigation de la fenêtre (barre latérale). La première
/// s'affiche. Une page reste jusqu'à la fermeture de la fenêtre.
#[no_mangle]
pub unsafe extern "C" fn nui_window_add_page(
    window: *mut NuiWindow,
    id: *const c_char,
    title: *const c_char,
    icon_name: *const c_char,
    page: *mut NuiWidget,
) -> NuiStatus {
    status(|| {
        let (w, page) = (get(window)?, get(page)?);
        let mut item = NavItem::new(&text(id, "id")?, &text(title, "title")?, nativeui::StandardIcon::Page);
        item.icon = icon(icon_name)?;
        if w.current_page().is_none() && !registry::context()?.children(w.widget_id()).is_empty() {
            return err(NUI_ERROR_INVALID_STATE, "cette fenêtre a déjà un contenu");
        }
        adopt(w.widget_id(), page)?;
        w.add_page(item, &page);
        Ok(())
    })
}

/// Affiche une page.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_current_page(window: *mut NuiWindow, id: *const c_char) -> NuiStatus {
    status(|| {
        let (w, id) = (get(window)?, text(id, "id")?);
        w.set_current_page(&id);
        if w.current_page().as_deref() == Some(&*id) { Ok(()) } else { invalid(format!("aucune page {id:?}")) }
    })
}

/// Identifiant de la page affichée, vide s'il n'y en a pas. À libérer par
/// `nui_string_free`.
#[no_mangle]
pub unsafe extern "C" fn nui_window_current_page(window: *mut NuiWindow) -> *mut c_char {
    pointer(|| Ok(give(&get(window)?.current_page().unwrap_or_default())))
}

/// Pastille d'une page dans la navigation ; NULL l'enlève.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_page_badge(window: *mut NuiWindow, id: *const c_char, badge: *const c_char) -> NuiStatus {
    status(|| {
        get(window)?.set_page_badge(&text(id, "id")?, opt_text(badge, "badge")?.as_deref());
        Ok(())
    })
}

/// Montre ou replie la barre latérale.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_sidebar_visible(window: *mut NuiWindow, visible: NuiBool) -> NuiStatus {
    status(|| {
        get(window)?.set_sidebar_visible(visible != 0);
        Ok(())
    })
}

/// Commande qui prévient la fenêtre : `NUI_EVENT_ACTION`.
fn command(window: *mut NuiWindow, id: &str, title: &str) -> Res<Action> {
    let hub = registry::hub(window as usize)?;
    let action = Action::new(id, title);
    let id = id.to_owned();
    action.triggered().connect(move |_| hub.emit(NUI_EVENT_ACTION, Data::text(&id)));
    Ok(action)
}

/// Ajoute un bouton à la barre de la fenêtre, placé selon le système.
/// `secondary` : commande annexe, à l'écart de la principale.
#[no_mangle]
pub unsafe extern "C" fn nui_window_add_action(
    window: *mut NuiWindow,
    id: *const c_char,
    title: *const c_char,
    icon_name: *const c_char,
    secondary: NuiBool,
) -> NuiStatus {
    status(|| {
        let w = get(window)?;
        let mut a = command(window, &text(id, "id")?, &text(title, "title")?)?;
        if let Some(i) = icon(icon_name)? {
            a = a.with_icon(i);
        }
        if secondary != 0 {
            a = a.secondary();
        }
        w.add_action(&a);
        Ok(())
    })
}

/// Active ou grise une commande de la barre et des menus de la fenêtre.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_action_enabled(window: *mut NuiWindow, id: *const c_char, enabled: NuiBool) -> NuiStatus {
    status(|| {
        get(window)?.set_action_enabled(&text(id, "id")?, enabled != 0);
        Ok(())
    })
}

/// Menus de l'application, placés selon le système ; leurs raccourcis sont
/// actifs dans toute la fenêtre. Les menus sont copiés.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_menu_bar(window: *mut NuiWindow, menus: *const *mut NuiMenu, count: usize) -> NuiStatus {
    fn convert(window: *mut NuiWindow, m: &MenuModel, disabled: &mut Vec<String>) -> Res<Menu> {
        let mut out = Menu::new(&m.title);
        for e in &m.entries {
            out = match e {
                MenuEntry::Separator => out.separator(),
                MenuEntry::Submenu(s) => out.submenu(convert(window, s, disabled)?),
                MenuEntry::Item(i) => {
                    if i.checked.is_some() || i.destructive {
                        return err(NUI_ERROR_UNSUPPORTED, format!("commande {:?} : case ou suppression, dans une barre de menus", i.id));
                    }
                    let mut a = command(window, &i.id, &i.title)?;
                    if let Some(icon) = i.icon {
                        a = a.with_icon(icon);
                    }
                    if let Some(s) = i.shortcut {
                        a = a.with_shortcut(&shortcut_text(&s));
                    }
                    if !i.enabled {
                        disabled.push(i.id.clone());
                    }
                    out.action(&a)
                }
                _ => return err(NUI_ERROR_UNSUPPORTED, "élément de menu"),
            };
        }
        Ok(out)
    }
    status(|| {
        let w = get(window)?;
        let mut disabled = Vec::new();
        let mut bar = Vec::new();
        for m in slice(menus, count, "menus")? {
            let model = get(*m)?.borrow().clone();
            bar.push(convert(window, &model, &mut disabled)?);
        }
        w.set_menu_bar(&bar);
        for id in disabled {
            w.set_action_enabled(&id, false);
        }
        Ok(())
    })
}

/// Un raccourci sous la forme que relit `Shortcut::parse`.
fn shortcut_text(s: &nativeui::Shortcut) -> String {
    use nativeui::Key;
    let key = match s.key {
        Key::Char(c) => c.to_string(),
        Key::F(n) => format!("F{n}"),
        k => format!("{k:?}"),
    };
    format!("{}{}{}{key}", if s.primary { "Primary+" } else { "" }, if s.shift { "Shift+" } else { "" }, if s.alt { "Alt+" } else { "" })
}

/// Montre le champ de recherche de la fenêtre, avec ce texte d'invite ; NULL
/// le retire.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_search(window: *mut NuiWindow, placeholder: *const c_char) -> NuiStatus {
    status(|| {
        let w = get(window)?;
        match opt_text(placeholder, "placeholder")? {
            Some(p) => w.enable_search(&p),
            None => w.disable_search(),
        }
        Ok(())
    })
}

/// Accepte les fichiers déposés : `NUI_EVENT_FILES_DROPPED`.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_accept_files(window: *mut NuiWindow, accept: NuiBool) -> NuiStatus {
    status(|| {
        get(window)?.set_accept_file_drops(accept != 0);
        Ok(())
    })
}

/// Message bref en bas de la fenêtre.
#[no_mangle]
pub unsafe extern "C" fn nui_window_toast(window: *mut NuiWindow, message: *const c_char, message_tone: NuiTone) -> NuiStatus {
    status(|| {
        get(window)?.toast(&text(message, "message")?, tone(message_tone)?);
        Ok(())
    })
}

/// Avec 1, fermer la fenêtre n'émet que `NUI_EVENT_CLOSE_REQUESTED` : au
/// programme de la fermer, après avoir proposé d'enregistrer.
#[no_mangle]
pub unsafe extern "C" fn nui_window_set_confirm_close(window: *mut NuiWindow, confirm: NuiBool) -> NuiStatus {
    status(|| {
        get(window)?.set_confirm_close(confirm != 0);
        Ok(())
    })
}

/// Affiche la fenêtre.
#[no_mangle]
pub unsafe extern "C" fn nui_window_show(window: *mut NuiWindow) -> NuiStatus {
    status(|| {
        let w = get(window)?;
        set_presented(w.widget_id(), true)?;
        w.show();
        Ok(())
    })
}

/// Ferme et détruit la fenêtre, avec son contenu.
#[no_mangle]
pub unsafe extern "C" fn nui_window_close(window: *mut NuiWindow) -> NuiStatus {
    status(|| {
        get(window)?.close();
        Ok(())
    })
}

/// Enregistre l'image de la fenêtre affichée.
#[no_mangle]
pub unsafe extern "C" fn nui_window_save_png(window: *mut NuiWindow, file: *const c_char) -> NuiStatus {
    status(|| Ok(get(window)?.grab(path(file, "file")?)?))
}

// ── Dialogues ───────────────────────────────────────────────────────────

/// Crée un dialogue caché, attaché à la fenêtre de `owner`. Pour un simple
/// message, voir `nui_show_message`.
#[no_mangle]
pub unsafe extern "C" fn nui_dialog_create(owner: *mut NuiWidget, title: *const c_char) -> *mut NuiDialog {
    pointer(|| {
        let (owner, title) = (get(owner)?, text(title, "title")?);
        let d = Dialog::new(&owner, &title);
        let id = d.widget_id();
        d.rejected().connect(move |_| registry::hidden(id));
        register(Object::Dialog(d))
    })
}

/// Place le contenu, à la place du précédent.
#[no_mangle]
pub unsafe extern "C" fn nui_dialog_set_child(dialog: *mut NuiDialog, child: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (d, child) = (get(dialog)?, get(child)?);
        replace_child(d.widget_id(), child, |c| d.set_content(c))
    })
}

/// Ajoute un bouton. Choisi, il émet `NUI_EVENT_ACTION` avec `id` ; le dialogue
/// reste ouvert jusqu'à `nui_dialog_close`.
#[no_mangle]
pub unsafe extern "C" fn nui_dialog_add_button(dialog: *mut NuiDialog, id: *const c_char, title: *const c_char, role: NuiButtonRole) -> NuiStatus {
    status(|| {
        get(dialog)?.add_button(&text(id, "id")?, &text(title, "title")?, button_role(role)?);
        Ok(())
    })
}

/// Active ou grise un bouton.
#[no_mangle]
pub unsafe extern "C" fn nui_dialog_set_button_enabled(dialog: *mut NuiDialog, id: *const c_char, enabled: NuiBool) -> NuiStatus {
    status(|| {
        get(dialog)?.set_button_enabled(&text(id, "id")?, enabled != 0);
        Ok(())
    })
}

/// Affiche le dialogue. L'utilisateur peut le refermer : `NUI_EVENT_CLOSED`. Il
/// est alors masqué, et peut être affiché de nouveau.
#[no_mangle]
pub unsafe extern "C" fn nui_dialog_show(dialog: *mut NuiDialog) -> NuiStatus {
    status(|| {
        let d = get(dialog)?;
        set_presented(d.widget_id(), true)?;
        d.show();
        Ok(())
    })
}

/// Ferme et détruit le dialogue.
#[no_mangle]
pub unsafe extern "C" fn nui_dialog_close(dialog: *mut NuiDialog) -> NuiStatus {
    status(|| {
        get(dialog)?.close();
        Ok(())
    })
}

// ── Bulles ──────────────────────────────────────────────────────────────

/// Crée une bulle cachée, attachée à `anchor`.
#[no_mangle]
pub unsafe extern "C" fn nui_popover_create(anchor: *mut NuiWidget) -> *mut NuiPopover {
    pointer(|| {
        let p = Popover::new(&get(anchor)?);
        let id = p.widget_id();
        p.closed().connect(move |_| registry::hidden(id));
        register(Object::Popover(p))
    })
}

/// Place le contenu, à la place du précédent.
#[no_mangle]
pub unsafe extern "C" fn nui_popover_set_child(popover: *mut NuiPopover, child: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (p, child) = (get(popover)?, get(child)?);
        replace_child(p.widget_id(), child, |c| p.set_content(c))
    })
}

/// Affiche la bulle.
#[no_mangle]
pub unsafe extern "C" fn nui_popover_show(popover: *mut NuiPopover) -> NuiStatus {
    status(|| {
        let p = get(popover)?;
        set_presented(p.widget_id(), true)?;
        p.show();
        Ok(())
    })
}

/// Masque la bulle, qui peut resservir.
#[no_mangle]
pub unsafe extern "C" fn nui_popover_hide(popover: *mut NuiPopover) -> NuiStatus {
    status(|| {
        let p = get(popover)?;
        p.hide();
        set_presented(p.widget_id(), false)?;
        registry::sweep(p.widget_id())
    })
}
