//! Vue de liste pilotée par un [`ListModel`] (QListView + délégué).
//!
//! Chaque élément du modèle est rendu par un **délégué** (une closure qui
//! construit un widget). Les insertions/suppressions/modifications du modèle
//! sont répercutées une par une, sans reconstruire toute la liste.

use std::cell::RefCell;
use std::rc::Rc;

use nativeui_core::{ListChange, ListModel};
use nativeui_platform::{Orientation, Prop, WidgetId, WidgetKind};

use crate::widget::{ctx, Widget};

type Delegate<T> = Rc<dyn Fn(&T) -> WidgetId>;
type Filter<T> = Rc<dyn Fn(&T) -> bool>;

struct State<T: 'static> {
    model: ListModel<T>,
    delegate: Delegate<T>,
    rows: Vec<WidgetId>,
    filter: Option<Filter<T>>,
}

pub struct ListView<T: Clone + 'static> {
    id: WidgetId,
    state: Rc<RefCell<State<T>>>,
}

impl<T: Clone + 'static> Clone for ListView<T> {
    fn clone(&self) -> Self {
        Self { id: self.id, state: self.state.clone() }
    }
}

impl<T: Clone + 'static> ListView<T> {
    pub fn new<W: Widget + 'static>(model: &ListModel<T>, delegate: impl Fn(&T) -> W + 'static) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Box(Orientation::Vertical));
        c.set(id, Prop::Spacing(8));
        c.set(id, Prop::AnimatedChildren(true));
        let delegate: Delegate<T> = Rc::new(move |item| delegate(item).widget_id());
        let state = Rc::new(RefCell::new(State { model: model.clone(), delegate, rows: Vec::new(), filter: None }));
        let view = Self { id, state: state.clone() };

        for i in 0..model.len() {
            view.insert_row(i);
        }

        let v = view.clone();
        let conn = model.changed().connect(move |change| v.on_change(*change));
        c.own(id, conn);
        view
    }

    pub fn set_spacing(&self, px: i32) {
        ctx().set(self.id, Prop::Spacing(px));
    }

    /// N'affiche que les éléments satisfaisant `filter` (`None` = tous).
    pub fn set_filter(&self, filter: Option<impl Fn(&T) -> bool + 'static>) {
        self.state.borrow_mut().filter = filter.map(|f| Rc::new(f) as Filter<T>);
        self.refilter();
    }

    /// Réapplique le filtre (après changement d'un critère externe).
    pub fn refilter(&self) {
        let (rows, items, filter) = {
            let s = self.state.borrow();
            (s.rows.clone(), s.model.to_vec(), s.filter.clone())
        };
        let c = ctx();
        for (row, item) in rows.iter().zip(items.iter()) {
            let visible = filter.as_ref().is_none_or(|f| f(item));
            c.set(*row, Prop::Visible(visible));
        }
    }

    pub fn model(&self) -> ListModel<T> {
        self.state.borrow().model.clone()
    }

    fn insert_row(&self, index: usize) {
        let (item, delegate, filter) = {
            let s = self.state.borrow();
            (s.model.get(index), s.delegate.clone(), s.filter.clone())
        };
        let Some(item) = item else { return };
        let row = delegate(&item);
        let c = ctx();
        if let Some(f) = filter {
            c.set(row, Prop::Visible(f(&item)));
        }
        c.insert(self.id, row, index);
        self.state.borrow_mut().rows.insert(index, row);
    }

    fn remove_row(&self, index: usize) {
        let row = {
            let mut s = self.state.borrow_mut();
            if index >= s.rows.len() {
                return;
            }
            s.rows.remove(index)
        };
        ctx().destroy(row);
    }

    fn on_change(&self, change: ListChange) {
        match change {
            ListChange::Inserted { index, count } => {
                for i in index..index + count {
                    self.insert_row(i);
                }
            }
            ListChange::Removed { index, count } => {
                for _ in 0..count {
                    self.remove_row(index);
                }
            }
            ListChange::Changed { index } => {
                self.remove_row(index);
                self.insert_row(index);
            }
            ListChange::Reset => {
                let n = self.state.borrow().rows.len();
                for _ in 0..n {
                    self.remove_row(0);
                }
                let len = self.state.borrow().model.len();
                for i in 0..len {
                    self.insert_row(i);
                }
            }
        }
    }
}

impl<T: Clone + 'static> Widget for ListView<T> {
    fn widget_id(&self) -> WidgetId {
        self.id
    }
}
