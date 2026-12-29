//! Lignes d'une `UITableView` : listes, arborescences et navigation.

use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSIndexPath, NSInteger};
use objc2_ui_kit::*;

use nativeui_platform::{Color, StandardIcon, Tone, WidgetId};

use super::style::{self, ns};
use super::{classes, menus};

#[derive(Clone, Default)]
pub struct Row {
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<StandardIcon>,
    pub icon_color: Option<Color>,
    pub indent: u32,
    pub badge: Option<(String, Tone)>,
    /// Élément repliable, ouvert ou non.
    pub open: Option<bool>,
}

pub struct Ivars {
    id: WidgetId,
    rows: RefCell<Vec<Row>>,
    compact: Cell<bool>,
    selected: Cell<Option<usize>>,
    on_select: Box<dyn Fn(usize)>,
    on_toggle: Box<dyn Fn(usize)>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "NativeUIRows"]
    #[ivars = Ivars]
    pub struct Rows;

    unsafe impl NSObjectProtocol for Rows {}

    unsafe impl UITableViewDataSource for Rows {
        #[unsafe(method(tableView:numberOfRowsInSection:))]
        fn count(&self, _t: &UITableView, _section: NSInteger) -> NSInteger {
            self.ivars().rows.borrow().len() as NSInteger
        }

        #[unsafe(method_id(tableView:cellForRowAtIndexPath:))]
        fn cell(&self, t: &UITableView, at: &NSIndexPath) -> Retained<UITableViewCell> {
            let name = ns("nativeui");
            let cell = t
                .dequeueReusableCellWithIdentifier(&name)
                .unwrap_or_else(|| {
                    UITableViewCell::initWithStyle_reuseIdentifier(
                        UITableViewCell::alloc(self.mtm()),
                        UITableViewCellStyle::Default,
                        Some(&name),
                    )
                });
            let i = at.row() as usize;
            if let Some(row) = self.ivars().rows.borrow().get(i) {
                self.fill(&cell, i, row);
            }
            cell
        }
    }

    unsafe impl UIScrollViewDelegate for Rows {}

    unsafe impl UITableViewDelegate for Rows {
        #[unsafe(method(tableView:didSelectRowAtIndexPath:))]
        fn did_select(&self, _t: &UITableView, at: &NSIndexPath) {
            let i = at.row() as usize;
            self.ivars().selected.set(Some(i));
            (self.ivars().on_select)(i);
        }

        #[unsafe(method_id(tableView:contextMenuConfigurationForRowAtIndexPath:point:))]
        fn context_menu(
            &self,
            _t: &UITableView,
            at: &NSIndexPath,
            point: CGPoint,
        ) -> Option<Retained<UIContextMenuConfiguration>> {
            menus::context(self.mtm(), self.ivars().id, Some(at.row() as usize), point)
        }
    }
);

