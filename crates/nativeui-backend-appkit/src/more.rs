//! Widgets ajoutés sous AppKit, avec les contrôles du système :
//!
//! | Widget       | Contrôle AppKit                                         |
//! |--------------|---------------------------------------------------------|
//! | `Slider`     | `NSSlider` continu                                      |
//! | `NumberField`| `NSTextField` + `NSStepper`                             |
//! | `CheckBox`   | `NSButton` case à cocher                                |
//! | `DatePicker` | `NSDatePicker` (champ + flèches, jour/mois/année)       |
//! | `Expander`   | triangle de divulgation + titre, contenu repliable      |
//! | `Tree`       | `NSTableView` en retrait (chevrons ▸ ▾, glisser-déposer)|
//! | `Flow`       | `NSStackView` de lignes refaites selon la largeur       |
//! | `Overlay`    | `NSView` aux enfants superposés                         |
//! | `InfoBar`    | `NSBox` teintée : symbole, texte, action, fermeture     |
//! | `Spinner`    | `NSProgressIndicator` tournant                          |
//! | `Dialog`     | feuille (`beginSheet`) à contenu libre                  |
//! | `Popover`    | `NSPopover` transitoire                                 |
//!
//! Plus les menus natifs (contextuels, boutons à menu), les messages
//! éphémères de fenêtre et les services (apparence, liens, notifications).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{sel, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::*;
use objc2_foundation::{
    NSDate, NSNotification, NSNotificationCenter, NSPoint, NSRect, NSRectEdge, NSSize, NSTimeZone,
};

use nativeui_platform::{
    Align, ButtonRole, ContentButton, Menu, MenuEntry, Orientation, Prop, Tone, TreeItem, UiEvent,
    WidgetId, WidgetKind,
};

use crate::classes::Target;
use crate::util::{activate, color, ns, symbol, tone_color};
use crate::{new_stack, Entry};

pub(crate) type Emit = Rc<dyn Fn(UiEvent)>;

fn target(mtm: MainThreadMarker, cb: impl Fn(Option<&AnyObject>) + 'static) -> Retained<Target> {
    Target::new(mtm, cb)
}

fn as_view<T: objc2::Message>(v: Retained<T>) -> Retained<NSView>
where
    T: objc2::DowncastTarget,
{
    let obj: Retained<AnyObject> = unsafe { Retained::cast_unchecked(v) };
    obj.downcast::<NSView>().expect("NSView")
}

// ── État par widget ─────────────────────────────────────────────────────

pub(crate) struct NumberParts {
    field: Retained<NSTextField>,
    stepper: Retained<NSStepper>,
    digits: Rc<Cell<u32>>,
}

pub(crate) struct ExpanderParts {
    button: Retained<NSButton>,
    title: Retained<NSTextField>,
    subtitle: Retained<NSTextField>,
    content: Retained<NSStackView>,
}

#[derive(Default)]
pub(crate) struct TreeState {
    items: Vec<TreeItem>,
    expanded: HashSet<u64>,
    /// Élément de chaque ligne affichée.
    rows: Vec<u64>,
}

pub(crate) struct InfoParts {
    boxv: Retained<NSBox>,
    icon: Retained<NSImageView>,
    title: Retained<NSTextField>,
    text: Retained<NSTextField>,
    action: Retained<NSButton>,
    action_id: Rc<RefCell<Option<String>>>,
    close: Retained<NSButton>,
}

pub(crate) struct DialogParts {
    sheet: Retained<NSWindow>,
    title: Retained<NSTextField>,
    buttons: Retained<NSStackView>,
    owner: Cell<Option<WidgetId>>,
    width: Retained<NSLayoutConstraint>,
    targets: RefCell<Vec<Retained<Target>>>,
    open: Cell<bool>,
}

pub(crate) struct PopoverParts {
    popover: Retained<NSPopover>,
    owner: Cell<Option<WidgetId>>,
    hiding: Rc<Cell<bool>>,
}

pub(crate) struct FlowState {
    outer: Retained<NSStackView>,
    children: RefCell<Vec<Retained<NSView>>>,
    item_width: Cell<f64>,
    spacing: Cell<f64>,
    columns: Cell<usize>,
    width: Cell<f64>,
}

pub(crate) enum More {
    Slider {
        step: Rc<Cell<f64>>,
    },
    Number(NumberParts),
    Check,
    Date,
    Expander(ExpanderParts),
    Tree(
        Rc<RefCell<TreeState>>,
        Retained<NSTableView>,
        Retained<crate::classes::SidebarSource>,
    ),
    Flow(Rc<FlowState>),
    Overlay,
    Info(InfoParts),
    Spinner,
    Dialog(DialogParts),
    Popover(PopoverParts),
}

// ── Création ────────────────────────────────────────────────────────────

