//! Services du système sous GNOME : menus contextuels (`GtkPopoverMenu`),
//! dialogues (`AdwAlertDialog`), sélecteurs de fichiers (`GtkFileDialog`,
//! qui passe par le portail XDG), corbeille (`g_file_trash`), « Afficher
//! dans Fichiers » (`GtkFileLauncher`) et icônes complémentaires.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};

use nativeui_platform::{
    ButtonRole, Dialog, DialogResponse, FileDialog, FileDialogMode, Menu, MenuEntry, UiEvent, WidgetId,
};

type Emit = Rc<dyn Fn(UiEvent)>;

// ── Icônes ──────────────────────────────────────────────────────────────

/// Icônes symboliques absentes d'Adwaita (types de fichiers, « tout
/// replier ») : dessinées au même gabarit 16 px et recolorées par GTK comme
/// les icônes du thème.
const ICONS: &[(&str, &str)] = &[
    (
        "nativeui-file-code-symbolic",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path fill="#2e3436" d="M3 0C1.9 0 1 .9 1 2v12c0 1.1.9 2 2 2h10c1.1 0 2-.9 2-2V5l-5-5zm0 1.5h6V5c0 .55.45 1 1 1h3.5v8c0 .28-.22.5-.5.5H3a.5.5 0 0 1-.5-.5V2c0-.28.22-.5.5-.5z"/><path fill="#2e3436" d="M6.3 7.6 4.3 9.8l2 2.2.9-.85-1.25-1.35L7.2 8.45zm3.4 0-.9.85 1.25 1.35L8.8 11.15l.9.85 2-2.2z"/></svg>"##,
    ),
    (
        "nativeui-file-config-symbolic",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path fill="#2e3436" d="M3 0C1.9 0 1 .9 1 2v12c0 1.1.9 2 2 2h10c1.1 0 2-.9 2-2V5l-5-5zm0 1.5h6V5c0 .55.45 1 1 1h3.5v8c0 .28-.22.5-.5.5H3a.5.5 0 0 1-.5-.5V2c0-.28.22-.5.5-.5z"/><path fill="#2e3436" d="M4.5 7.5h1.5V9H4.5zm2.5 0h4.5V9H7zm-2.5 3h1.5V12H4.5zm2.5 0h4.5V12H7z"/></svg>"##,
    ),
    (
        "nativeui-collapse-all-symbolic",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path fill="#2e3436" d="M2 1h10v1.5H3.5V11H2zm3 3h9v11H5zm1.5 1.5v8h6v-8zm1 3.25h4v1.5h-4z" fill-rule="evenodd"/></svg>"##,
    ),
];

/// Écrit les icônes dans le cache de l'utilisateur et les ajoute au thème.
pub(crate) fn install_icons(display: &gdk::Display) {
    let dir = glib::user_cache_dir().join("nativeui").join("icons");
    let actions = dir.join("hicolor").join("scalable").join("actions");
    if std::fs::create_dir_all(&actions).is_err() {
        return;
    }
    for (name, svg) in ICONS {
        let path = actions.join(format!("{name}.svg"));
        if std::fs::read_to_string(&path).ok().as_deref() != Some(*svg) {
            let _ = std::fs::write(&path, svg);
        }
    }
    gtk::IconTheme::for_display(display).add_search_path(&dir);
}

// ── Menus contextuels ───────────────────────────────────────────────────

