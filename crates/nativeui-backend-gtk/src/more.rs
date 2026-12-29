//! Widgets ajoutés sous GNOME : curseur, champ numérique, case à cocher,
//! date, `GtkExpander`, `GtkFlowBox`, `GtkOverlay`, bandeau, `GtkSpinner`,
//! `AdwDialog` et `GtkPopover`.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use nativeui_platform::{ButtonRole, ContentButton, Tone, UiEvent, WidgetId, WidgetKind};

use crate::tree::{self, TreeState};

pub(crate) type Emit = Rc<dyn Fn(UiEvent)>;

pub(crate) struct DialogParts {
    pub dialog: adw::Dialog,
    pub header: adw::HeaderBar,
    pub holder: gtk::Box,
    pub buttons: std::cell::RefCell<Vec<gtk::Button>>,
    pub closing: Rc<Cell<bool>>,
}

pub(crate) struct InfoBarParts {
    pub icon: gtk::Image,
    pub title: gtk::Label,
    pub text: gtk::Label,
    pub action: gtk::Button,
    pub action_id: Rc<std::cell::RefCell<String>>,
    pub close: gtk::Button,
}

pub(crate) enum Extra {
    None,
    Tree(Rc<TreeState>),
    Dialog(Rc<DialogParts>),
    Popover {
        popover: gtk::Popover,
        closing: Rc<Cell<bool>>,
    },
    Expander {
        expander: gtk::Expander,
        title: gtk::Label,
        subtitle: gtk::Label,
    },
    InfoBar(InfoBarParts),
    Date {
        button: gtk::MenuButton,
        calendar: gtk::Calendar,
    },
    Flow {
        item_width: Cell<i32>,
    },
    Overlay {
        has_base: Cell<bool>,
    },
}