pub(crate) fn create(mtm: MainThreadMarker, id: WidgetId, kind: WidgetKind, emit: Emit) -> Entry {
    let mut retain: Vec<Retained<NSObject>> = Vec::new();
    let (view, host, more, halign) = match kind {
        WidgetKind::Slider => {
            let s = NSSlider::new(mtm);
            let step = Rc::new(Cell::new(0.0));
            let st = step.clone();
            let t = target(mtm, move |sender| {
                if let Some(s) = sender.and_then(|s| s.downcast_ref::<NSSlider>()) {
                    let mut v = s.doubleValue();
                    let k = st.get();
                    if k > 0.0 {
                        v = (v / k).round() * k;
                    }
                    emit(UiEvent::ValueChanged(id, v));
                }
            });
            unsafe {
                s.setTarget(Some(&t));
                s.setAction(Some(sel!(fire:)));
            }
            s.setContinuous(true);
            retain.push(Retained::into_super(t));
            (as_view(s), None, More::Slider { step }, Align::Fill)
        }
        WidgetKind::NumberField => {
            let row = new_stack(mtm, Orientation::Horizontal);
            row.setSpacing(4.0);
            let field = NSTextField::textFieldWithString(&ns(""), mtm);
            field.setAlignment(NSTextAlignment::Right);
            activate(vec![field
                .widthAnchor()
                .constraintGreaterThanOrEqualToConstant(72.0)]);
            let stepper = NSStepper::new(mtm);
            stepper.setValueWraps(false);
            let digits = Rc::new(Cell::new(0u32));
            let (f2, d2, e2) = (field.clone(), digits.clone(), emit.clone());
            let ts = target(mtm, move |sender| {
                if let Some(s) = sender.and_then(|s| s.downcast_ref::<NSStepper>()) {
                    let v = s.doubleValue();
                    f2.setStringValue(&ns(&format_num(v, d2.get())));
                    e2(UiEvent::ValueChanged(id, v));
                }
            });
            let (s2, d3) = (stepper.clone(), digits.clone());
            let tf = target(mtm, move |sender| {
                if let Some(f) = sender.and_then(|s| s.downcast_ref::<NSTextField>()) {
                    let text = f.stringValue().to_string().replace(',', ".");
                    if let Ok(v) = text.trim().parse::<f64>() {
                        let v = v.clamp(s2.minValue(), s2.maxValue());
                        s2.setDoubleValue(v);
                        f.setStringValue(&ns(&format_num(v, d3.get())));
                        emit(UiEvent::ValueChanged(id, v));
                    }
                }
            });
            unsafe {
                stepper.setTarget(Some(&ts));
                stepper.setAction(Some(sel!(fire:)));
                field.setTarget(Some(&tf));
                field.setAction(Some(sel!(fire:)));
            }
            row.addArrangedSubview(&field);
            row.addArrangedSubview(&stepper);
            retain.push(Retained::into_super(ts));
            retain.push(Retained::into_super(tf));
            (
                Retained::into_super(row),
                None,
                More::Number(NumberParts {
                    field,
                    stepper,
                    digits,
                }),
                Align::Start,
            )
        }
        WidgetKind::CheckBox => {
            let t = target(mtm, move |sender| {
                if let Some(b) = sender.and_then(|s| s.downcast_ref::<NSButton>()) {
                    emit(UiEvent::Toggled(id, b.state() == NSControlStateValueOn));
                }
            });
            let b = unsafe {
                NSButton::checkboxWithTitle_target_action(&ns(""), Some(&t), Some(sel!(fire:)), mtm)
            };
            retain.push(Retained::into_super(t));
            (as_view(b), None, More::Check, Align::Start)
        }
        WidgetKind::DatePicker => {
            let p = NSDatePicker::new(mtm);
            p.setDatePickerStyle(NSDatePickerStyle::TextFieldAndStepper);
            p.setDatePickerElements(NSDatePickerElementFlags::YearMonthDay);
            p.setDateValue(&NSDate::now());
            let t = target(mtm, move |sender| {
                if let Some(p) = sender.and_then(|s| s.downcast_ref::<NSDatePicker>()) {
                    emit(UiEvent::DateChanged(id, Some(date_of(&p.dateValue()))));
                }
            });
            unsafe {
                p.setTarget(Some(&t));
                p.setAction(Some(sel!(fire:)));
            }
            retain.push(Retained::into_super(t));
            (as_view(p), None, More::Date, Align::Start)
        }
        WidgetKind::Expander => {
            let outer = new_stack(mtm, Orientation::Vertical);
            outer.setAlignment(NSLayoutAttribute::Leading);
            outer.setSpacing(6.0);
            let header = new_stack(mtm, Orientation::Horizontal);
            header.setSpacing(6.0);
            header.setAlignment(NSLayoutAttribute::FirstBaseline);
            let content = new_stack(mtm, Orientation::Vertical);
            let c2 = content.clone();
            let t = target(mtm, move |sender| {
                if let Some(b) = sender.and_then(|s| s.downcast_ref::<NSButton>()) {
                    let open = b.state() == NSControlStateValueOn;
                    c2.setHidden(!open);
                    emit(UiEvent::Toggled(id, open));
                }
            });
            let button = unsafe {
                NSButton::buttonWithTitle_target_action(&ns(""), Some(&t), Some(sel!(fire:)), mtm)
            };
            button.setBezelStyle(NSBezelStyle::Disclosure);
            button.setButtonType(NSButtonType::PushOnPushOff);
            button.setState(NSControlStateValueOn);
            let title = NSTextField::labelWithString(&ns(""), mtm);
            title.setFont(Some(
                &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
            ));
            let subtitle = NSTextField::labelWithString(&ns(""), mtm);
            subtitle.setTextColor(Some(&NSColor::secondaryLabelColor()));
            subtitle.setFont(Some(&NSFont::systemFontOfSize(
                NSFont::smallSystemFontSize(),
            )));
            subtitle.setHidden(true);
            let titles = new_stack(mtm, Orientation::Vertical);
            titles.setAlignment(NSLayoutAttribute::Leading);
            titles.setSpacing(1.0);
            titles.addArrangedSubview(&title);
            titles.addArrangedSubview(&subtitle);
            header.addArrangedSubview(&button);
            header.addArrangedSubview(&titles);
            outer.addArrangedSubview(&header);
            outer.addArrangedSubview(&content);
            activate(vec![content
                .widthAnchor()
                .constraintEqualToAnchor(&outer.widthAnchor())]);
            retain.push(Retained::into_super(t));
            let host: Retained<NSView> = Retained::into_super(content.clone());
            (
                Retained::into_super(outer),
                Some(host),
                More::Expander(ExpanderParts {
                    button,
                    title,
                    subtitle,
                    content,
                }),
                Align::Fill,
            )
        }
        WidgetKind::Tree => {
            let state = Rc::new(RefCell::new(TreeState::default()));
            let (st, e2) = (state.clone(), emit.clone());
            // Les évènements de la liste deviennent des évènements d'arbre.
            let translate: Emit = Rc::new(move |ev| match ev {
                UiEvent::SelectionChanged(_, row) => {
                    let item = row.and_then(|r| st.borrow().rows.get(r).copied());
                    e2(UiEvent::TreeSelected(id, item));
                }
                other => e2(other),
            });
            let built = crate::extra::item_list(mtm, id, translate);
            let table = built
                .inner
                .clone()
                .and_then(|v| v.downcast::<NSTableView>().ok())
                .expect("table");
            let src = built.source.clone().expect("source");
            // Double-clic : ouvre/ferme un nœud, sinon active l'élément.
            let (st2, tb, sr, e3) = (state.clone(), table.clone(), src.clone(), emit.clone());
            let t = target(mtm, move |_| {
                let row = tb.clickedRow();
                if row < 0 {
                    return;
                }
                let item = st2.borrow().rows.get(row as usize).copied();
                let Some(item) = item else { return };
                let has = st2.borrow().items.iter().any(|c| c.parent == Some(item));
                if has {
                    let open = {
                        let mut s = st2.borrow_mut();
                        let open = !s.expanded.contains(&item);
                        if open {
                            s.expanded.insert(item);
                        } else {
                            s.expanded.remove(&item);
                        }
                        open
                    };
                    render_tree(&tb, &sr, &st2);
                    e3(UiEvent::TreeExpanded {
                        id,
                        item,
                        expanded: open,
                    });
                } else {
                    e3(UiEvent::TreeActivated(id, item));
                }
            });
            unsafe {
                table.setTarget(Some(&t));
                table.setDoubleAction(Some(sel!(fire:)));
            }
            // Glisser-déposer : une ligne sur un nœud qui accepte des enfants.
            let (st3, e4) = (state.clone(), emit.clone());
            *objc2::DefinedClass::ivars(&*src).on_drop.borrow_mut() = Some(Box::new(move |d| {
                if let crate::classes::Dropped::Row { from, to } = d {
                    let s = st3.borrow();
                    let Some(item) = s.rows.get(from).copied() else {
                        return;
                    };
                    if !s.items.iter().any(|i| i.id == item && i.draggable) {
                        return;
                    }
                    let parent = match to.and_then(|t| s.rows.get(t).copied()) {
                        Some(p)
                            if p != item && s.items.iter().any(|i| i.id == p && i.drop_target) =>
                        {
                            Some(p)
                        }
                        Some(_) => return,
                        None => None,
                    };
                    e4(UiEvent::TreeMoved { id, item, parent });
                }
            }));
            let types = objc2_foundation::NSArray::from_slice(&[unsafe { NSPasteboardTypeString }]);
            table.registerForDraggedTypes(&types);
            table.setDraggingSourceOperationMask_forLocal(NSDragOperation::Move, true);
            retain.extend(built.retain);
            retain.push(Retained::into_super(t));
            (built.view, None, More::Tree(state, table, src), Align::Fill)
        }
        WidgetKind::Flow => {
            let outer = new_stack(mtm, Orientation::Vertical);
            outer.setAlignment(NSLayoutAttribute::Leading);
            outer.setSpacing(6.0);
            let state = Rc::new(FlowState {
                outer: outer.clone(),
                children: RefCell::new(Vec::new()),
                item_width: Cell::new(0.0),
                spacing: Cell::new(6.0),
                columns: Cell::new(0),
                width: Cell::new(0.0),
            });
            // Largeur changée : nouvelles lignes si le nombre de colonnes change.
            outer.setPostsFrameChangedNotifications(true);
            let st = state.clone();
            let block = RcBlock::new(move |_n: NonNull<NSNotification>| {
                let w = st.outer.frame().size.width;
                if (w - st.width.get()).abs() > 0.5 {
                    st.width.set(w);
                    arrange_flow(mtm, &st, false);
                }
            });
            let observer = unsafe {
                NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                    Some(NSViewFrameDidChangeNotification),
                    Some(&outer),
                    None,
                    &block,
                )
            };
            retain.push(unsafe { Retained::cast_unchecked(observer) });
            (
                Retained::into_super(outer),
                None,
                More::Flow(state),
                Align::Fill,
            )
        }
        WidgetKind::Overlay => {
            let v = NSView::new(mtm);
            (v.clone(), Some(v), More::Overlay, Align::Fill)
        }
        WidgetKind::InfoBar => {
            let b = NSBox::new(mtm);
            b.setBoxType(NSBoxType::Custom);
            b.setTitlePosition(NSTitlePosition::NoTitle);
            b.setBorderWidth(0.0);
            b.setCornerRadius(8.0);
            b.setContentViewMargins(NSSize::new(12.0, 8.0));
            let row = new_stack(mtm, Orientation::Horizontal);
            row.setSpacing(10.0);
            let icon = NSImageView::new(mtm);
            let texts = new_stack(mtm, Orientation::Vertical);
            texts.setAlignment(NSLayoutAttribute::Leading);
            texts.setSpacing(2.0);
            let title = NSTextField::labelWithString(&ns(""), mtm);
            title.setFont(Some(
                &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
            ));
            let text = NSTextField::wrappingLabelWithString(&ns(""), mtm);
            texts.addArrangedSubview(&title);
            texts.addArrangedSubview(&text);
            let action_id: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
            let (a2, e2) = (action_id.clone(), emit.clone());
            let ta = target(mtm, move |_| {
                if let Some(a) = a2.borrow().clone() {
                    e2(UiEvent::DialogResponse(id, a));
                }
            });
            let action = unsafe {
                NSButton::buttonWithTitle_target_action(&ns(""), Some(&ta), Some(sel!(fire:)), mtm)
            };
            action.setHidden(true);
            let tc = target(mtm, move |_| emit(UiEvent::CloseRequested(id)));
            let close = match symbol("xmark") {
                Some(img) => unsafe {
                    NSButton::buttonWithImage_target_action(&img, Some(&tc), Some(sel!(fire:)), mtm)
                },
                None => unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &ns("✕"),
                        Some(&tc),
                        Some(sel!(fire:)),
                        mtm,
                    )
                },
            };
            close.setBordered(false);
            close.setHidden(true);
            row.addArrangedSubview(&icon);
            row.addArrangedSubview(&texts);
            row.addArrangedSubview(&action);
            row.addArrangedSubview(&close);
            texts.setContentHuggingPriority_forOrientation(
                1.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
            b.setContentView(Some(&row));
            retain.push(Retained::into_super(ta));
            retain.push(Retained::into_super(tc));
            let parts = InfoParts {
                boxv: b.clone(),
                icon,
                title,
                text,
                action,
                action_id,
                close,
            };
            apply_info_tone(&parts, Tone::Neutral);
            (
                Retained::into_super(b),
                None,
                More::Info(parts),
                Align::Fill,
            )
        }
        WidgetKind::Spinner => {
            let p = NSProgressIndicator::new(mtm);
            p.setStyle(NSProgressIndicatorStyle::Spinning);
            p.setIndeterminate(true);
            p.setControlSize(NSControlSize::Small);
            unsafe { p.startAnimation(None) };
            (Retained::into_super(p), None, More::Spinner, Align::Center)
        }
        WidgetKind::Dialog => {
            let sheet = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(420.0, 200.0)),
                    NSWindowStyleMask::Titled,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            unsafe { sheet.setReleasedWhenClosed(false) };
            let outer = new_stack(mtm, Orientation::Vertical);
            outer.setAlignment(NSLayoutAttribute::Leading);
            outer.setSpacing(14.0);
            outer.setEdgeInsets(objc2_foundation::NSEdgeInsets {
                top: 20.0,
                left: 20.0,
                bottom: 20.0,
                right: 20.0,
            });
            let title = NSTextField::labelWithString(&ns(""), mtm);
            title.setFont(Some(&NSFont::boldSystemFontOfSize(15.0)));
            let content = new_stack(mtm, Orientation::Vertical);
            let buttons = new_stack(mtm, Orientation::Horizontal);
            buttons.setSpacing(8.0);
            outer.addArrangedSubview(&title);
            outer.addArrangedSubview(&content);
            outer.addArrangedSubview(&buttons);
            let width = outer
                .widthAnchor()
                .constraintGreaterThanOrEqualToConstant(420.0);
            activate(vec![
                width.clone(),
                content
                    .widthAnchor()
                    .constraintEqualToAnchor_constant(&outer.widthAnchor(), -40.0),
                buttons
                    .trailingAnchor()
                    .constraintEqualToAnchor_constant(&outer.trailingAnchor(), -20.0),
            ]);
            sheet.setContentView(Some(&outer));
            let host: Retained<NSView> = Retained::into_super(content);
            let holder = NSView::new(mtm);
            (
                holder,
                Some(host),
                More::Dialog(DialogParts {
                    sheet,
                    title,
                    buttons,
                    owner: Cell::new(None),
                    width,
                    targets: RefCell::new(Vec::new()),
                    open: Cell::new(false),
                }),
                Align::Fill,
            )
        }
        WidgetKind::Popover => {
            let popover = NSPopover::new(mtm);
            popover.setBehavior(NSPopoverBehavior::Transient);
            let content = new_stack(mtm, Orientation::Vertical);
            content.setEdgeInsets(objc2_foundation::NSEdgeInsets {
                top: 12.0,
                left: 12.0,
                bottom: 12.0,
                right: 12.0,
            });
            let vc = NSViewController::new(mtm);
            vc.setView(&content);
            popover.setContentViewController(Some(&vc));
            let hiding = Rc::new(Cell::new(false));
            let h2 = hiding.clone();
            let block = RcBlock::new(move |_n: NonNull<NSNotification>| {
                if !h2.replace(false) {
                    emit(UiEvent::CloseRequested(id));
                }
            });
            let observer = unsafe {
                NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                    Some(NSPopoverDidCloseNotification),
                    Some(&popover),
                    None,
                    &block,
                )
            };
            retain.push(unsafe { Retained::cast_unchecked(observer) });
            let host: Retained<NSView> = Retained::into_super(content);
            let holder = NSView::new(mtm);
            (
                holder,
                Some(host),
                More::Popover(PopoverParts {
                    popover,
                    owner: Cell::new(None),
                    hiding,
                }),
                Align::Fill,
            )
        }
        _ => unreachable!("widget de base"),
    };
    let mut e = Entry::new(kind, view);
    e.host = host;
    e.retain = retain;
    e.more = Some(more);
    e.hints.halign = halign;
    if kind == WidgetKind::Spinner {
        e.hints.valign = Align::Center;
    }
    e
}