/// Ouvre `menu` au point `(x, y)` de `widget` ; les entrées remontent en
/// `ActionTriggered(id, entrée)`.
pub(crate) fn popup_menu(widget: &gtk::Widget, id: WidgetId, emit: Emit, menu: &Menu, x: f32, y: f32) {
    let group = gio::SimpleActionGroup::new();
    let mut n = 0usize;
    let model = build_menu(menu, &group, id, &emit, &mut n);
    // Comme les menus contextuels de Fichiers : sous-menus imbriqués.
    let pop = gtk::PopoverMenu::from_model_full(&model, gtk::PopoverMenuFlags::NESTED);
    pop.insert_action_group("ctx", Some(&group));
    pop.set_parent(widget);
    pop.set_has_arrow(false);
    pop.set_halign(gtk::Align::Start);
    pop.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    pop.connect_closed(|p| {
        // L'action de l'entrée choisie est activée après la fermeture.
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    // Styles appliqués avant l'affichage : sinon GTK 4.14 calcule la
    // hauteur du menu trop tôt et la dernière entrée n'apparaît qu'en
    // faisant défiler.
    WidgetExt::realize(&pop);
    let p = pop.clone();
    glib::idle_add_local_once(move || p.popup());
}

fn build_menu(m: &Menu, group: &gio::SimpleActionGroup, id: WidgetId, emit: &Emit, n: &mut usize) -> gio::Menu {
    let menu = gio::Menu::new();
    let mut section = gio::Menu::new();
    for entry in &m.entries {
        match entry {
            MenuEntry::Separator => {
                if section.n_items() > 0 {
                    menu.append_section(None, &section);
                    section = gio::Menu::new();
                }
            }
            MenuEntry::Submenu(sub) => {
                section.append_submenu(Some(&sub.title), &build_menu(sub, group, id, emit, n));
            }
            MenuEntry::Item(item) => {
                let name = format!("a{n}");
                *n += 1;
                let action = gio::SimpleAction::new(&name, None);
                action.set_enabled(item.enabled);
                let (e, aid) = (emit.clone(), item.id.clone());
                action.connect_activate(move |_, _| e(UiEvent::ActionTriggered(id, aid.clone())));
                group.add_action(&action);
                let mi = gio::MenuItem::new(Some(&item.title), Some(&format!("ctx.{name}")));
                if let Some(sc) = item.shortcut {
                    mi.set_attribute_value("accel", Some(&sc.to_gtk().to_variant()));
                }
                section.append_item(&mi);
            }
        }
    }
    if section.n_items() > 0 {
        menu.append_section(None, &section);
    }
    menu
}

/// Clic droit, touche Menu et Maj+F10 sur une liste.
pub(crate) fn list_context(l: &gtk::ListBox, id: WidgetId, emit: Emit) {
    let click = gtk::GestureClick::new();
    click.set_button(gdk::BUTTON_SECONDARY);
    {
        let (e, l) = (emit.clone(), l.downgrade());
        click.connect_pressed(move |g, _, x, y| {
            let Some(l) = l.upgrade() else { return };
            g.set_state(gtk::EventSequenceState::Claimed);
            let row = l.row_at_y(y as i32).map(|r| r.index() as usize);
            e(UiEvent::ContextMenuRequested { id, row, x: x as f32, y: y as f32 });
        });
    }
    l.add_controller(click);

    let keys = gtk::ShortcutController::new();
    let e = emit;
    let action = gtk::CallbackAction::new(move |w, _| {
        let Some(l) = w.downcast_ref::<gtk::ListBox>() else { return glib::Propagation::Proceed };
        let row = l.selected_row().or_else(|| l.focus_child().and_then(|c| c.downcast::<gtk::ListBoxRow>().ok()));
        let (x, y) = row
            .as_ref()
            .and_then(|r| r.compute_bounds(l))
            .map(|b| (b.x() + 24.0, b.y() + b.height()))
            .unwrap_or((24.0, 24.0));
        e(UiEvent::ContextMenuRequested { id, row: row.map(|r| r.index() as usize), x, y });
        glib::Propagation::Stop
    });
    for trigger in ["Menu", "<Shift>F10"] {
        if let Some(t) = gtk::ShortcutTrigger::parse_string(trigger) {
            keys.add_shortcut(gtk::Shortcut::new(Some(t), Some(action.clone())));
        }
    }
    l.add_controller(keys);
}

// ── Dialogues ───────────────────────────────────────────────────────────

pub(crate) fn show_dialog(parent: Option<gtk::Widget>, d: Dialog, done: Box<dyn FnOnce(DialogResponse)>) {
    let dialog = adw::AlertDialog::new(Some(&d.title), (!d.message.is_empty()).then_some(d.message.as_str()));
    // Convention GNOME : Annuler à gauche, l'action recommandée à droite.
    let mut order: Vec<usize> = (0..d.buttons.len()).collect();
    order.reverse();
    let mut close = None;
    for i in order {
        let b = &d.buttons[i];
        let rid = format!("b{i}");
        dialog.add_response(&rid, &b.label);
        match b.role {
            ButtonRole::Default => {
                dialog.set_response_appearance(&rid, adw::ResponseAppearance::Suggested);
                dialog.set_default_response(Some(&rid));
            }
            ButtonRole::Destructive => dialog.set_response_appearance(&rid, adw::ResponseAppearance::Destructive),
            ButtonRole::Cancel => close = Some(rid.clone()),
            ButtonRole::Normal => {}
        }
    }
    dialog.set_close_response(close.as_deref().unwrap_or("close"));

    let entry = d.input.as_ref().map(|input| {
        let entry = gtk::Entry::new();
        entry.set_text(&input.text);
        entry.set_placeholder_text((!input.placeholder.is_empty()).then_some(input.placeholder.as_str()));
        entry.set_activates_default(true);
        let sel = input.selection;
        let done_once = Rc::new(Cell::new(false));
        entry.connect_map(move |e| {
            if done_once.replace(true) {
                return;
            }
            let e = e.clone();
            glib::idle_add_local_once(move || {
                e.grab_focus();
                match sel {
                    Some((a, b)) => e.select_region(a as i32, b as i32),
                    None => e.select_region(0, -1),
                }
            });
        });
        dialog.set_extra_child(Some(&entry));
        entry
    });

    let finish = move |r: &str| {
        let button = r.strip_prefix('b').and_then(|n| n.parse::<usize>().ok());
        let text = entry.map(|e| e.text().to_string()).unwrap_or_default();
        done(DialogResponse { button, text });
    };
    match parent {
        Some(p) => dialog.choose(&p, gio::Cancellable::NONE, move |r| finish(&r)),
        None => {
            let finish = std::cell::RefCell::new(Some(finish));
            dialog.connect_response(None, move |_, r| {
                if let Some(f) = finish.borrow_mut().take() {
                    f(r);
                }
            });
            dialog.present(None::<&gtk::Widget>);
        }
    }
}

pub(crate) fn show_file_dialog(parent: Option<gtk::Window>, d: FileDialog, done: Box<dyn FnOnce(Vec<PathBuf>)>) {
    let fd = gtk::FileDialog::new();
    fd.set_modal(true);
    if !d.title.is_empty() {
        fd.set_title(&d.title);
    }
    if let Some(dir) = &d.directory {
        fd.set_initial_folder(Some(&gio::File::for_path(dir)));
    }
    if let Some(name) = &d.file_name {
        fd.set_initial_name(Some(name));
    }
    if let Some(l) = &d.accept_label {
        fd.set_accept_label(Some(l));
    }
    let one = |r: Result<gio::File, glib::Error>| r.ok().and_then(|f| f.path()).into_iter().collect::<Vec<_>>();
    let p = parent.as_ref();
    match d.mode {
        FileDialogMode::OpenFile => fd.open(p, gio::Cancellable::NONE, move |r| done(one(r))),
        FileDialogMode::OpenFolder => fd.select_folder(p, gio::Cancellable::NONE, move |r| done(one(r))),
        FileDialogMode::Save => fd.save(p, gio::Cancellable::NONE, move |r| done(one(r))),
        FileDialogMode::OpenFiles => fd.open_multiple(p, gio::Cancellable::NONE, move |r| {
            let mut out = Vec::new();
            if let Ok(model) = r {
                for i in 0..model.n_items() {
                    if let Some(path) = model.item(i).and_downcast::<gio::File>().and_then(|f| f.path()) {
                        out.push(path);
                    }
                }
            }
            done(out)
        }),
    }
}

// ── Fichiers ────────────────────────────────────────────────────────────

pub(crate) fn move_to_trash(path: &Path) -> Result<(), String> {
    gio::File::for_path(path).trash(gio::Cancellable::NONE).map_err(|e| e.message().to_string())
}

pub(crate) fn reveal(parent: Option<gtk::Window>, path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{} n'existe pas", path.display()));
    }
    let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(path)));
    launcher.open_containing_folder(parent.as_ref(), gio::Cancellable::NONE, |_| {});
    Ok(())
}