impl Rows {
    pub fn new(
        mtm: MainThreadMarker,
        id: WidgetId,
        on_select: impl Fn(usize) + 'static,
        on_toggle: impl Fn(usize) + 'static,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            id,
            rows: RefCell::default(),
            compact: Cell::new(false),
            selected: Cell::new(None),
            on_select: Box::new(on_select),
            on_toggle: Box::new(on_toggle),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn fill(&self, cell: &UITableViewCell, i: usize, row: &Row) {
        let mtm = self.mtm();
        let c = UIListContentConfiguration::subtitleCellConfiguration(mtm);
        c.setText(Some(&ns(&row.title)));
        c.setSecondaryText(row.subtitle.as_deref().map(ns).as_deref());
        c.textProperties().setNumberOfLines(1);
        c.secondaryTextProperties().setNumberOfLines(1);
        c.secondaryTextProperties()
            .setColor(&UIColor::secondaryLabelColor());
        let compact = self.ivars().compact.get();
        c.setImage(
            row.icon
                .and_then(|k| style::icon(k, if compact { 15.0 } else { 20.0 }))
                .as_deref(),
        );
        c.imageProperties().setTintColor(Some(
            &row.icon_color
                .map_or_else(UIColor::secondaryLabelColor, style::color),
        ));
        let pad = if compact { 4.0 } else { 8.0 };
        c.setDirectionalLayoutMargins(NSDirectionalEdgeInsets {
            top: pad,
            leading: 16.0 + 20.0 * row.indent as f64,
            bottom: pad,
            trailing: 8.0,
        });
        cell.setContentConfiguration(Some(ProtocolObject::from_ref(&*c)));
        cell.setBackgroundColor(Some(&UIColor::clearColor()));
        cell.setAccessoryView(self.accessory(i, row).as_deref());
    }

    /// Pastille et chevron, côte à côte.
    fn accessory(&self, i: usize, row: &Row) -> Option<Retained<UIView>> {
        let mtm = self.mtm();
        let badge = row.badge.as_ref().map(|(text, tone)| {
            let l = UILabel::new(mtm);
            l.setText(Some(&ns(text)));
            style::ink(
                &l,
                &style::font(nativeui_platform::TextStyle::Caption),
                &style::tone(if *tone == Tone::Neutral {
                    Tone::Dim
                } else {
                    *tone
                }),
            );
            l.sizeToFit();
            l
        });
        let chevron = row.open.map(|open| {
            let b = UIButton::buttonWithType(UIButtonType::System, mtm);
            b.setImage_forState(
                style::symbol(if open {
                    "chevron.down"
                } else {
                    "chevron.forward"
                })
                .as_deref(),
                UIControlState::Normal,
            );
            b.setAccessibilityLabel(
                Some(&ns(&if open {
                    super::label("Replier", "Collapse")
                } else {
                    super::label("Déplier", "Expand")
                })),
                mtm,
            );
            b.setFrame(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(44.0, 44.0)));
            let source = objc2::rc::Weak::from_retained(&objc2::Message::retain(self));
            classes::on::<UIButton>(&b, UIControlEvents::TouchUpInside, move |_| {
                if let Some(s) = source.load() {
                    (s.ivars().on_toggle)(i);
                }
            });
            b
        });
        if badge.is_none() && chevron.is_none() {
            return None;
        }
        let v = UIView::new(mtm);
        let mut x = 0.0;
        let mut add = |view: &UIView| {
            let s = view.bounds().size;
            view.setFrame(CGRect::new(CGPoint::new(x, (44.0 - s.height) / 2.0), s));
            v.addSubview(view);
            x += s.width;
        };
        if let Some(b) = &badge {
            add(b);
        }
        if let Some(c) = &chevron {
            add(c);
        }
        v.setFrame(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(x, 44.0)));
        Some(v)
    }

    // ── Contenu ─────────────────────────────────────────────────────────

    pub fn table(&self) -> Retained<UITableView> {
        let mtm = self.mtm();
        let t = UITableView::initWithFrame_style(
            UITableView::alloc(mtm),
            CGRect::ZERO,
            UITableViewStyle::Plain,
        );
        t.setBackgroundColor(Some(&UIColor::clearColor()));
        t.setSeparatorStyle(UITableViewCellSeparatorStyle::None);
        // `dataSource` et `delegate` sont des références faibles : l'entrée du
        // widget retient la source.
        // SAFETY : voir ci-dessus.
        unsafe {
            t.setDataSource(Some(ProtocolObject::from_ref(self)));
            t.setDelegate(Some(ProtocolObject::from_ref(self)));
        }
        t.setRowHeight(self.row_height());
        t
    }

    fn row_height(&self) -> f64 {
        let two = self
            .ivars()
            .rows
            .borrow()
            .iter()
            .any(|r| r.subtitle.is_some());
        let base = match (self.ivars().compact.get(), two) {
            (true, false) => 36.0,
            (true, true) => 48.0,
            (false, false) => 48.0,
            (false, true) => 60.0,
        };
        UIFontMetrics::defaultMetrics().scaledValueForValue(base)
    }

    /// Hauteur de toutes les lignes, pour une liste dans une zone défilante.
    pub fn height(&self) -> f64 {
        self.row_height() * self.ivars().rows.borrow().len() as f64
    }

    pub fn set_rows(&self, t: &UITableView, rows: Vec<Row>) {
        *self.ivars().rows.borrow_mut() = rows;
        self.reload(t);
    }

    pub fn splice(&self, t: &UITableView, index: usize, remove: usize, insert: Vec<Row>) {
        {
            let mut rows = self.ivars().rows.borrow_mut();
            let at = index.min(rows.len());
            let end = (at + remove).min(rows.len());
            rows.splice(at..end, insert);
        }
        self.reload(t);
    }

    pub fn set_compact(&self, t: &UITableView, on: bool) {
        self.ivars().compact.set(on);
        self.reload(t);
    }

    /// `UITableView` ne crée que les lignes visibles : tout relire est rapide,
    /// et ne risque pas les exceptions d'une mise à jour incohérente.
    fn reload(&self, t: &UITableView) {
        t.setRowHeight(self.row_height());
        t.reloadData();
        self.show_selection(t);
    }

    pub fn select(&self, t: &UITableView, row: Option<usize>) {
        if self.ivars().selected.replace(row) == row {
            return;
        }
        self.show_selection(t);
        let Some(i) = row.filter(|i| *i < self.ivars().rows.borrow().len()) else {
            return;
        };
        let path = NSIndexPath::indexPathForRow_inSection(i as NSInteger, 0);
        let visible = t
            .indexPathsForVisibleRows()
            .is_some_and(|v| v.iter().any(|p| p.row() == i as NSInteger));
        if !visible {
            t.scrollToRowAtIndexPath_atScrollPosition_animated(
                &path,
                UITableViewScrollPosition::Middle,
                false,
            );
        }
    }

    fn show_selection(&self, t: &UITableView) {
        let row = self
            .ivars()
            .selected
            .get()
            .filter(|i| *i < self.ivars().rows.borrow().len());
        let path = row.map(|i| NSIndexPath::indexPathForRow_inSection(i as NSInteger, 0));
        t.selectRowAtIndexPath_animated_scrollPosition(
            path.as_deref(),
            false,
            UITableViewScrollPosition::None,
        );
    }
}
