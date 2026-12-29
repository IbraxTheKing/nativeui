//! Création des vues, tailles naturelles, apparence des boutons.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{sel, MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::{CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSCalendar, NSCalendarUnit, NSString};
use objc2_ui_kit::*;

use nativeui_platform::*;

use super::canvas::{Canvas, Touches};
use super::classes::{on, Delegate, Target};
use super::rows::{Row, Rows};
use super::style::{self, icon, ns, symbol};
use super::window::{Popup, Window};
use super::{emit, label, menus, retain, with, Entry};
use crate::layout::{Arrange, Edges, Node, Size};

/// Ce dont dépend l'apparence d'un widget, refaite quand l'un change.
#[derive(Default)]
pub struct Look {
    pub text: String,
    pub icon: Option<StandardIcon>,
    pub icon_size: Option<i32>,
    pub button: ButtonStyle,
    pub menu: Option<Menu>,
    pub checked: bool,
    pub compact: bool,
    pub tone: Option<Tone>,
    pub text_style: Option<TextStyle>,
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub tint: Option<Color>,
    pub radius: Option<i32>,
    pub border: Option<(Color, i32)>,
    pub spans: Vec<TextSpan>,
    pub follow_end: bool,
    pub hint: KeyboardHint,
    pub range: Option<(f64, f64, f64)>,
}

pub enum Parts {
    None,
    Window(Rc<Window>),
    Popup(Rc<Popup>),
    Rows {
        table: Retained<UITableView>,
        rows: Retained<Rows>,
        tree: Rc<TreeState>,
    },
    Number(Rc<Number>),
    Combo {
        items: RefCell<Vec<String>>,
        selected: Rc<Cell<Option<usize>>>,
    },
    Tabs(Rc<Tabs>),
    Expander(Rc<Expander>),
    Info(Rc<Info>),
    Split {
        handle: Retained<UIView>,
        horizontal: bool,
    },
}

/// Nœud de mise en page d'un type de widget.
pub fn node(kind: WidgetKind) -> Node {
    let mut n = Node::new(match kind {
        WidgetKind::Box(o) => Arrange::Line {
            horizontal: o == Orientation::Horizontal,
        },
        WidgetKind::Card => Arrange::Line { horizontal: false },
        WidgetKind::Grid => Arrange::Grid,
        WidgetKind::Flow => Arrange::Flow,
        WidgetKind::Splitter(o) => Arrange::Split {
            horizontal: o == Orientation::Horizontal,
        },
        WidgetKind::ScrollArea => Arrange::Scroll,
        WidgetKind::Spacer => Arrange::Spacer,
        WidgetKind::Window
        | WidgetKind::Dialog
        | WidgetKind::Popover
        | WidgetKind::Stack
        | WidgetKind::Overlay
        | WidgetKind::TabView
        | WidgetKind::Expander => Arrange::Layer,
        _ => Arrange::Leaf,
    });
    match kind {
        WidgetKind::Canvas | WidgetKind::TabView => {
            (n.hexpand, n.vexpand) = (Some(true), Some(true))
        }
        WidgetKind::ItemList | WidgetKind::Tree | WidgetKind::TextEdit | WidgetKind::ScrollArea => {
            n.hexpand = Some(true)
        }
        // Un contrôle garde sa taille ; un texte ou un champ prend la largeur.
        WidgetKind::Button
        | WidgetKind::Badge
        | WidgetKind::Icon
        | WidgetKind::Switch
        | WidgetKind::Segmented
        | WidgetKind::ComboBox
        | WidgetKind::Spinner
        | WidgetKind::DatePicker => n.halign = Align::Start,
        WidgetKind::Dialog => {
            n.padding = Edges {
                top: 16.0,
                right: 20.0,
                bottom: 16.0,
                left: 20.0,
            }
        }
        WidgetKind::Popover => {
            n.padding = Edges {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            }
        }
        _ => {}
    }
    n
}