/// Crée les nouveaux types de widgets ; `None` pour les autres.
pub(crate) fn create(
    kind: WidgetKind,
    id: WidgetId,
    emit: Emit,
    suppress: Rc<Cell<bool>>,
) -> Option<(gtk::Widget, Extra)> {
    Some(match kind {
        WidgetKind::Tree => {
            let s = tree::create(id, emit);
            (s.list.clone().upcast(), Extra::Tree(s))
        }
        WidgetKind::Slider => {
            let s = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
            s.set_draw_value(false);
            s.set_hexpand(true);
            let (e, sup) = (emit, suppress);
            s.connect_value_changed(move |w| {
                if !sup.get() {
                    e(UiEvent::ValueChanged(id, w.value()))
                }
            });
            (s.upcast(), Extra::None)
        }
        WidgetKind::NumberField => {
            let s = gtk::SpinButton::with_range(0.0, 100.0, 1.0);
            s.set_valign(gtk::Align::Center);
            let (e, sup) = (emit, suppress);
            s.connect_value_changed(move |w| {
                if !sup.get() {
                    e(UiEvent::ValueChanged(id, w.value()))
                }
            });
            (s.upcast(), Extra::None)
        }
        WidgetKind::CheckBox => {
            let c = gtk::CheckButton::new();
            let (e, sup) = (emit, suppress);
            c.connect_toggled(move |w| {
                if !sup.get() {
                    e(UiEvent::Toggled(id, w.is_active()))
                }
            });
            (c.upcast(), Extra::None)
        }
        WidgetKind::DatePicker => {
            let calendar = gtk::Calendar::new();
            let pop = gtk::Popover::new();
            pop.set_child(Some(&calendar));
            let button = gtk::MenuButton::new();
            button.set_label("—");
            button.set_popover(Some(&pop));
            button.set_always_show_arrow(true);
            let (e, sup, b, p) = (emit, suppress, button.clone(), pop.clone());
            calendar.connect_day_selected(move |c| {
                if sup.get() {
                    return;
                }
                let d = c.date();
                b.set_label(&d.format("%x").map(|s| s.to_string()).unwrap_or_default());
                p.popdown();
                e(UiEvent::DateChanged(
                    id,
                    Some((d.year(), d.month() as u32, d.day_of_month() as u32)),
                ));
            });
            (button.clone().upcast(), Extra::Date { button, calendar })
        }
        WidgetKind::Expander => {
            let title = gtk::Label::new(None);
            title.add_css_class("heading");
            title.set_xalign(0.0);
            let subtitle = gtk::Label::new(None);
            subtitle.add_css_class("dim-label");
            subtitle.add_css_class("numeric");
            subtitle.set_visible(false);
            let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            head.append(&title);
            head.append(&subtitle);
            let x = gtk::Expander::new(None);
            x.set_label_widget(Some(&head));
            x.set_expanded(true);
            x.add_css_class("nui-section");
            let (e, sup) = (emit, suppress);
            x.connect_expanded_notify(move |w| {
                if !sup.get() {
                    e(UiEvent::Toggled(id, w.is_expanded()))
                }
            });
            (
                x.clone().upcast(),
                Extra::Expander {
                    expander: x,
                    title,
                    subtitle,
                },
            )
        }
        WidgetKind::Flow => {
            let f = gtk::FlowBox::new();
            f.set_selection_mode(gtk::SelectionMode::None);
            f.set_homogeneous(true);
            f.set_max_children_per_line(24);
            f.set_min_children_per_line(1);
            f.set_valign(gtk::Align::Start);
            let e = emit;
            f.connect_notify_local(Some("width-request"), move |_, _| {});
            let _ = e;
            (
                f.upcast(),
                Extra::Flow {
                    item_width: Cell::new(-1),
                },
            )
        }
        WidgetKind::Overlay => (
            gtk::Overlay::new().upcast(),
            Extra::Overlay {
                has_base: Cell::new(false),
            },
        ),
        WidgetKind::Spinner => {
            let s = gtk::Spinner::new();
            s.start();
            (s.upcast(), Extra::None)
        }
        WidgetKind::InfoBar => {
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            b.add_css_class("nui-infobar");
            let icon = gtk::Image::from_icon_name("dialog-information-symbolic");
            icon.set_valign(gtk::Align::Start);
            let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
            texts.set_hexpand(true);
            let title = gtk::Label::new(None);
            title.add_css_class("heading");
            title.set_xalign(0.0);
            title.set_wrap(true);
            let text = gtk::Label::new(None);
            text.set_xalign(0.0);
            text.set_wrap(true);
            texts.append(&title);
            texts.append(&text);
            let action = gtk::Button::new();
            action.set_valign(gtk::Align::Center);
            action.set_visible(false);
            let action_id = Rc::new(std::cell::RefCell::new(String::new()));
            let (e, aid) = (emit.clone(), action_id.clone());
            action.connect_clicked(move |_| e(UiEvent::DialogResponse(id, aid.borrow().clone())));
            let close = gtk::Button::from_icon_name("window-close-symbolic");
            close.add_css_class("flat");
            close.add_css_class("circular");
            close.set_valign(gtk::Align::Start);
            close.set_visible(false);
            let (e, bb) = (emit, b.clone());
            close.connect_clicked(move |_| {
                bb.set_visible(false);
                e(UiEvent::CloseRequested(id))
            });
            b.append(&icon);
            b.append(&texts);
            b.append(&action);
            b.append(&close);
            (
                b.upcast(),
                Extra::InfoBar(InfoBarParts {
                    icon,
                    title,
                    text,
                    action,
                    action_id,
                    close,
                }),
            )
        }
        WidgetKind::Dialog => {
            let dialog = adw::Dialog::new();
            dialog.set_content_width(480);
            let header = adw::HeaderBar::new();
            let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let scroll = gtk::ScrolledWindow::new();
            scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
            scroll.set_propagate_natural_height(true);
            let clamp = adw::Clamp::new();
            clamp.set_maximum_size(720);
            holder.set_margin_top(12);
            holder.set_margin_bottom(24);
            holder.set_margin_start(24);
            holder.set_margin_end(24);
            clamp.set_child(Some(&holder));
            scroll.set_child(Some(&clamp));
            let tv = adw::ToolbarView::new();
            tv.add_top_bar(&header);
            tv.set_content(Some(&scroll));
            dialog.set_child(Some(&tv));
            let closing = Rc::new(Cell::new(false));
            let (e, c) = (emit, closing.clone());
            dialog.connect_closed(move |_| {
                if !c.get() {
                    e(UiEvent::CloseRequested(id))
                }
                c.set(false);
            });
            let parts = Rc::new(DialogParts {
                dialog: dialog.clone(),
                header,
                holder,
                buttons: std::cell::RefCell::new(Vec::new()),
                closing,
            });
            (dialog.upcast(), Extra::Dialog(parts))
        }
        WidgetKind::Popover => {
            let p = gtk::Popover::new();
            let closing = Rc::new(Cell::new(false));
            let (e, c) = (emit, closing.clone());
            p.connect_closed(move |_| {
                if !c.get() {
                    e(UiEvent::CloseRequested(id))
                }
                c.set(false);
            });
            (
                p.clone().upcast(),
                Extra::Popover {
                    popover: p,
                    closing,
                },
            )
        }
        _ => return None,
    })
}