fn format_num(v: f64, digits: u32) -> String {
    format!("{:.*}", digits as usize, v)
}

// ── Dates (jour civil local ↔ NSDate) ───────────────────────────────────

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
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

fn date_of(d: &NSDate) -> (i32, u32, u32) {
    let offset = NSTimeZone::localTimeZone().secondsFromGMTForDate(d) as f64;
    let local = d.timeIntervalSince1970() + offset;
    civil_from_days((local / 86400.0).floor() as i64)
}

fn date_value(y: i32, m: u32, d: u32) -> Retained<NSDate> {
    // Midi local : à l'abri des changements d'heure.
    let noon = days_from_civil(y, m, d) as f64 * 86400.0 + 43200.0;
    let guess = NSDate::dateWithTimeIntervalSince1970(noon);
    let offset = NSTimeZone::localTimeZone().secondsFromGMTForDate(&guess) as f64;
    NSDate::dateWithTimeIntervalSince1970(noon - offset)
}

// ── Propriétés ──────────────────────────────────────────────────────────

/// `Err(prop)` : propriété non traitée ici.
pub(crate) fn set_prop(
    mtm: MainThreadMarker,
    e: &mut Entry,
    id: WidgetId,
    prop: Prop,
    emit: &Emit,
) -> Result<(), Prop> {
    let v = e.view.clone();
    let Some(more) = e.more.as_ref() else {
        return Err(prop);
    };
    match (more, prop) {
        (More::Slider { step }, Prop::Range { min, max, step: k }) => {
            if let Some(s) = v.downcast_ref::<NSSlider>() {
                s.setMinValue(min);
                s.setMaxValue(max);
            }
            step.set(k);
        }
        (More::Slider { .. }, Prop::Value(x)) => {
            if let Some(s) = v.downcast_ref::<NSSlider>() {
                s.setDoubleValue(x);
            }
        }
        (More::Number(n), Prop::Range { min, max, step }) => {
            n.stepper.setMinValue(min);
            n.stepper.setMaxValue(max);
            n.stepper.setIncrement(step);
            if n.digits.get() == 0 && step.fract() != 0.0 {
                let s = format!("{step}");
                n.digits.set(
                    s.split('.')
                        .nth(1)
                        .map(|d| d.len() as u32)
                        .unwrap_or(0)
                        .min(6),
                );
            }
        }
        (More::Number(n), Prop::Value(x)) => {
            n.stepper.setDoubleValue(x);
            n.field.setStringValue(&ns(&format_num(x, n.digits.get())));
        }
        (More::Number(n), Prop::Digits(d)) => {
            n.digits.set(d);
            n.field
                .setStringValue(&ns(&format_num(n.stepper.doubleValue(), d)));
        }
        (More::Number(n), Prop::Placeholder(t)) => n.field.setPlaceholderString(Some(&ns(&t))),
        (More::Check, Prop::Text(t)) => {
            if let Some(b) = v.downcast_ref::<NSButton>() {
                b.setTitle(&ns(&t));
            }
        }
        (More::Check, Prop::Checked(c)) => {
            if let Some(b) = v.downcast_ref::<NSButton>() {
                b.setState(if c {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
            }
        }
        (More::Date, Prop::Date(d)) => {
            if let Some(p) = v.downcast_ref::<NSDatePicker>() {
                let (y, m, day) = d.unwrap_or_else(|| date_of(&NSDate::now()));
                p.setDateValue(&date_value(y, m, day));
            }
        }
        (More::Date, Prop::Placeholder(_)) => {}
        (More::Expander(x), Prop::Title(t)) => x.title.setStringValue(&ns(&t)),
        (More::Expander(x), Prop::Subtitle(t)) => {
            x.subtitle.setStringValue(&ns(&t));
            x.subtitle.setHidden(t.is_empty());
        }
        (More::Expander(x), Prop::Expanded(open)) => {
            x.button.setState(if open {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
            x.content.setHidden(!open);
        }
        (More::Tree(state, table, src), Prop::TreeItems(items)) => {
            {
                let mut s = state.borrow_mut();
                s.expanded = items.iter().filter(|i| i.expanded).map(|i| i.id).collect();
                s.items = items;
            }
            render_tree(table, src, state);
        }
        (More::Tree(state, table, src), Prop::SelectedItem(item)) => {
            let row = item.and_then(|i| state.borrow().rows.iter().position(|r| *r == i));
            crate::extra::set_selected(&v, Some(table), Some(src), row);
        }
        (More::Flow(f), Prop::MinSize { width, .. }) => {
            f.item_width.set(width.max(0) as f64);
            arrange_flow(mtm, f, true);
        }
        (More::Flow(f), Prop::Spacing(s)) => {
            f.spacing.set(s.max(0) as f64);
            f.outer.setSpacing(s.max(0) as f64);
            arrange_flow(mtm, f, true);
        }
        (More::Info(p), Prop::Title(t)) => {
            p.title.setStringValue(&ns(&t));
            p.title.setHidden(t.is_empty());
        }
        (More::Info(p), Prop::Text(t)) => p.text.setStringValue(&ns(&t)),
        (More::Info(p), Prop::Tone(t)) => apply_info_tone(p, t),
        (More::Info(p), Prop::Closable(c)) => p.close.setHidden(!c),
        (More::Info(p), Prop::InfoAction(a)) => {
            match &a {
                Some((_, title)) => {
                    p.action.setTitle(&ns(title));
                    p.action.setHidden(false);
                }
                None => p.action.setHidden(true),
            }
            *p.action_id.borrow_mut() = a.map(|(i, _)| i);
        }
        (More::Info(p), Prop::Visible(vis)) => p.boxv.setHidden(!vis),
        (More::Spinner, Prop::MinSize { width, .. }) => {
            if let Some(p) = v.downcast_ref::<NSProgressIndicator>() {
                p.setControlSize(if width >= 28 {
                    NSControlSize::Regular
                } else {
                    NSControlSize::Small
                });
            }
        }
        (More::Spinner, Prop::Checked(on)) => {
            if let Some(p) = v.downcast_ref::<NSProgressIndicator>() {
                unsafe {
                    if on {
                        p.startAnimation(None);
                    } else {
                        p.stopAnimation(None);
                    }
                }
            }
        }
        (More::Dialog(d), Prop::Title(t)) => d.title.setStringValue(&ns(&t)),
        (More::Dialog(d), Prop::Owner(o)) => d.owner.set(Some(o)),
        (More::Dialog(d), Prop::MinSize { width, .. }) => {
            if width > 0 {
                d.width.setConstant(width as f64);
            }
        }
        (More::Dialog(d), Prop::ContentButtons(buttons)) => {
            set_dialog_buttons(mtm, d, id, &buttons, emit)
        }
        (More::Popover(p), Prop::Owner(o)) => p.owner.set(Some(o)),
        (_, prop) => return Err(prop),
    }
    Ok(())
}

fn apply_info_tone(p: &InfoParts, t: Tone) {
    let (name, c) = match t {
        Tone::Success => ("checkmark.circle.fill", NSColor::systemGreenColor()),
        Tone::Warning => (
            "exclamationmark.triangle.fill",
            NSColor::systemOrangeColor(),
        ),
        Tone::Error => ("xmark.octagon.fill", NSColor::systemRedColor()),
        _ => ("info.circle.fill", NSColor::controlAccentColor()),
    };
    p.icon.setImage(symbol(name).as_deref());
    p.icon.setContentTintColor(Some(&c));
    p.boxv.setFillColor(&c.colorWithAlphaComponent(0.14));
}

fn set_dialog_buttons(
    mtm: MainThreadMarker,
    d: &DialogParts,
    id: WidgetId,
    buttons: &[ContentButton],
    emit: &Emit,
) {
    for v in d.buttons.arrangedSubviews().iter() {
        v.removeFromSuperview();
    }
    let mut targets = Vec::new();
    // Ordre macOS : Annuler à gauche de l'action par défaut (à droite).
    let mut ordered: Vec<&ContentButton> = buttons
        .iter()
        .filter(|b| b.role == ButtonRole::Cancel)
        .collect();
    ordered.extend(
        buttons
            .iter()
            .filter(|b| b.role != ButtonRole::Cancel && b.role != ButtonRole::Default),
    );
    ordered.extend(buttons.iter().filter(|b| b.role == ButtonRole::Default));
    for b in ordered {
        let (bid, e) = (b.id.clone(), emit.clone());
        let t = target(mtm, move |_| e(UiEvent::DialogResponse(id, bid.clone())));
        let btn = unsafe {
            NSButton::buttonWithTitle_target_action(&ns(&b.label), Some(&t), Some(sel!(fire:)), mtm)
        };
        btn.setEnabled(b.enabled);
        match b.role {
            ButtonRole::Default => btn.setKeyEquivalent(&ns("\r")),
            ButtonRole::Cancel => btn.setKeyEquivalent(&ns("\u{1b}")),
            ButtonRole::Destructive => btn.setHasDestructiveAction(true),
            ButtonRole::Normal => {}
        }
        d.buttons.addArrangedSubview(&btn);
        targets.push(t);
    }
    *d.targets.borrow_mut() = targets;
}

// ── Présentation (feuille, bulle) ───────────────────────────────────────

pub(crate) fn owner(e: &Entry) -> Option<WidgetId> {
    match e.more.as_ref()? {
        More::Dialog(d) => d.owner.get(),
        More::Popover(p) => p.owner.get(),
        _ => None,
    }
}

pub(crate) fn present(
    e: &Entry,
    owner_window: Option<Retained<NSWindow>>,
    anchor: Option<Retained<NSView>>,
) {
    match e.more.as_ref() {
        Some(More::Dialog(d)) => {
            if d.open.replace(true) {
                return;
            }
            match owner_window {
                Some(w) => w.beginSheet_completionHandler(&d.sheet, None),
                None => {
                    d.sheet.center();
                    d.sheet.makeKeyAndOrderFront(None);
                }
            }
        }
        Some(More::Popover(p)) => {
            if let Some(a) = anchor {
                p.popover
                    .showRelativeToRect_ofView_preferredEdge(a.bounds(), &a, NSRectEdge::MaxY);
            }
        }
        _ => {}
    }
}

pub(crate) fn hide(e: &Entry) {
    match e.more.as_ref() {
        Some(More::Dialog(d)) => {
            if !d.open.replace(false) {
                return;
            }
            match d.sheet.sheetParent() {
                Some(parent) => parent.endSheet(&d.sheet),
                None => d.sheet.orderOut(None),
            }
        }
        Some(More::Popover(p)) => {
            if p.popover.isShown() {
                p.hiding.set(true);
                p.popover.close();
            }
        }
        _ => {}
    }
}

// ── Arborescence ────────────────────────────────────────────────────────

fn render_tree(
    table: &NSTableView,
    src: &crate::classes::SidebarSource,
    state: &Rc<RefCell<TreeState>>,
) {
    let mut s = state.borrow_mut();
    let mut rows: Vec<(usize, usize, bool)> = Vec::new();
    fn walk(
        items: &[TreeItem],
        expanded: &HashSet<u64>,
        parent: Option<u64>,
        depth: usize,
        out: &mut Vec<(usize, usize, bool)>,
    ) {
        for (i, it) in items.iter().enumerate() {
            if it.parent != parent {
                continue;
            }
            let has = items.iter().any(|c| c.parent == Some(it.id));
            out.push((i, depth, has));
            if has && expanded.contains(&it.id) {
                walk(items, expanded, Some(it.id), depth + 1, out);
            }
        }
    }
    let ids: HashSet<u64> = s.items.iter().map(|i| i.id).collect();
    for (i, it) in s.items.iter().enumerate() {
        if it.parent.map(|p| !ids.contains(&p)).unwrap_or(true) {
            let has = s.items.iter().any(|c| c.parent == Some(it.id));
            rows.push((i, 0, has));
            if has && s.expanded.contains(&it.id) {
                walk(&s.items, &s.expanded, Some(it.id), 1, &mut rows);
            }
        }
    }
    let list: Vec<nativeui_platform::ListItem> = rows
        .iter()
        .map(|(i, depth, has)| {
            let it = &s.items[*i];
            let chevron = if !*has {
                "   "
            } else if s.expanded.contains(&it.id) {
                "▾ "
            } else {
                "▸ "
            };
            let mut subtitle = it.subtitle.clone();
            if let Some((b, _)) = &it.badge {
                subtitle = Some(match subtitle {
                    Some(s) => format!("{s} · {b}"),
                    None => b.clone(),
                });
            }
            nativeui_platform::ListItem {
                title: format!("{chevron}{}", it.title),
                subtitle,
                icon: it.icon,
                indent: *depth as u32,
                tint: None,
            }
        })
        .collect();
    s.rows = rows.iter().map(|(i, _, _)| s.items[*i].id).collect();
    drop(s);
    crate::extra::set_list_items(table, src, &list);
}

// ── Disposition fluide ──────────────────────────────────────────────────

pub(crate) fn flow_insert(mtm: MainThreadMarker, e: &Entry, child: &NSView, index: usize) {
    if let Some(More::Flow(f)) = &e.more {
        let mut c = f.children.borrow_mut();
        let i = index.min(c.len());
        c.insert(i, child.retain());
        drop(c);
        arrange_flow(mtm, f, true);
    }
}

pub(crate) fn flow_remove(mtm: MainThreadMarker, e: &Entry, child: &NSView) {
    if let Some(More::Flow(f)) = &e.more {
        f.children
            .borrow_mut()
            .retain(|c| !std::ptr::eq(&**c, child));
        child.removeFromSuperview();
        arrange_flow(mtm, f, true);
    }
}

/// Range les enfants en lignes (`NSStackView` horizontales).
fn arrange_flow(mtm: MainThreadMarker, f: &FlowState, force: bool) {
    let width = f.outer.frame().size.width.max(1.0);
    let sp = f.spacing.get();
    let iw = f.item_width.get();
    let children = f.children.borrow().clone();
    let cols = if iw > 0.0 {
        (((width + sp) / (iw + sp)).floor() as usize).max(1)
    } else {
        0
    };
    if !force && cols == f.columns.get() && iw > 0.0 {
        return;
    }
    f.columns.set(cols);
    for row in f.outer.arrangedSubviews().iter() {
        if let Some(r) = row.downcast_ref::<NSStackView>() {
            for v in r.arrangedSubviews().iter() {
                r.removeView(&v);
            }
        }
        row.removeFromSuperview();
    }
    let mut row: Option<Retained<NSStackView>> = None;
    let (mut used, mut count) = (0.0f64, 0usize);
    for c in children.iter() {
        let w = if iw > 0.0 { 0.0 } else { c.fittingSize().width };
        let wrap = match &row {
            None => true,
            Some(_) if cols > 0 => count >= cols,
            Some(_) => used > 0.0 && used + w > width,
        };
        if wrap {
            let r = new_stack(mtm, Orientation::Horizontal);
            r.setSpacing(sp);
            r.setAlignment(NSLayoutAttribute::Top);
            if cols > 0 {
                r.setDistribution(NSStackViewDistribution::FillEqually);
            }
            f.outer.addArrangedSubview(&r);
            if cols > 0 {
                activate(vec![r
                    .widthAnchor()
                    .constraintEqualToAnchor(&f.outer.widthAnchor())]);
            }
            row = Some(r);
            used = 0.0;
            count = 0;
        }
        if let Some(r) = &row {
            r.addArrangedSubview(c);
        }
        used += w + sp;
        count += 1;
    }
    // Dernière ligne incomplète : des cases vides gardent la largeur des tuiles.
    if let (Some(r), true) = (&row, cols > 0) {
        for _ in count..cols {
            r.addArrangedSubview(&NSView::new(mtm));
        }
    }
}

// ── Menus natifs ────────────────────────────────────────────────────────

/// Construit un `NSMenu` ; les entrées remontent en `ActionTriggered(target_id, …)`.
pub(crate) fn build_menu(
    mtm: MainThreadMarker,
    entries: &[MenuEntry],
    target_id: WidgetId,
    emit: &Emit,
    targets: &mut Vec<Retained<Target>>,
) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    for e in entries {
        match e {
            MenuEntry::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
            MenuEntry::Submenu(m) => {
                let sub = build_menu(mtm, &m.entries, target_id, emit, targets);
                sub.setTitle(&ns(&m.title));
                let holder = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &ns(&m.title),
                        None,
                        &ns(""),
                    )
                };
                holder.setSubmenu(Some(&sub));
                menu.addItem(&holder);
            }
            MenuEntry::Item(it) => {
                let (e, aid) = (emit.clone(), it.id.clone());
                let t = target(mtm, move |_| {
                    e(UiEvent::ActionTriggered(target_id, aid.clone()))
                });
                let mi = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &ns(&it.title),
                        Some(Target::action()),
                        &ns(""),
                    )
                };
                unsafe { mi.setTarget(Some(&t)) };
                mi.setEnabled(it.enabled);
                if let Some(c) = it.checked {
                    mi.setState(if c {
                        NSControlStateValueOn
                    } else {
                        NSControlStateValueOff
                    });
                } else if let Some(icon) = it.icon {
                    mi.setImage(crate::look::icon_image(icon).as_deref());
                }
                menu.addItem(&mi);
                targets.push(t);
            }
            other => nativeui_platform::report_unhandled(nativeui_platform::Platform::MacOS, other),
        }
    }
    menu.setAutoenablesItems(false);
    menu
}