pub fn create(mtm: MainThreadMarker, id: WidgetId, kind: WidgetKind) -> Entry {
    let mut delegate = None;
    let mut parts = Parts::None;
    let mut keep = Vec::new();
    let view: Retained<UIView> = match kind {
        WidgetKind::Window => {
            let w = Rc::new(Window::new(mtm, id));
            let v = w.content.clone();
            parts = Parts::Window(w);
            v
        }
        WidgetKind::Dialog | WidgetKind::Popover => {
            let p = Rc::new(Popup::new(mtm, id, kind == WidgetKind::Dialog));
            let v = p.content.clone();
            parts = Parts::Popup(p);
            v
        }
        WidgetKind::Box(_)
        | WidgetKind::Grid
        | WidgetKind::Flow
        | WidgetKind::Stack
        | WidgetKind::Overlay
        | WidgetKind::Spacer => UIView::new(mtm),
        WidgetKind::Card => {
            let v = UIView::new(mtm);
            v.layer().setCornerRadius(16.0);
            v.setBackgroundColor(Some(&UIColor::secondarySystemBackgroundColor()));
            v
        }
        WidgetKind::Separator => {
            let v = UIView::new(mtm);
            v.setBackgroundColor(Some(&UIColor::separatorColor()));
            v
        }
        WidgetKind::ScrollArea => {
            let s = UIScrollView::new(mtm);
            s.setAlwaysBounceVertical(true);
            // Les marges sûres sont l'affaire de l'application (`SafeArea`).
            s.setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Never);
            s.setKeyboardDismissMode(UIScrollViewKeyboardDismissMode::Interactive);
            Retained::into_super(s)
        }
        WidgetKind::Splitter(o) => {
            let v = UIView::new(mtm);
            let handle = UIView::new(mtm);
            let line = UIView::new(mtm);
            line.setBackgroundColor(Some(&UIColor::separatorColor()));
            handle.addSubview(&line);
            let target = Target::new(mtm, move |g| {
                if let Some(p) = g.downcast_ref::<UIPanGestureRecognizer>() {
                    with(|b| b.split_dragged(id, p));
                }
            });
            // SAFETY : la cible est retenue par `keep`.
            let pan = unsafe {
                UIPanGestureRecognizer::initWithTarget_action(
                    UIPanGestureRecognizer::alloc(mtm),
                    Some(&target),
                    Some(Target::action()),
                )
            };
            handle.addGestureRecognizer(&pan);
            v.addSubview(&handle);
            keep.push(Retained::into_super(target));
            parts = Parts::Split {
                handle,
                horizontal: o == Orientation::Horizontal,
            };
            v
        }
        WidgetKind::Label | WidgetKind::Badge => {
            let l = UILabel::new(mtm);
            l.setAdjustsFontForContentSizeCategory(true);
            style::ink(
                &l,
                &style::font(if kind == WidgetKind::Badge {
                    TextStyle::Caption
                } else {
                    TextStyle::Body
                }),
                &UIColor::labelColor(),
            );
            if kind == WidgetKind::Badge {
                l.setTextAlignment(NSTextAlignment::Center);
                l.setClipsToBounds(true);
            }
            Retained::into_super(l)
        }
        WidgetKind::RichText | WidgetKind::TextEdit => {
            let t = UITextView::new(mtm);
            t.setFont(Some(&style::font(TextStyle::Body)));
            t.setAdjustsFontForContentSizeCategory(true);
            if kind == WidgetKind::RichText {
                // Sélection et liens natifs, sans l'habillage d'un champ.
                t.setEditable(false);
                t.setScrollEnabled(false);
                t.setBackgroundColor(None);
                t.setTextContainerInset(UIEdgeInsets {
                    top: 0.0,
                    left: 0.0,
                    bottom: 0.0,
                    right: 0.0,
                });
                t.textContainer().setLineFragmentPadding(0.0);
            } else {
                let d = Delegate::new(mtm, id);
                // SAFETY : référence faible ; l'entrée retient le délégué.
                unsafe { t.setDelegate(Some(ProtocolObject::from_ref(&*d))) };
                delegate = Some(d);
                frame_field(&t, true);
                t.setTextContainerInset(UIEdgeInsets {
                    top: 10.0,
                    left: 8.0,
                    bottom: 10.0,
                    right: 8.0,
                });
            }
            Retained::into_super(Retained::into_super(t))
        }
        WidgetKind::Button | WidgetKind::CheckBox => {
            let b = UIButton::buttonWithType(UIButtonType::Custom, mtm);
            on::<UIButton>(&b, UIControlEvents::TouchUpInside, move |_| match kind {
                WidgetKind::CheckBox => {
                    if let Some(now) = with(|b| b.flip(id)).flatten() {
                        emit(UiEvent::Toggled(id, now));
                    }
                }
                _ => emit(UiEvent::Clicked(id)),
            });
            Retained::into_super(Retained::into_super(b))
        }
        WidgetKind::ComboBox => {
            let c = UIButtonConfiguration::grayButtonConfiguration(mtm);
            let b = UIButton::buttonWithConfiguration_primaryAction(&c, None);
            b.setShowsMenuAsPrimaryAction(true);
            b.setChangesSelectionAsPrimaryAction(true);
            parts = Parts::Combo {
                items: RefCell::default(),
                selected: Rc::default(),
            };
            Retained::into_super(Retained::into_super(b))
        }
        WidgetKind::LineEdit | WidgetKind::PasswordField | WidgetKind::SearchField => {
            let f = UITextField::new(mtm);
            f.setAdjustsFontForContentSizeCategory(true);
            f.setFont(Some(&style::font(TextStyle::Body)));
            frame_field(&f, true);
            let pad = |w: f64| {
                let v = UIView::new(mtm);
                v.setFrame(CGRect::new(CGPoint::ZERO, CGSize::new(w, 1.0)));
                v
            };
            if kind == WidgetKind::SearchField {
                let i = UIImageView::new(mtm);
                i.setImage(symbol("magnifyingglass").as_deref());
                style::tint(&i, &UIColor::secondaryLabelColor());
                i.setContentMode(UIViewContentMode::Center);
                i.setFrame(CGRect::new(CGPoint::ZERO, CGSize::new(36.0, 24.0)));
                f.setLeftView(Some(&i));
            } else {
                f.setLeftView(Some(&pad(12.0)));
            }
            f.setLeftViewMode(UITextFieldViewMode::Always);
            f.setRightView(Some(&pad(8.0)));
            f.setRightViewMode(UITextFieldViewMode::UnlessEditing);
            f.setClearButtonMode(if kind == WidgetKind::SearchField {
                UITextFieldViewMode::Always
            } else {
                UITextFieldViewMode::WhileEditing
            });
            f.setSecureTextEntry(kind == WidgetKind::PasswordField);
            on::<UITextField>(&f, UIControlEvents::EditingChanged, move |f| {
                emit(UiEvent::TextChanged(
                    id,
                    f.text().map(|t| t.to_string()).unwrap_or_default(),
                ));
            });
            // Cet événement ferme aussi le clavier, sauf si l'application
            // donne le focus au champ suivant.
            on::<UITextField>(&f, UIControlEvents::EditingDidEndOnExit, move |_| {
                emit(UiEvent::Activated(id))
            });
            keyboard(&f, kind, KeyboardHint::default());
            Retained::into_super(Retained::into_super(f))
        }
        WidgetKind::Switch => {
            let s = UISwitch::new(mtm);
            on::<UISwitch>(&s, UIControlEvents::ValueChanged, move |s| {
                emit(UiEvent::Toggled(id, s.isOn()))
            });
            Retained::into_super(Retained::into_super(s))
        }
        WidgetKind::Slider => {
            let s = UISlider::new(mtm);
            on::<UISlider>(&s, UIControlEvents::ValueChanged, move |s| {
                let step = with(|b| b.look(id, |l| l.range))
                    .flatten()
                    .flatten()
                    .map_or(0.0, |r| r.2);
                let (min, v) = (s.minimumValue() as f64, s.value() as f64);
                let v = if step > 0.0 {
                    min + ((v - min) / step).round() * step
                } else {
                    v
                };
                emit(UiEvent::ValueChanged(id, v.min(s.maximumValue() as f64)));
            });
            Retained::into_super(Retained::into_super(s))
        }
        WidgetKind::NumberField => {
            let n = Number::new(mtm, id);
            let v = retain::<UIView>(&n.stack);
            parts = Parts::Number(n);
            v
        }
        WidgetKind::Segmented => {
            let s = UISegmentedControl::new(mtm);
            on::<UISegmentedControl>(&s, UIControlEvents::ValueChanged, move |s| {
                emit(UiEvent::SelectionChanged(
                    id,
                    usize::try_from(s.selectedSegmentIndex()).ok(),
                ));
            });
            Retained::into_super(Retained::into_super(s))
        }
        WidgetKind::DatePicker => {
            let p = UIDatePicker::new(mtm);
            p.setDatePickerMode(UIDatePickerMode::Date);
            p.setPreferredDatePickerStyle(UIDatePickerStyle::Compact);
            on::<UIDatePicker>(&p, UIControlEvents::ValueChanged, move |p| {
                let units = NSCalendarUnit::Year | NSCalendarUnit::Month | NSCalendarUnit::Day;
                let d = NSCalendar::currentCalendar().components_fromDate(units, &p.date());
                emit(UiEvent::DateChanged(
                    id,
                    Some((d.year() as i32, d.month() as u32, d.day() as u32)),
                ));
            });
            Retained::into_super(Retained::into_super(p))
        }
        WidgetKind::ProgressBar => Retained::into_super(UIProgressView::new(mtm)),
        WidgetKind::Spinner => {
            let s = UIActivityIndicatorView::initWithActivityIndicatorStyle(
                UIActivityIndicatorView::alloc(mtm),
                UIActivityIndicatorViewStyle::Medium,
            );
            s.startAnimating();
            Retained::into_super(s)
        }
        WidgetKind::Icon | WidgetKind::Image => {
            let i = UIImageView::new(mtm);
            i.setContentMode(if kind == WidgetKind::Icon {
                UIViewContentMode::Center
            } else {
                UIViewContentMode::ScaleAspectFit
            });
            Retained::into_super(i)
        }
        WidgetKind::ItemList | WidgetKind::Tree => {
            let tree = Rc::new(TreeState::default());
            let is_tree = kind == WidgetKind::Tree;
            let (a, b) = (tree.clone(), tree.clone());
            let rows = Rows::new(
                mtm,
                id,
                move |i| {
                    emit(if is_tree {
                        a.clicked(id, i)
                    } else {
                        UiEvent::SelectionChanged(id, Some(i))
                    })
                },
                move |i| {
                    if let Some(e) = b.toggle(id, i) {
                        with(|k| k.refresh_tree(id));
                        emit(e);
                    }
                },
            );
            let table = rows.table();
            parts = Parts::Rows {
                table: table.clone(),
                rows,
                tree,
            };
            Retained::into_super(Retained::into_super(table))
        }
        WidgetKind::TabView => {
            let t = Rc::new(Tabs::new(mtm));
            let v = t.root.clone();
            parts = Parts::Tabs(t);
            v
        }
        WidgetKind::Expander => {
            let x = Rc::new(Expander::new(mtm, id));
            let v = x.root.clone();
            parts = Parts::Expander(x);
            v
        }
        WidgetKind::InfoBar => {
            let i = Rc::new(Info::new(mtm, id));
            let v = i.root.clone();
            parts = Parts::Info(i);
            v
        }
        WidgetKind::Canvas => {
            let c = Canvas::new(mtm, id);
            let d = Delegate::new(mtm, id);
            d.add_context_menu(&c);
            delegate = Some(d);
            c.start();
            Retained::into_super(c)
        }
    };
    let e = Entry {
        kind,
        view,
        parts,
        look: Look::default(),
        parent: None,
        children: Vec::new(),
        delegate,
        keep,
        enabled: true,
        context_menu: None,
        labelled_by: None,
        animated: false,
        page: 0,
        transition: StackTransition::Platform,
    };
    refresh(&e, id);
    e
}