pub(crate) fn set_dialog_buttons(
    parts: &DialogParts,
    id: WidgetId,
    buttons: &[ContentButton],
    emit: Emit,
) {
    for b in parts.buttons.borrow_mut().drain(..) {
        parts.header.remove(&b);
    }
    let has_cancel = buttons.iter().any(|b| b.role == ButtonRole::Cancel);
    // Convention GNOME : « Annuler » au début de la header bar, l'action à la fin.
    parts.header.set_show_start_title_buttons(!has_cancel);
    parts.header.set_show_end_title_buttons(!has_cancel);
    let mut ends = Vec::new();
    for def in buttons {
        let b = gtk::Button::with_label(&def.label);
        b.set_sensitive(def.enabled);
        match def.role {
            ButtonRole::Default => b.add_css_class("suggested-action"),
            ButtonRole::Destructive => b.add_css_class("destructive-action"),
            _ => {}
        }
        let (e, bid) = (emit.clone(), def.id.clone());
        b.connect_clicked(move |_| e(UiEvent::DialogResponse(id, bid.clone())));
        if def.role == ButtonRole::Cancel {
            parts.header.pack_start(&b);
        } else {
            ends.push(b.clone());
        }
        if def.role == ButtonRole::Default {
            parts.dialog.set_default_widget(Some(&b));
        }
        parts.buttons.borrow_mut().push(b);
    }
    // pack_end empile de droite à gauche : le principal tout à droite.
    for b in ends.iter().rev() {
        parts.header.pack_end(b);
    }
}

pub(crate) fn tone_icon(t: Tone) -> &'static str {
    match t {
        Tone::Success => "emblem-ok-symbolic",
        Tone::Warning => "dialog-warning-symbolic",
        Tone::Error => "dialog-error-symbolic",
        _ => "dialog-information-symbolic",
    }
}

pub(crate) fn tone_class(t: Tone) -> &'static str {
    match t {
        Tone::Neutral => "nui-tone-neutral",
        Tone::Accent => "nui-tone-accent",
        Tone::Success => "nui-tone-success",
        Tone::Warning => "nui-tone-warning",
        Tone::Error => "nui-tone-error",
        Tone::Dim => "nui-tone-dim",
        _ => "nui-tone-neutral",
    }
}

/// Exécute `f` après le traitement en cours (pas de ré-entrance GTK).
pub(crate) fn later(f: impl FnOnce() + 'static) {
    glib::idle_add_local_once(f);
}