/// Ouvre `menu` sous `view` au tour suivant de la boucle.
pub(crate) fn popup_below(view: &NSView, menu: Retained<NSMenu>) {
    let view = view.retain();
    let block = RcBlock::new(move |_t: NonNull<objc2_foundation::NSTimer>| {
        let h = view.bounds().size.height;
        let y = if view.isFlipped() { h + 4.0 } else { -4.0 };
        menu.popUpMenuPositioningItem_atLocation_inView(None, NSPoint::new(0.0, y), Some(&view));
    });
    unsafe {
        objc2_foundation::NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.0, false, &block)
    };
}

/// Menu contextuel attaché à une vue (clic droit, Contrôle-clic).
pub(crate) fn set_context_menu(
    mtm: MainThreadMarker,
    e: &mut Entry,
    id: WidgetId,
    menu: Option<Menu>,
    emit: &Emit,
) {
    let mut targets = Vec::new();
    let m = menu.map(|m| build_menu(mtm, &m.entries, id, emit, &mut targets));
    let view = e.inner.clone().unwrap_or_else(|| e.view.clone());
    unsafe { view.setMenu(m.as_deref()) };
    e.menu_targets = targets;
}

/// Bouton à menu : le clic ouvre le menu sous le bouton.
pub(crate) fn set_button_menu(
    mtm: MainThreadMarker,
    e: &mut Entry,
    id: WidgetId,
    menu: Option<Menu>,
    emit: &Emit,
) {
    let Some(b) = e.view.downcast_ref::<NSButton>().map(|b| b.retain()) else {
        return;
    };
    let Some(menu) = menu else { return };
    let mut targets = Vec::new();
    let m = build_menu(mtm, &menu.entries, id, emit, &mut targets);
    let (b2, e2) = (b.clone(), emit.clone());
    let t = target(mtm, move |_| {
        e2(UiEvent::Clicked(id));
        popup_below(&b2, m.clone());
    });
    unsafe {
        b.setTarget(Some(&t));
        b.setAction(Some(sel!(fire:)));
    }
    targets.push(t);
    e.menu_targets = targets;
}