/// Fond d'un champ de saisie.
fn frame_field(v: &UIView, on: bool) {
    v.layer().setCornerRadius(if on { 10.0 } else { 0.0 });
    v.setBackgroundColor(Some(&*if on {
        UIColor::tertiarySystemFillColor()
    } else {
        UIColor::clearColor()
    }));
}

pub fn framed(e: &Entry, on: bool) -> bool {
    if e.kind == WidgetKind::TextEdit {
        frame_field(&e.view, on);
    }
    e.kind == WidgetKind::TextEdit
}

pub fn keyboard(f: &UITextField, kind: WidgetKind, hint: KeyboardHint) {
    let input = match hint.input {
        KeyboardInput::Number => UIKeyboardType::NumberPad,
        KeyboardInput::Decimal => UIKeyboardType::NumbersAndPunctuation,
        KeyboardInput::Phone => UIKeyboardType::PhonePad,
        KeyboardInput::Email => UIKeyboardType::EmailAddress,
        KeyboardInput::Url => UIKeyboardType::URL,
        _ => UIKeyboardType::Default,
    };
    let return_key = match hint.return_key {
        ReturnKey::Done => UIReturnKeyType::Done,
        ReturnKey::Next => UIReturnKeyType::Next,
        ReturnKey::Go => UIReturnKeyType::Go,
        ReturnKey::Search => UIReturnKeyType::Search,
        ReturnKey::Send => UIReturnKeyType::Send,
        _ if kind == WidgetKind::SearchField => UIReturnKeyType::Search,
        _ => UIReturnKeyType::Default,
    };
    let plain = !matches!(hint.input, KeyboardInput::Email | KeyboardInput::Url);
    let capitals = if plain {
        UITextAutocapitalizationType::Sentences
    } else {
        UITextAutocapitalizationType::None
    };
    let correction = if plain {
        UITextAutocorrectionType::Default
    } else {
        UITextAutocorrectionType::No
    };
    style::input_trait(f, sel!(setKeyboardType:), input.0);
    style::input_trait(f, sel!(setReturnKeyType:), return_key.0);
    style::input_trait(f, sel!(setAutocapitalizationType:), capitals.0);
    style::input_trait(f, sel!(setAutocorrectionType:), correction.0);
}

/// Vue qui prend le focus.
pub fn focus_view(e: &Entry) -> Retained<UIView> {
    match &e.parts {
        Parts::Number(n) => retain::<UIView>(&n.field),
        _ => e.view.clone(),
    }
}

pub fn raw_touch(e: &mut Entry, id: WidgetId, on: bool) {
    let old = e.view.gestureRecognizers();
    for g in old
        .iter()
        .flat_map(|l| l.iter())
        .filter(|g| g.downcast_ref::<Touches>().is_some())
    {
        e.view.removeGestureRecognizer(&g);
    }
    if on {
        e.view.addGestureRecognizer(&Touches::new(e.view.mtm(), id));
        e.view.setUserInteractionEnabled(true);
        e.view.setMultipleTouchEnabled(true);
    }
    if let Some(c) = e.view.downcast_ref::<Canvas>() {
        c.set_raw_touch(on);
    }
}

