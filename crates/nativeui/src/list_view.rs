//! Vue de liste pilotée par un [`ListModel`] (QListView + délégué).
//!
//! Chaque élément du modèle est rendu par un **délégué** (une closure qui
//! construit un widget). Les insertions/suppressions/modifications du modèle
//! sont répercutées une par une, sans reconstruire toute la liste.
//!
//! `ListView` crée **un widget par élément** : elle convient aux listes
//! courtes (quelques centaines d'éléments, hauteurs libres, animations).
//! Pour les grandes collections, utilisez
//! [`VirtualListView`](crate::VirtualListView), virtualisée et recyclée.
//!
//! Avec [`ListView::with_binder`], une modification (`Changed`) ou un
//! `Reset` réutilise les lignes existantes au lieu de les détruire et de
//! les recréer.

use std::cell::RefCell;
use std::rc::Rc;

use nativeui_core::{ListChange, ListModel};
use nativeui_platform::{Orientation, Prop, WidgetId, WidgetKind};

use crate::widget::{ctx, Widget};

type Delegate<T> = Rc<dyn Fn(&T) -> WidgetId>;
type Rebind<T> = Rc<dyn Fn(WidgetId, &T)>;
type Filter<T> = Rc<dyn Fn(&T) -> bool>;

struct State<T: 'static> {
    model: ListModel<T>,
    delegate: Delegate<T>,
    rows: Vec<WidgetId>,
    filter: Option<Filter<T>>,
    rebind: Option<Rebind<T>>,
    /// Oublie une ligne détruite (délégué en deux temps).
    forget: Option<Rc<dyn Fn(WidgetId)>>,
}

/// Liste dont chaque ligne est un widget, tenue à jour avec son modèle. Pour des milliers de lignes : [`VirtualListView`](crate::VirtualListView).
pub struct ListView<T: Clone + 'static> {
    id: WidgetId,
    state: Rc<RefCell<State<T>>>,
}

impl<T: Clone + 'static> Clone for ListView<T> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            state: self.state.clone(),
        }
    }
}

impl<T: Clone + 'static> ListView<T> {
    /// `delegate` construit la ligne d'un élément.
    pub fn new<W: Widget + 'static>(
        model: &ListModel<T>,
        delegate: impl Fn(&T) -> W + 'static,
    ) -> Self {
        let delegate: Delegate<T> = Rc::new(move |item| delegate(item).widget_id());
        Self::build(model, delegate, None)
    }

    /// Comme [`ListView::new`], avec un délégué en deux temps : `create`
    /// construit une ligne vide, `bind` la remplit. Les modifications et les
    /// `Reset` du modèle relient les lignes existantes au lieu de les recréer.
    pub fn with_binder<W: Widget + Clone + 'static>(
        model: &ListModel<T>,
        create: impl Fn() -> W + 'static,
        bind: impl Fn(&W, &T) + 'static,
    ) -> Self {
        let rows: Rc<RefCell<std::collections::HashMap<WidgetId, W>>> = Rc::default();
        let bind = Rc::new(bind);
        let (r, b) = (rows.clone(), bind.clone());
        let delegate: Delegate<T> = Rc::new(move |item| {
            let w = create();
            b(&w, item);
            let id = w.widget_id();
            r.borrow_mut().insert(id, w);
            id
        });
        let r = rows.clone();
        let rebind: Rebind<T> = Rc::new(move |id, item| {
            let w = r.borrow().get(&id).cloned();
            if let Some(w) = w {
                bind(&w, item);
            }
        });
        let view = Self::build(model, delegate, Some(rebind));
        view.state.borrow_mut().forget = Some(Rc::new(move |id| {
            rows.borrow_mut().remove(&id);
        }));
        view
    }

    fn build(model: &ListModel<T>, delegate: Delegate<T>, rebind: Option<Rebind<T>>) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::Box(Orientation::Vertical));
        c.set(id, Prop::Spacing(8));
        c.set(id, Prop::AnimatedChildren(true));
        let state = Rc::new(RefCell::new(State {
            model: model.clone(),
            delegate,
            rows: Vec::new(),
            filter: None,
            rebind,
            forget: None,
        }));
        let view = Self {
            id,
            state: state.clone(),
        };

        for i in 0..model.len() {
            view.insert_row(i);
        }

        let v = view.clone();
        let conn = model.changed().connect(move |change| v.on_change(*change));
        c.own(id, conn);
        view
    }

    /// Espace entre les lignes.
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

    /// Modèle affiché.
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

    /// Relie la ligne `index` à son élément (filtre compris) ; `false` sans `bind`.
    fn rebind_row(&self, index: usize) -> bool {
        let (rebind, row, item, filter) = {
            let s = self.state.borrow();
            (
                s.rebind.clone(),
                s.rows.get(index).copied(),
                s.model.get(index),
                s.filter.clone(),
            )
        };
        let (Some(rebind), Some(row), Some(item)) = (rebind, row, item) else {
            return false;
        };
        rebind(row, &item);
        if let Some(f) = filter {
            ctx().set(row, Prop::Visible(f(&item)));
        }
        true
    }

    fn remove_row(&self, index: usize) {
        let row = {
            let mut s = self.state.borrow_mut();
            if index >= s.rows.len() {
                return;
            }
            s.rows.remove(index)
        };
        let forget = self.state.borrow().forget.clone();
        if let Some(f) = forget {
            f(row);
        }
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
                if !self.rebind_row(index) {
                    self.remove_row(index);
                    self.insert_row(index);
                }
            }
            ListChange::Reset if self.state.borrow().rebind.is_some() => {
                // Réutilise les lignes existantes ; ne crée ou ne détruit que
                // la différence de longueur.
                let (old, new) = {
                    let s = self.state.borrow();
                    (s.rows.len(), s.model.len())
                };
                for i in 0..old.min(new) {
                    self.rebind_row(i);
                }
                for _ in new..old {
                    self.remove_row(new);
                }
                for i in old..new {
                    self.insert_row(i);
                }
            }
            // `Reset`, ou un changement inconnu : tout refaire.
            _ => {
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