/// Vue cliquable (cartes, tuiles) : reconnaissance de clic.
pub(crate) fn set_clickable(mtm: MainThreadMarker, e: &mut Entry, id: WidgetId, emit: &Emit) {
    let e2 = emit.clone();
    let t = target(mtm, move |_| e2(UiEvent::Clicked(id)));
    let g = unsafe {
        NSClickGestureRecognizer::initWithTarget_action(
            NSClickGestureRecognizer::alloc(mtm),
            Some(&t),
            Some(sel!(fire:)),
        )
    };
    e.view.addGestureRecognizer(&g);
    e.retain.push(Retained::into_super(t));
    e.retain.push(unsafe { Retained::cast_unchecked(g) });
}

/// Couches : opacité, translation, échelle, fond, bordure.
pub(crate) fn set_layer_prop(e: &mut Entry, prop: &Prop) -> bool {
    let v = &e.view;
    match prop {
        Prop::Opacity(o) => v.setAlphaValue(o.clamp(0.0, 1.0)),
        Prop::Translation { x, y } => {
            e.transform.0 = (*x, *y);
            apply_transform(e);
        }
        Prop::Scale { x, y } => {
            e.transform.1 = (*x, *y);
            apply_transform(e);
        }
        Prop::TransformOrigin { x, y } => {
            e.transform.2 = (*x, *y);
            apply_transform(e);
        }
        Prop::Background(c) => {
            v.setWantsLayer(true);
            if let Some(layer) = v.layer() {
                let cg = c.map(|c| color(c).CGColor());
                layer.setBackgroundColor(cg.as_deref());
            }
        }
        Prop::Border(b) => {
            v.setWantsLayer(true);
            if let Some(layer) = v.layer() {
                match b {
                    Some((c, w)) => {
                        layer.setBorderColor(Some(&color(*c).CGColor()));
                        layer.setBorderWidth(*w as f64);
                    }
                    None => layer.setBorderWidth(0.0),
                }
            }
        }
        Prop::Foreground(c) => {
            let col = c.map(color);
            if let Some(l) = v.downcast_ref::<NSTextField>() {
                l.setTextColor(Some(&col.unwrap_or_else(|| tone_color(e.tone))));
            } else if let Some(i) = v.downcast_ref::<NSImageView>() {
                i.setContentTintColor(col.as_deref());
            } else if let Some(b) = v.downcast_ref::<NSButton>() {
                b.setContentTintColor(col.as_deref());
            }
        }
        _ => return false,
    }
    true
}