// ── Taille naturelle ────────────────────────────────────────────────────

fn icon_side(l: &Look) -> f64 {
    l.icon_size.unwrap_or(20) as f64
}

pub fn measure(e: &Entry, room: Size) -> Size {
    let v = &e.view;
    // UIKit n'aime pas l'infini.
    let limit = |x: f64| x.min(100_000.0);
    let fit = || v.sizeThatFits(CGSize::new(limit(room.w), limit(room.h)));
    let up = |s: CGSize| Size::new(s.width.ceil(), s.height.ceil());
    match e.kind {
        WidgetKind::Badge => {
            let s = up(fit());
            Size::new((s.w + 16.0).max(s.h + 6.0), s.h + 6.0)
        }
        WidgetKind::Button | WidgetKind::CheckBox | WidgetKind::ComboBox => {
            let s = up(fit());
            // Une cible tactile fait 44 points ; 32 pour les boutons serrés.
            let min = if e.look.compact { 32.0 } else { 44.0 };
            Size::new(s.w.max(min), s.h.max(min))
        }
        WidgetKind::LineEdit | WidgetKind::PasswordField | WidgetKind::SearchField => {
            Size::new(200.0, up(fit()).h.max(44.0))
        }
        WidgetKind::TextEdit => Size::new(200.0, 96.0),
        WidgetKind::Slider | WidgetKind::ProgressBar => Size::new(120.0, up(fit()).h),
        WidgetKind::Separator => Size::new(0.5, 0.5),
        WidgetKind::Switch | WidgetKind::Segmented | WidgetKind::Spinner => {
            up(v.intrinsicContentSize())
        }
        WidgetKind::DatePicker => up(v.systemLayoutSizeFittingSize(CGSize::ZERO)),
        WidgetKind::NumberField => Size::new(180.0, 44.0),
        WidgetKind::ItemList | WidgetKind::Tree => match &e.parts {
            Parts::Rows { rows, .. } => Size::new(200.0, rows.height()),
            _ => Size::default(),
        },
        // Un carré fixe, image centrée : les textes voisins restent alignés
        // quel que soit le symbole.
        WidgetKind::Icon => {
            let side = if e.look.icon.is_some() {
                icon_side(&e.look)
            } else {
                0.0
            };
            Size::new(side, side)
        }
        WidgetKind::Image => {
            let Some(image) = v.downcast_ref::<UIImageView>().and_then(|i| i.image()) else {
                return Size::default();
            };
            // SAFETY : simple lecture.
            let s = unsafe { image.size() };
            let k = if s.width > room.w {
                room.w / s.width
            } else {
                1.0
            };
            Size::new(s.width * k, s.height * k)
        }
        WidgetKind::InfoBar => {
            let s = v
                .systemLayoutSizeFittingSize_withHorizontalFittingPriority_verticalFittingPriority(
                    CGSize::new(limit(room.w).min(2000.0), 0.0),
                    999.0,
                    50.0,
                );
            up(s)
        }
        WidgetKind::Canvas => Size::default(),
        _ => up(fit()),
    }
}

/// Après la pose : ce que chaque type place lui-même.
pub fn placed(e: &Entry, size: CGSize) {
    match &e.parts {
        Parts::Tabs(t) => t.placed(size),
        Parts::Expander(x) => x.header.setFrame(CGRect::new(
            CGPoint::ZERO,
            CGSize::new(size.width, x.height()),
        )),
        _ => {}
    }
    if e.kind == WidgetKind::Badge {
        e.view.layer().setCornerRadius(size.height / 2.0);
    }
}

/// Transition d'une page qui vient d'être montrée.
pub fn appear(v: &UIView, kind: StackTransition, rtl: bool) {
    let mtm = v.mtm();
    if kind == StackTransition::None || UIAccessibilityIsReduceMotionEnabled() {
        return;
    }
    let from = match kind {
        StackTransition::SlideForward => 1.0,
        StackTransition::SlideBack => -1.0,
        _ => 0.0,
    } * if rtl { -1.0 } else { 1.0 };
    let (view, alpha) = (retain(v), v.alpha());
    let rest = v.transform();
    v.setAlpha(0.0);
    v.setTransform(CGAffineTransform {
        tx: rest.tx + from * v.bounds().size.width * 0.25,
        ..rest
    });
    let block = RcBlock::new(move || {
        view.setAlpha(alpha);
        view.setTransform(rest);
    });
    UIView::animateWithDuration_animations(0.25, &block, mtm);
}

// ── Apparence ───────────────────────────────────────────────────────────

