//! Menus contextuels posés sur n'importe quel widget (clic droit, appui
//! long) et menus de boutons : `GtkPopoverMenu` (voir `system::popup_menu`).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gdk;

use nativeui_platform::{Menu, WidgetId};

use crate::system::{popup_menu, Emit};

/// Installe un menu contextuel sur `w` ; le menu est relu à chaque ouverture.
pub(crate) fn install_context(
    w: &gtk::Widget,
    menu: Rc<RefCell<Option<Menu>>>,
    id: WidgetId,
    emit: Emit,
) {
    let click = gtk::GestureClick::new();
    click.set_button(gdk::BUTTON_SECONDARY);
    let (wc, m, e) = (w.clone(), menu.clone(), emit.clone());
    click.connect_pressed(move |g, _, x, y| {
        let Some(menu) = m.borrow().clone() else {
            return;
        };
        if menu.entries.is_empty() {
            return;
        }
        g.set_state(gtk::EventSequenceState::Claimed);
        popup_menu(&wc, id, e.clone(), &menu, x as f32, y as f32);
    });
    w.add_controller(click);
    let long = gtk::GestureLongPress::new();
    long.set_touch_only(true);
    let wc = w.clone();
    long.connect_pressed(move |_, x, y| {
        if let Some(menu) = menu.borrow().clone() {
            popup_menu(&wc, id, emit.clone(), &menu, x as f32, y as f32);
        }
    });
    w.add_controller(long);
}