fn apply_transform(e: &Entry) {
    let v = &e.view;
    v.setWantsLayer(true);
    let Some(layer) = v.layer() else { return };
    let ((tx, ty), (sx, sy), (ox, oy)) = e.transform;
    let size = v.bounds().size;
    // Vue non retournée : y vers le haut.
    let ty = if v.isFlipped() { ty } else { -ty };
    let (cx, cy) = (
        size.width * ox,
        size.height * if v.isFlipped() { oy } else { 1.0 - oy },
    );
    let t = objc2_quartz_core::CATransform3D {
        m11: sx,
        m12: 0.0,
        m13: 0.0,
        m14: 0.0,
        m21: 0.0,
        m22: sy,
        m23: 0.0,
        m24: 0.0,
        m31: 0.0,
        m32: 0.0,
        m33: 1.0,
        m34: 0.0,
        m41: tx + cx - cx * sx,
        m42: ty + cy - cy * sy,
        m43: 0.0,
        m44: 1.0,
    };
    layer.setTransform(t);
}

// ── Services ────────────────────────────────────────────────────────────

pub(crate) fn appearance(app: &NSApplication) -> nativeui_platform::Appearance {
    let dark = app
        .effectiveAppearance()
        .name()
        .to_string()
        .contains("Dark");
    let accent = NSColor::controlAccentColor()
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        .map(|c| {
            nativeui_platform::Color::rgb(
                (c.redComponent() * 255.0).round() as u8,
                (c.greenComponent() * 255.0).round() as u8,
                (c.blueComponent() * 255.0).round() as u8,
            )
        });
    let ws = NSWorkspace::sharedWorkspace();
    nativeui_platform::Appearance {
        dark,
        accent,
        reduced_motion: ws.accessibilityDisplayShouldReduceMotion(),
        high_contrast: ws.accessibilityDisplayShouldIncreaseContrast(),
    }
}

pub(crate) fn open_uri(uri: &str) -> Result<(), String> {
    let url = objc2_foundation::NSURL::URLWithString(&ns(uri)).ok_or("adresse invalide")?;
    if NSWorkspace::sharedWorkspace().openURL(&url) {
        Ok(())
    } else {
        Err("ouverture refusée".into())
    }
}

/// Centre de notifications : `osascript` (fonctionne aussi hors paquet
/// `.app`, contrairement à `UNUserNotificationCenter`).
pub(crate) fn notify(title: &str, body: &str) -> std::io::Result<()> {
    let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "display notification \"{}\" with title \"{}\"",
        q(body),
        q(title)
    );
    std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .spawn()
        .map(drop)
}

pub(crate) fn locale() -> String {
    objc2_foundation::NSLocale::currentLocale()
        .localeIdentifier()
        .to_string()
        .replace('_', "-")
}