/// Applique [`Look`] à la vue.
pub fn refresh(e: &Entry, id: WidgetId) {
    let l = &e.look;
    let own = l.foreground.map(style::color);
    let toned = |default: Tone| {
        own.clone()
            .unwrap_or_else(|| style::tone(l.tone.unwrap_or(default)))
    };
    match e.kind {
        WidgetKind::Label => {
            let Some(t) = e.view.downcast_ref::<UILabel>() else {
                return;
            };
            style::ink(
                t,
                &style::font(l.text_style.unwrap_or(TextStyle::Body)),
                &toned(Tone::Neutral),
            );
        }
        WidgetKind::Badge => {
            let Some(t) = e.view.downcast_ref::<UILabel>() else {
                return;
            };
            style::ink(t, &style::font(TextStyle::Caption), &toned(Tone::Neutral));
            let base = l.background.map_or_else(
                || style::tone(l.tone.unwrap_or(Tone::Dim)).colorWithAlphaComponent(0.16),
                style::color,
            );
            t.setBackgroundColor(Some(&base));
        }
        WidgetKind::RichText => {
            let Some(t) = e.view.downcast_ref::<UITextView>() else {
                return;
            };
            t.setAttributedText(Some(&style::rich(
                &l.spans,
                &style::font(l.text_style.unwrap_or(TextStyle::Body)),
                &toned(Tone::Neutral),
            )));
        }
        WidgetKind::TextEdit => {
            let Some(t) = e.view.downcast_ref::<UITextView>() else {
                return;
            };
            t.setFont(Some(&style::font(l.text_style.unwrap_or(TextStyle::Body))));
            t.setTextColor(Some(&toned(Tone::Neutral)));
        }
        WidgetKind::Icon => {
            let Some(i) = e.view.downcast_ref::<UIImageView>() else {
                return;
            };
            i.setImage(
                l.icon
                    .and_then(|k| style::boxed_icon(k, icon_side(l)))
                    .as_deref(),
            );
            style::tint(i, &toned(Tone::Neutral));
        }
        WidgetKind::ProgressBar => style::tint(&e.view, &toned(Tone::Accent)),
        WidgetKind::Button => button(e, id),
        WidgetKind::CheckBox => check(e),
        WidgetKind::Card => {
            let layer = e.view.layer();
            layer.setCornerRadius(l.radius.map_or(16.0, f64::from));
            let fill = l
                .background
                .or(l.tint)
                .map_or_else(UIColor::secondarySystemBackgroundColor, style::color);
            e.view.setBackgroundColor(Some(&fill));
        }
        _ => {}
    }
    if e.kind != WidgetKind::Button
        && !matches!(
            e.kind,
            WidgetKind::Card | WidgetKind::Badge | WidgetKind::Window
        )
    {
        if let Some(c) = l.background {
            e.view.setBackgroundColor(Some(&style::color(c)));
        }
        if let Some(r) = l.radius {
            e.view.layer().setCornerRadius(r as f64);
        }
    }
    if let Some((c, w)) = l.border {
        let layer = e.view.layer();
        layer.setBorderWidth(w as f64);
        // SAFETY : simple lecture.
        layer.setBorderColor(Some(&*unsafe { style::color(c).CGColor() }));
    }
}

fn button(e: &Entry, id: WidgetId) {
    let Some(b) = e.view.downcast_ref::<UIButton>() else {
        return;
    };
    let (l, mtm) = (&e.look, b.mtm());
    // Liquid Glass : à partir d'iOS 26.
    let glass = objc2::available!(ios = 26.0);
    let mut style = l.button;
    if l.checked && !matches!(style, ButtonStyle::Accent) {
        style = ButtonStyle::Tonal;
    }
    let c = match style {
        ButtonStyle::Accent | ButtonStyle::Destructive => {
            UIButtonConfiguration::filledButtonConfiguration(mtm)
        }
        ButtonStyle::Tonal => UIButtonConfiguration::tintedButtonConfiguration(mtm),
        ButtonStyle::Flat | ButtonStyle::Link => {
            UIButtonConfiguration::plainButtonConfiguration(mtm)
        }
        ButtonStyle::Glass if glass => UIButtonConfiguration::glassButtonConfiguration(mtm),
        _ => UIButtonConfiguration::grayButtonConfiguration(mtm),
    };
    match style {
        ButtonStyle::Accent | ButtonStyle::Tonal => {
            c.setBaseBackgroundColor(Some(&style::accent()))
        }
        ButtonStyle::Destructive => c.setBaseBackgroundColor(Some(&UIColor::systemRedColor())),
        ButtonStyle::Flat | ButtonStyle::Standard => {
            c.setBaseForegroundColor(Some(&UIColor::labelColor()))
        }
        _ => {}
    }
    if let Some(f) = l
        .foreground
        .map(style::color)
        .or_else(|| l.tone.filter(|t| *t != Tone::Neutral).map(style::tone))
    {
        c.setBaseForegroundColor(Some(&f));
    }
    if let Some(f) = l.background.or(l.tint) {
        c.background().setBackgroundColor(Some(&style::color(f)));
    }
    if let Some(r) = l.radius {
        c.setCornerStyle(UIButtonConfigurationCornerStyle::Fixed);
        c.background().setCornerRadius(r as f64);
    } else {
        c.setCornerStyle(UIButtonConfigurationCornerStyle::Capsule);
    }
    let bare = l.text.is_empty();
    if !bare {
        let font = style::font(l.text_style.unwrap_or(
            if matches!(style, ButtonStyle::Flat | ButtonStyle::Link) {
                TextStyle::Body
            } else {
                TextStyle::Strong
            },
        ));
        // SAFETY : la valeur est une police, comme attendu par l'attribut.
        let title = unsafe {
            let attrs = objc2_foundation::NSDictionary::from_slices(
                &[NSFontAttributeName],
                &[AsRef::<objc2::runtime::AnyObject>::as_ref(&*font)],
            );
            objc2_foundation::NSAttributedString::initWithString_attributes(
                objc2::AnyThread::alloc(),
                &ns(&l.text),
                Some(&attrs),
            )
        };
        c.setAttributedTitle(Some(&title));
        c.setTitleLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    }
    c.setImage(
        l.icon
            .and_then(|k| icon(k, l.icon_size.map_or(17.0, f64::from)))
            .as_deref(),
    );
    c.setImagePadding(if bare { 0.0 } else { 8.0 });
    let (v, h) = if l.compact {
        (4.0, 10.0)
    } else {
        (10.0, if bare { 10.0 } else { 16.0 })
    };
    c.setContentInsets(NSDirectionalEdgeInsets {
        top: v,
        leading: h,
        bottom: v,
        trailing: h,
    });
    b.setConfiguration(Some(&c));
    if style == ButtonStyle::Flat && !bare {
        b.setContentHorizontalAlignment(UIControlContentHorizontalAlignment::Leading);
    }
    b.setMenu(
        l.menu
            .as_ref()
            .map(|m| menus::native(mtm, id, m))
            .as_deref(),
    );
    b.setShowsMenuAsPrimaryAction(l.menu.is_some());
    b.setSelected(l.checked);
}

