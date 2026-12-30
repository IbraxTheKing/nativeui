//! Menus.

use std::cell::RefCell;
use std::ffi::c_char;
use std::rc::Rc;

use nativeui::{MenuEntry, MenuItem, MenuModel, Shortcut};

use crate::registry::{self, get, register, Object};
use crate::status::{invalid, pointer, status, NuiStatus, Res};
use crate::text::{opt_text, text};
use crate::types::*;

/// Crée un menu vide. `title` sert dans une barre de menus ou pour un
/// sous-menu.
///
/// Un menu est un modèle : le donner à une fenêtre ou à un widget le copie. Le
/// modifier ensuite demande de le donner à nouveau.
#[no_mangle]
pub unsafe extern "C" fn nui_menu_create(title: *const c_char) -> *mut NuiMenu {
    pointer(|| {
        registry::ready()?;
        register(Object::Menu(Rc::new(RefCell::new(MenuModel::new(&text(title, "title")?)))))
    })
}

/// Ajoute une commande. Choisie, elle émet `NUI_EVENT_ACTION` sur la fenêtre ou
/// le widget qui porte le menu, avec `id` pour texte.
///
/// `icon_name` : nom d'une icône commune (« save »), ou NULL. `shortcut` :
/// « Primary+S », « F5 », ou NULL ; `Primary` est Ctrl, ou ⌘ sous macOS.
#[no_mangle]
pub unsafe extern "C" fn nui_menu_add_item(
    menu: *mut NuiMenu,
    id: *const c_char,
    title: *const c_char,
    icon_name: *const c_char,
    shortcut: *const c_char,
) -> NuiStatus {
    status(|| {
        let menu = get(menu)?;
        let mut item = MenuItem::new(&text(id, "id")?, &text(title, "title")?);
        item.icon = icon(icon_name)?;
        item.shortcut = parse_shortcut(shortcut)?;
        menu.borrow_mut().entries.push(MenuEntry::Item(item));
        Ok(())
    })
}

unsafe fn parse_shortcut(s: *const c_char) -> Res<Option<Shortcut>> {
    match opt_text(s, "shortcut")? {
        Some(s) if !s.is_empty() => match Shortcut::parse(&s) {
            Some(k) => Ok(Some(k)),
            None => invalid(format!("raccourci inconnu : {s:?}")),
        },
        _ => Ok(None),
    }
}

/// Ajoute un séparateur.
#[no_mangle]
pub unsafe extern "C" fn nui_menu_add_separator(menu: *mut NuiMenu) -> NuiStatus {
    status(|| {
        get(menu)?.borrow_mut().entries.push(MenuEntry::Separator);
        Ok(())
    })
}

/// Ajoute une copie de `submenu`.
#[no_mangle]
pub unsafe extern "C" fn nui_menu_add_submenu(menu: *mut NuiMenu, submenu: *mut NuiMenu) -> NuiStatus {
    status(|| {
        let (menu, sub) = (get(menu)?, get(submenu)?);
        let copy = sub.borrow().clone();
        menu.borrow_mut().entries.push(MenuEntry::Submenu(copy));
        Ok(())
    })
}

/// Active ou grise une commande, sous-menus compris.
#[no_mangle]
pub unsafe extern "C" fn nui_menu_set_enabled(menu: *mut NuiMenu, id: *const c_char, enabled: NuiBool) -> NuiStatus {
    change(menu, id, |i| i.enabled = enabled != 0)
}

/// Fait d'une commande une case, cochée ou non. Menus de widgets seulement.
#[no_mangle]
pub unsafe extern "C" fn nui_menu_set_checked(menu: *mut NuiMenu, id: *const c_char, checked: NuiBool) -> NuiStatus {
    change(menu, id, |i| i.checked = Some(checked != 0))
}

/// Signale une commande qui détruit des données. Menus de widgets seulement.
#[no_mangle]
pub unsafe extern "C" fn nui_menu_set_destructive(menu: *mut NuiMenu, id: *const c_char, destructive: NuiBool) -> NuiStatus {
    change(menu, id, |i| i.destructive = destructive != 0)
}

unsafe fn change(menu: *mut NuiMenu, id: *const c_char, f: impl Fn(&mut MenuItem)) -> NuiStatus {
    fn visit(m: &mut MenuModel, id: &str, f: &dyn Fn(&mut MenuItem)) -> bool {
        let mut found = false;
        for e in &mut m.entries {
            match e {
                MenuEntry::Item(i) if i.id == id => {
                    f(i);
                    found = true;
                }
                MenuEntry::Submenu(s) => found |= visit(s, id, f),
                _ => {}
            }
        }
        found
    }
    status(|| {
        let (menu, id) = (get(menu)?, text(id, "id")?);
        let found = visit(&mut menu.borrow_mut(), &id, &f);
        if found { Ok(()) } else { invalid(format!("aucune commande {id:?} dans ce menu")) }
    })
}
