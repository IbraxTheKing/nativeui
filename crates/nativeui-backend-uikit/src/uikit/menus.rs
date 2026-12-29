//! Menus : boutons à menu, menus contextuels, menus demandés par le code.

use std::cell::RefCell;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSArray;
use objc2_ui_kit::*;

use nativeui_platform::{Menu, MenuEntry, MenuItem, UiEvent, WidgetId};

use super::style::{icon, ns};
use super::{emit, emit_now, with};

thread_local! {
    /// Menu contextuel en cours d'ouverture : un `Prop::PopupMenu` reçu
    /// pendant ce temps le remplit au lieu d'en ouvrir un second.
    static OPENING: RefCell<Option<(WidgetId, Option<Menu>)>> = const { RefCell::new(None) };
}

/// `true` si le menu a été pris par un menu contextuel en cours d'ouverture.
pub fn fill_opening(id: WidgetId, menu: &Menu) -> bool {
    OPENING.with_borrow_mut(|o| match o {
        Some((target, slot)) if *target == id => {
            *slot = Some(menu.clone());
            true
        }
        _ => false,
    })
}

/// Menu contextuel du widget : celui qu'il porte (`Prop::ContextMenu`), sinon
/// celui que l'application donne en réponse à l'événement.
pub fn context(
    mtm: MainThreadMarker,
    id: WidgetId,
    row: Option<usize>,
    at: CGPoint,
) -> Option<Retained<UIContextMenuConfiguration>> {
    let own = with(|b| b.context_menu(id)).flatten();
    let menu = own.or_else(|| {
        OPENING.set(Some((id, None)));
        emit_now(UiEvent::ContextMenuRequested {
            id,
            row,
            x: at.x as f32,
            y: at.y as f32,
        });
        OPENING.take().and_then(|(_, m)| m)
    })?;
    let native = native(mtm, id, &menu);
    let provider = RcBlock::new(move |_: NonNull<NSArray<UIMenuElement>>| {
        Retained::autorelease_return(native.clone())
    });
    // SAFETY : UIKit copie le bloc, appelé sur le thread principal.
    Some(unsafe {
        UIContextMenuConfiguration::configurationWithIdentifier_previewProvider_actionProvider(
            None,
            std::ptr::null_mut(),
            RcBlock::as_ptr(&provider),
            mtm,
        )
    })
}

/// `UIMenu` dont les entrées envoient `ActionTriggered` à `id`. Chaque groupe
/// entre deux séparateurs devient un sous-menu affiché à plat.
pub fn native(mtm: MainThreadMarker, id: WidgetId, menu: &Menu) -> Retained<UIMenu> {
    let groups: Vec<Retained<UIMenuElement>> = menu
        .entries
        .split(|e| matches!(e, MenuEntry::Separator))
        .filter(|g| !g.is_empty())
        .map(|g| {
            let items: Vec<Retained<UIMenuElement>> = g
                .iter()
                .filter_map(|e| match e {
                    MenuEntry::Item(i) => Some(Retained::into_super(action(mtm, id, i))),
                    MenuEntry::Submenu(m) => Some(Retained::into_super(native(mtm, id, m))),
                    MenuEntry::Separator => None,
                    other => {
                        nativeui_platform::report_unhandled(
                            nativeui_platform::Platform::IOS,
                            other,
                        );
                        None
                    }
                })
                .collect();
            let group = UIMenu::menuWithTitle_image_identifier_options_children(
                &ns(""),
                None,
                None,
                UIMenuOptions::DisplayInline,
                &NSArray::from_retained_slice(&items),
                mtm,
            );
            Retained::into_super(group)
        })
        .collect();
    UIMenu::menuWithTitle_children(
        &ns(&menu.title),
        &NSArray::from_retained_slice(&groups),
        mtm,
    )
}

fn action(mtm: MainThreadMarker, id: WidgetId, i: &MenuItem) -> Retained<UIAction> {
    let name = i.id.clone();
    let image = i.icon.and_then(|k| icon(k, 17.0));
    let a = plain(mtm, &i.title, image.as_deref(), move || {
        emit(UiEvent::ActionTriggered(id, name.clone()))
    });
    let mut attributes = UIMenuElementAttributes::empty();
    attributes.set(UIMenuElementAttributes::Disabled, !i.enabled);
    attributes.set(UIMenuElementAttributes::Destructive, i.destructive);
    a.setAttributes(attributes);
    if i.checked == Some(true) {
        a.setState(UIMenuElementState::On);
    }
    a
}

pub fn plain(
    mtm: MainThreadMarker,
    title: &str,
    image: Option<&UIImage>,
    f: impl Fn() + 'static,
) -> Retained<UIAction> {
    let block = RcBlock::new(move |_: NonNull<UIAction>| f());
    // SAFETY : UIKit copie le bloc.
    unsafe {
        UIAction::actionWithTitle_image_identifier_handler(
            &ns(title),
            image,
            None,
            RcBlock::as_ptr(&block),
            mtm,
        )
    }
}

/// Menu demandé par le code. UIKit n'ouvre un `UIMenu` que sous le doigt :
/// une feuille d'actions, ancrée au point donné sur iPad.
pub fn sheet(view: &UIView, id: WidgetId, menu: &Menu, x: f64, y: f64) {
    let mtm = view.mtm();
    let title = (!menu.title.is_empty()).then(|| ns(&menu.title));
    let alert = UIAlertController::alertControllerWithTitle_message_preferredStyle(
        title.as_deref(),
        None,
        UIAlertControllerStyle::ActionSheet,
        mtm,
    );
    let add = |title: &str, style: UIAlertActionStyle, enabled: bool, f: Box<dyn Fn()>| {
        let block = RcBlock::new(move |_: NonNull<UIAlertAction>| f());
        let a = UIAlertAction::actionWithTitle_style_handler(
            Some(&ns(title)),
            style,
            Some(&block),
            mtm,
        );
        a.setEnabled(enabled);
        alert.addAction(&a);
    };
    for e in &menu.entries {
        match e {
            MenuEntry::Item(i) => {
                let name = i.id.clone();
                let title = if i.checked == Some(true) {
                    format!("✓ {}", i.title)
                } else {
                    i.title.clone()
                };
                let style = if i.destructive {
                    UIAlertActionStyle::Destructive
                } else {
                    UIAlertActionStyle::Default
                };
                add(
                    &title,
                    style,
                    i.enabled,
                    Box::new(move || emit(UiEvent::ActionTriggered(id, name.clone()))),
                );
            }
            MenuEntry::Submenu(m) => {
                let (sub, view) = (
                    m.clone(),
                    objc2::rc::Weak::from_retained(&objc2::Message::retain(view)),
                );
                add(
                    &format!("{} …", m.title),
                    UIAlertActionStyle::Default,
                    true,
                    Box::new(move || {
                        if let Some(v) = view.load() {
                            sheet(&v, id, &sub, x, y);
                        }
                    }),
                );
            }
            MenuEntry::Separator => {}
            other => nativeui_platform::report_unhandled(nativeui_platform::Platform::IOS, other),
        }
    }
    add(
        &super::label("Annuler", "Cancel"),
        UIAlertActionStyle::Cancel,
        true,
        Box::new(|| {}),
    );
    if let Some(p) = alert.popoverPresentationController() {
        p.setSourceView(Some(view));
        let b = view.bounds();
        let at = if x < 0.0 {
            b
        } else {
            CGRect::new(
                CGPoint::new(b.origin.x + x, b.origin.y + y),
                CGSize::new(1.0, 1.0),
            )
        };
        p.setSourceRect(at);
    }
    with(|b| b.present_on_top(&alert));
}