/// iOS n'a pas de case à cocher : un bouton, avec les symboles des listes de
/// tâches du système.
fn check(e: &Entry) {
    let Some(b) = e.view.downcast_ref::<UIButton>() else {
        return;
    };
    let (l, mtm) = (&e.look, b.mtm());
    let c = UIButtonConfiguration::plainButtonConfiguration(mtm);
    c.setBaseForegroundColor(Some(&UIColor::labelColor()));
    c.setTitle(Some(&ns(&l.text)));
    let color = if l.checked {
        style::accent()
    } else {
        UIColor::secondaryLabelColor()
    };
    let image = symbol(if l.checked {
        "checkmark.circle.fill"
    } else {
        "circle"
    });
    c.setImage(
        image
            .map(|i| {
                i.imageWithTintColor_renderingMode(&color, UIImageRenderingMode::AlwaysOriginal)
            })
            .as_deref(),
    );
    c.setImagePadding(10.0);
    c.setContentInsets(NSDirectionalEdgeInsets {
        top: 8.0,
        leading: 0.0,
        bottom: 8.0,
        trailing: 8.0,
    });
    b.setConfiguration(Some(&c));
    b.setContentHorizontalAlignment(UIControlContentHorizontalAlignment::Leading);
    // VoiceOver annonce « coché » ou « non coché ».
    b.setAccessibilityValue(
        Some(&ns(&if l.checked {
            label("coché", "checked")
        } else {
            label("non coché", "not checked")
        })),
        mtm,
    );
}

/// Choix d'une liste déroulante : un menu natif où l'entrée choisie est
/// cochée et devient le titre du bouton.
pub fn combo(e: &Entry, id: WidgetId) {
    let (Parts::Combo { items, selected }, Some(b)) = (&e.parts, e.view.downcast_ref::<UIButton>())
    else {
        return;
    };
    let mtm = b.mtm();
    let actions: Vec<Retained<UIMenuElement>> = items
        .borrow()
        .iter()
        .enumerate()
        .map(|(i, title)| {
            let current = selected.clone();
            let a = menus::plain(mtm, title, None, move || {
                if current.replace(Some(i)) != Some(i) {
                    emit(UiEvent::SelectionChanged(id, Some(i)));
                }
            });
            if selected.get() == Some(i) {
                a.setState(UIMenuElementState::On);
            }
            Retained::into_super(a)
        })
        .collect();
    b.setMenu(Some(&UIMenu::menuWithTitle_children(
        &ns(""),
        &NSArray::from_retained_slice(&actions),
        mtm,
    )));
}

// ── Arborescence ────────────────────────────────────────────────────────

#[derive(Default)]
pub struct TreeState {
    pub items: RefCell<Vec<TreeItem>>,
    /// Indices dans `items` des lignes visibles.
    lines: RefCell<Vec<usize>>,
    pub selected: Cell<Option<u64>>,
}

impl TreeState {
    /// Lignes visibles, à plat.
    pub fn rows(&self) -> Vec<Row> {
        let items = self.items.borrow();
        let mut children: std::collections::HashMap<Option<u64>, Vec<usize>> = Default::default();
        for (i, it) in items.iter().enumerate() {
            children.entry(it.parent).or_default().push(i);
        }
        let mut lines = Vec::new();
        let mut rows = Vec::new();
        // Pile explicite : la profondeur vient de l'application.
        let mut stack: Vec<(usize, u32)> = children
            .get(&None)
            .into_iter()
            .flatten()
            .rev()
            .map(|i| (*i, 0))
            .collect();
        while let Some((i, level)) = stack.pop() {
            let it = &items[i];
            let below = children.get(&Some(it.id));
            lines.push(i);
            rows.push(Row {
                title: it.title.clone(),
                subtitle: it.subtitle.clone(),
                icon: it.icon,
                icon_color: None,
                indent: level,
                badge: it.badge.clone(),
                open: below.map(|_| it.expanded),
            });
            if it.expanded {
                stack.extend(below.into_iter().flatten().rev().map(|c| (*c, level + 1)));
            }
        }
        *self.lines.borrow_mut() = lines;
        rows
    }

    pub fn selected_row(&self) -> Option<usize> {
        let (id, items) = (self.selected.get()?, self.items.borrow());
        self.lines.borrow().iter().position(|i| items[*i].id == id)
    }

    fn at(&self, row: usize) -> Option<usize> {
        self.lines.borrow().get(row).copied()
    }

    /// Premier toucher : sélection ; toucher de l'élément choisi : ouverture.
    fn clicked(&self, id: WidgetId, row: usize) -> UiEvent {
        let item = self.at(row).map(|i| self.items.borrow()[i].id);
        match item {
            Some(i) if self.selected.get() == Some(i) => UiEvent::TreeActivated(id, i),
            _ => {
                self.selected.set(item);
                UiEvent::TreeSelected(id, item)
            }
        }
    }

    fn toggle(&self, id: WidgetId, row: usize) -> Option<UiEvent> {
        let i = self.at(row)?;
        let it = &mut self.items.borrow_mut()[i];
        it.expanded = !it.expanded;
        Some(UiEvent::TreeExpanded {
            id,
            item: it.id,
            expanded: it.expanded,
        })
    }
}

// ── Champ numérique ─────────────────────────────────────────────────────

pub struct Number {
    id: WidgetId,
    pub stack: Retained<UIStackView>,
    pub field: Retained<UITextField>,
    pub stepper: Retained<UIStepper>,
    digits: Cell<u32>,
}

impl Number {
    fn new(mtm: MainThreadMarker, id: WidgetId) -> Rc<Self> {
        let field = UITextField::new(mtm);
        field.setFont(Some(&style::font(TextStyle::Body)));
        field.setTextAlignment(NSTextAlignment::Center);
        style::input_trait(
            &field,
            sel!(setKeyboardType:),
            UIKeyboardType::NumbersAndPunctuation.0,
        );
        style::input_trait(&field, sel!(setReturnKeyType:), UIReturnKeyType::Done.0);
        frame_field(&field, true);
        let stepper = UIStepper::new(mtm);
        let stack = UIStackView::new(mtm);
        stack.setSpacing(12.0);
        stack.setAlignment(UIStackViewAlignment::Center);
        stack.addArrangedSubview(&field);
        stack.addArrangedSubview(&stepper);
        field
            .heightAnchor()
            .constraintEqualToConstant(40.0)
            .setActive(true);
        let n = Rc::new(Self {
            id,
            stack,
            field,
            stepper,
            digits: Cell::new(0),
        });
        let w = Rc::downgrade(&n);
        on::<UIStepper>(&n.stepper, UIControlEvents::ValueChanged, move |s| {
            if let Some(n) = w.upgrade() {
                n.show();
                emit(UiEvent::ValueChanged(id, s.value()));
            }
        });
        // Valider à la fin de la saisie : « 1 » est un début légitime de
        // « 12 » même si le minimum est 5.
        let w = Rc::downgrade(&n);
        on::<UITextField>(&n.field, UIControlEvents::EditingDidEnd, move |_| {
            if let Some(n) = w.upgrade() {
                n.typed();
            }
        });
        on::<UITextField>(&n.field, UIControlEvents::EditingDidEndOnExit, |_| {});
        n.show();
        n
    }

    fn typed(&self) {
        let text = self.field.text().map(|t| t.to_string()).unwrap_or_default();
        if let Ok(v) = text.trim().replace(',', ".").parse::<f64>() {
            let old = self.stepper.value();
            // `UIStepper` borne la valeur lui-même.
            self.stepper.setValue(v);
            if self.stepper.value() != old {
                emit(UiEvent::ValueChanged(self.id, self.stepper.value()));
            }
        }
        self.show();
    }

    fn show(&self) {
        let s = format!("{:.*}", self.digits.get() as usize, self.stepper.value());
        self.field.setText(Some(&ns(&s)));
    }

    pub fn set(&self, prop: &Prop) -> bool {
        match prop {
            Prop::Value(v) => self.stepper.setValue(*v),
            Prop::Digits(d) => self.digits.set(*d),
            Prop::Range { min, max, step } => {
                self.stepper.setMinimumValue(*min);
                self.stepper.setMaximumValue(max.max(*min));
                self.stepper
                    .setStepValue(if *step > 0.0 { *step } else { 1.0 });
            }
            _ => return false,
        }
        self.show();
        true
    }
}

// ── Onglets ─────────────────────────────────────────────────────────────

/// Hauteur de la bande d'onglets.
pub const TABS: f64 = 44.0;

pub struct Tabs {
    pub root: Retained<UIView>,
    bar: Retained<UIScrollView>,
    strip: Retained<UIStackView>,
    line: Retained<UIView>,
    pub items: RefCell<Vec<TabItem>>,
}

impl Tabs {
    fn new(mtm: MainThreadMarker) -> Self {
        let root = UIView::new(mtm);
        let bar = UIScrollView::new(mtm);
        bar.setShowsHorizontalScrollIndicator(false);
        let strip = UIStackView::new(mtm);
        strip.setSpacing(4.0);
        bar.addSubview(&strip);
        let line = UIView::new(mtm);
        line.setBackgroundColor(Some(&UIColor::separatorColor()));
        root.addSubview(&bar);
        root.addSubview(&line);
        Self {
            root,
            bar,
            strip,
            line,
            items: RefCell::default(),
        }
    }

    pub fn refresh(&self, id: WidgetId, current: usize) {
        let mtm = self.root.mtm();
        for v in self.strip.arrangedSubviews().iter() {
            v.removeFromSuperview();
        }
        for (i, t) in self.items.borrow().iter().enumerate() {
            let on_page = i == current;
            let c = if on_page {
                UIButtonConfiguration::tintedButtonConfiguration(mtm)
            } else {
                UIButtonConfiguration::plainButtonConfiguration(mtm)
            };
            c.setTitle(Some(&ns(&if t.modified {
                format!("• {}", t.title)
            } else {
                t.title.clone()
            })));
            c.setImage(t.icon.and_then(|k| icon(k, 14.0)).as_deref());
            c.setImagePadding(6.0);
            if !on_page {
                c.setBaseForegroundColor(Some(&UIColor::secondaryLabelColor()));
            }
            let b = UIButton::buttonWithConfiguration_primaryAction(&c, None);
            b.setSelected(on_page);
            on::<UIButton>(&b, UIControlEvents::TouchUpInside, move |_| {
                if with(|k| k.show_page(id, i)) == Some(true) {
                    emit(UiEvent::SelectionChanged(id, Some(i)));
                }
            });
            self.strip.addArrangedSubview(&b);
            if t.closable {
                let x = UIButton::buttonWithConfiguration_primaryAction(
                    &UIButtonConfiguration::plainButtonConfiguration(mtm),
                    None,
                );
                x.setImage_forState(
                    icon(StandardIcon::Close, 11.0).as_deref(),
                    UIControlState::Normal,
                );
                x.setAccessibilityLabel(
                    Some(&ns(&format!("{} {}", label("Fermer", "Close"), t.title))),
                    mtm,
                );
                on::<UIButton>(&x, UIControlEvents::TouchUpInside, move |_| {
                    emit(UiEvent::TabCloseRequested(id, i))
                });
                self.strip.addArrangedSubview(&x);
            }
        }
        self.placed(self.root.bounds().size);
    }

    fn placed(&self, size: CGSize) {
        self.bar
            .setFrame(CGRect::new(CGPoint::ZERO, CGSize::new(size.width, TABS)));
        let w = self.strip.systemLayoutSizeFittingSize(CGSize::ZERO).width;
        self.strip
            .setFrame(CGRect::new(CGPoint::ZERO, CGSize::new(w, TABS)));
        self.bar.setContentSize(CGSize::new(w, TABS));
        self.line.setFrame(CGRect::new(
            CGPoint::new(0.0, TABS - 0.5),
            CGSize::new(size.width, 0.5),
        ));
    }
}

// ── Section repliable ───────────────────────────────────────────────────

pub struct Expander {
    pub root: Retained<UIView>,
    pub header: Retained<UIButton>,
    title: RefCell<String>,
    subtitle: RefCell<String>,
    pub open: Cell<bool>,
}

impl Expander {
    fn new(mtm: MainThreadMarker, id: WidgetId) -> Self {
        let root = UIView::new(mtm);
        root.layer().setCornerRadius(12.0);
        root.setClipsToBounds(true);
        root.setBackgroundColor(Some(&UIColor::secondarySystemBackgroundColor()));
        let header = UIButton::buttonWithType(UIButtonType::Custom, mtm);
        on::<UIButton>(&header, UIControlEvents::TouchUpInside, move |_| {
            if let Some(open) = with(|b| b.flip(id)).flatten() {
                emit(UiEvent::Toggled(id, open));
            }
        });
        root.addSubview(&header);
        let x = Self {
            root,
            header,
            title: RefCell::default(),
            subtitle: RefCell::default(),
            open: Cell::new(false),
        };
        x.refresh();
        x
    }

    pub fn height(&self) -> f64 {
        UIFontMetrics::defaultMetrics().scaledValueForValue(if self.subtitle.borrow().is_empty() {
            48.0
        } else {
            64.0
        })
    }

    pub fn set(&self, prop: &Prop) -> bool {
        match prop {
            Prop::Title(t) => *self.title.borrow_mut() = t.clone(),
            Prop::Subtitle(t) => *self.subtitle.borrow_mut() = t.clone(),
            Prop::Expanded(on) => self.open.set(*on),
            _ => return false,
        }
        self.refresh();
        true
    }

    pub fn refresh(&self) {
        let mtm = self.root.mtm();
        let c = UIButtonConfiguration::plainButtonConfiguration(mtm);
        c.setBaseForegroundColor(Some(&UIColor::labelColor()));
        c.setTitle(Some(&ns(&self.title.borrow())));
        let sub = self.subtitle.borrow();
        c.setSubtitle((!sub.is_empty()).then(|| ns(&sub)).as_deref());
        c.setImage(
            symbol(if self.open.get() {
                "chevron.up"
            } else {
                "chevron.down"
            })
            .as_deref(),
        );
        c.setImagePlacement(NSDirectionalRectEdge::Trailing);
        c.setImagePadding(12.0);
        c.setContentInsets(NSDirectionalEdgeInsets {
            top: 8.0,
            leading: 16.0,
            bottom: 8.0,
            trailing: 16.0,
        });
        self.header.setConfiguration(Some(&c));
        self.header
            .setContentHorizontalAlignment(UIControlContentHorizontalAlignment::Fill);
        let state: Retained<NSString> = ns(&if self.open.get() {
            label("déplié", "expanded")
        } else {
            label("replié", "collapsed")
        });
        self.header.setAccessibilityValue(Some(&state), mtm);
    }
}

// ── Bandeau de message ──────────────────────────────────────────────────

pub struct Info {
    pub root: Retained<UIView>,
    icon: Retained<UIImageView>,
    title: Retained<UILabel>,
    text: Retained<UILabel>,
    action: Retained<UIButton>,
    close: Retained<UIButton>,
    action_id: Rc<RefCell<String>>,
}

impl Info {
    fn new(mtm: MainThreadMarker, id: WidgetId) -> Self {
        let root = UIView::new(mtm);
        root.layer().setCornerRadius(12.0);
        let icon = UIImageView::new(mtm);
        icon.setContentHuggingPriority_forAxis(1000.0, UILayoutConstraintAxis::Horizontal);
        let texts = UIStackView::new(mtm);
        texts.setAxis(UILayoutConstraintAxis::Vertical);
        texts.setSpacing(2.0);
        let make = |s: TextStyle| {
            let l = UILabel::new(mtm);
            style::ink(&l, &style::font(s), &UIColor::labelColor());
            l.setNumberOfLines(0);
            l.setHidden(true);
            texts.addArrangedSubview(&l);
            l
        };
        let (title, text) = (make(TextStyle::Strong), make(TextStyle::Body));
        let tap = |b: &UIButton, f: Box<dyn Fn()>| {
            on::<UIButton>(b, UIControlEvents::TouchUpInside, move |_| f())
        };
        let action_id: Rc<RefCell<String>> = Rc::default();
        let action = UIButton::buttonWithType(UIButtonType::System, mtm);
        let name = action_id.clone();
        tap(
            &action,
            Box::new(move || emit(UiEvent::DialogResponse(id, name.borrow().clone()))),
        );
        action.setHidden(true);
        let close = UIButton::buttonWithType(UIButtonType::System, mtm);
        close.setImage_forState(symbol("xmark").as_deref(), UIControlState::Normal);
        close.setAccessibilityLabel(Some(&ns(&label("Fermer", "Close"))), mtm);
        tap(&close, Box::new(move || emit(UiEvent::CloseRequested(id))));
        close.setHidden(true);
        for b in [&action, &close] {
            b.setContentHuggingPriority_forAxis(1000.0, UILayoutConstraintAxis::Horizontal);
        }
        let row = UIStackView::new(mtm);
        row.setSpacing(12.0);
        row.setAlignment(UIStackViewAlignment::Center);
        row.addArrangedSubview(&icon);
        row.addArrangedSubview(&texts);
        row.addArrangedSubview(&action);
        row.addArrangedSubview(&close);
        row.setTranslatesAutoresizingMaskIntoConstraints(false);
        root.addSubview(&row);
        for c in [
            row.leadingAnchor()
                .constraintEqualToAnchor_constant(&root.leadingAnchor(), 16.0),
            root.trailingAnchor()
                .constraintEqualToAnchor_constant(&row.trailingAnchor(), 16.0),
            row.topAnchor()
                .constraintEqualToAnchor_constant(&root.topAnchor(), 12.0),
            root.bottomAnchor()
                .constraintEqualToAnchor_constant(&row.bottomAnchor(), 12.0),
        ] {
            // Cède avant que la vue ait sa taille, sans avertissement d'UIKit.
            c.setPriority(999.0);
            c.setActive(true);
        }
        let info = Self {
            root,
            icon,
            title,
            text,
            action,
            close,
            action_id,
        };
        info.tone(Tone::Accent);
        info
    }

    fn tone(&self, t: Tone) {
        let t = if t == Tone::Neutral { Tone::Accent } else { t };
        let name = match t {
            Tone::Success => "checkmark.circle.fill",
            Tone::Warning => "exclamationmark.triangle.fill",
            Tone::Error => "xmark.octagon.fill",
            _ => "info.circle.fill",
        };
        self.icon.setImage(symbol(name).as_deref());
        style::tint(&self.icon, &style::tone(t));
        self.root
            .setBackgroundColor(Some(&style::tone(t).colorWithAlphaComponent(0.14)));
    }

    pub fn set(&self, prop: &Prop) -> bool {
        let show = |l: &UILabel, s: &str| {
            l.setText(Some(&ns(s)));
            l.setHidden(s.is_empty());
        };
        match prop {
            Prop::Title(t) => show(&self.title, t),
            Prop::Text(t) | Prop::Subtitle(t) => show(&self.text, t),
            Prop::Tone(t) => self.tone(*t),
            Prop::Closable(on) => self.close.setHidden(!on),
            Prop::InfoAction(a) => {
                self.action.setHidden(a.is_none());
                if let Some((id, title)) = a {
                    *self.action_id.borrow_mut() = id.clone();
                    self.action
                        .setTitle_forState(Some(&ns(title)), UIControlState::Normal);
                }
            }
            _ => return false,
        }
        true
    }
}
