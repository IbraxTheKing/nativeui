//! Liste virtualisée pour les grandes collections (fiche d'évolution, § 4).
//!
//! [`VirtualListView`] sépare les quatre rôles :
//!
//! 1. le **modèle** : un [`ListModel`] ;
//! 2. le **délégué** : `create` construit une ligne vide, `bind` la remplit
//!    avec un élément (et son état : index, sélection) ;
//! 3. le **virtualiseur** : calcule, à partir de la partie visible signalée
//!    par le backend (`UiEvent::ViewportChanged`), quelles lignes doivent
//!    exister ;
//! 4. le **conteneur** : une `ScrollArea` native dont le contenu est
//!    `[espace du haut, lignes actives…, espace du bas]`.
//!
//! Seules les lignes visibles, plus une marge de préchargement
//! (`overscan`), ont un widget. Les widgets sont **recyclés** : au
//! défilement, une ligne qui sort de l'écran est simplement liée (`bind`) à
//! un autre élément. Les changements du modèle (insertion, suppression,
//! modification, `Reset`) ne coûtent que la mise à jour des lignes visibles,
//! jamais la destruction de toute la liste.
//!
//! Contrainte : **hauteur de ligne uniforme** (`row_height`, en pixels
//! logiques), comme `QListView::setUniformItemSizes`. Une ligne ne doit pas
//! dépasser cette hauteur.
//!
//! ```ignore
//! let files = ListModel::from_vec(paths);
//! let list = VirtualListView::new(&files, 24, Label::default, |label, path, row| {
//!     label.set_text(&path.display().to_string());
//!     label.set_tone(if row.selected { Tone::Accent } else { Tone::Neutral });
//! });
//! list.set_key(|p| hash(p)); // sélection gardée après `replace_all`
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use nativeui_core::{ListChange, ListModel, Signal};
use nativeui_platform::{Capability, Orientation, Prop, UiEvent, WidgetId, WidgetKind};

use crate::widget::{ctx, Widget};

/// État d'une ligne au moment où le délégué la remplit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct RowState {
    /// Position de l'élément dans le modèle.
    pub index: usize,
    /// La ligne est-elle sélectionnée ?
    pub selected: bool,
}

type Create<W> = Rc<dyn Fn() -> W>;
type Bind<T, W> = Rc<dyn Fn(&W, &T, RowState)>;
type Key<T> = Rc<dyn Fn(&T) -> u64>;

struct Slot<W> {
    widget: W,
    id: WidgetId,
    /// Élément lié (`None` : ligne masquée, en réserve).
    bound: Option<usize>,
}

struct State<T: 'static, W> {
    model: ListModel<T>,
    create: Create<W>,
    bind: Bind<T, W>,
    key: Option<Key<T>>,
    row_height: f64,
    overscan: usize,
    content: WidgetId,
    top: WidgetId,
    bottom: WidgetId,
    spacer_heights: (i32, i32),
    slots: Vec<Slot<W>>,
    first: usize,
    viewport: (f64, f64),
    selected: Option<usize>,
    selected_key: Option<u64>,
}

/// Liste virtualisée et recyclée ; voir `docs/architecture/canaux-et-listes.md`.
pub struct VirtualListView<T: Clone + 'static, W: Widget + Clone + 'static> {
    id: WidgetId,
    state: Rc<RefCell<State<T, W>>>,
    selection_changed: Signal<Option<usize>>,
}

impl<T: Clone + 'static, W: Widget + Clone + 'static> Clone for VirtualListView<T, W> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            state: self.state.clone(),
            selection_changed: self.selection_changed.clone(),
        }
    }
}

impl<T: Clone + 'static, W: Widget + Clone + 'static> VirtualListView<T, W> {
    /// `row_height` : hauteur uniforme d'une ligne, en pixels logiques.
    pub fn new(
        model: &ListModel<T>,
        row_height: i32,
        create: impl Fn() -> W + 'static,
        bind: impl Fn(&W, &T, RowState) + 'static,
    ) -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::ScrollArea);
        let content = c.create(WidgetKind::Box(Orientation::Vertical));
        c.set(content, Prop::Spacing(0));
        let top = c.create(WidgetKind::Box(Orientation::Vertical));
        let bottom = c.create(WidgetKind::Box(Orientation::Vertical));
        c.append(content, top);
        c.append(content, bottom);
        c.append(id, content);

        let viewport = if c.capabilities().supports(Capability::ViewportEvents) {
            c.set(id, Prop::ReportViewport(true));
            // Aucune ligne avant que le backend ne donne la partie visible.
            (0.0, 0.0)
        } else {
            // Pas de virtualisation possible : toutes les lignes, et on le dit.
            nativeui_platform::report_unsupported_capability(
                c.capabilities().platform,
                Capability::ViewportEvents,
                "VirtualListView (toutes les lignes sont créées)",
            );
            (0.0, f64::INFINITY)
        };

        let state = Rc::new(RefCell::new(State {
            model: model.clone(),
            create: Rc::new(create),
            bind: Rc::new(bind),
            key: None,
            row_height: row_height.max(1) as f64,
            overscan: 8,
            content,
            top,
            bottom,
            spacer_heights: (-1, -1),
            slots: Vec::new(),
            first: 0,
            viewport,
            selected: None,
            selected_key: None,
        }));
        let view = Self {
            id,
            state,
            selection_changed: Signal::new(),
        };

        let v = view.clone();
        c.add_handler(
            id,
            Rc::new(move |e| {
                if let UiEvent::ViewportChanged { offset, height, .. } = e {
                    v.state.borrow_mut().viewport = (*offset, *height);
                    v.refresh(false);
                }
            }),
        );
        let v = view.clone();
        let conn = model.changed().connect(move |change| v.on_change(*change));
        c.own(id, conn);
        view.refresh(true);
        view
    }

    /// Lignes préchargées au-dessus et au-dessous de la partie visible (8 par défaut).
    pub fn set_overscan(&self, rows: usize) {
        self.state.borrow_mut().overscan = rows;
        self.refresh(false);
    }

    /// Identifie les éléments pour garder la sélection après un `Reset`
    /// (`ListModel::replace_all`).
    pub fn set_key(&self, key: impl Fn(&T) -> u64 + 'static) {
        let mut s = self.state.borrow_mut();
        let key: Key<T> = Rc::new(key);
        s.selected_key = s
            .selected
            .and_then(|i| s.model.get(i))
            .map(|item| key(&item));
        s.key = Some(key);
    }

    /// Modèle affiché.
    pub fn model(&self) -> ListModel<T> {
        self.state.borrow().model.clone()
    }

    /// Index de l'élément sélectionné.
    pub fn selected(&self) -> Option<usize> {
        self.state.borrow().selected
    }

    /// Émis quand la sélection change (y compris quand un changement du
    /// modèle la déplace ou la supprime).
    pub fn selection_changed(&self) -> &Signal<Option<usize>> {
        &self.selection_changed
    }

    /// Sélectionne `index` (et le fait défiler à l'écran) ou rien.
    pub fn set_selected(&self, index: Option<usize>) {
        let index = index.filter(|i| *i < self.state.borrow().model.len());
        if self.set_selection(index) {
            if let Some(i) = index {
                self.scroll_to(i);
            }
            self.refresh(true);
        }
    }

    /// Fait défiler pour que la ligne `index` soit visible.
    pub fn scroll_to(&self, index: usize) {
        let (h, (offset, height)) = {
            let s = self.state.borrow();
            (s.row_height, s.viewport)
        };
        let top = index as f64 * h;
        let target = if top < offset {
            top
        } else if top + h > offset + height {
            top + h - height
        } else {
            return;
        };
        ctx().set(self.id, Prop::ScrollOffset(target.max(0.0)));
    }

    /// Lignes qui ont un widget (actives ou en réserve).
    pub fn active_rows(&self) -> usize {
        self.state.borrow().slots.len()
    }

    /// Éléments actuellement liés à une ligne.
    pub fn bound_range(&self) -> std::ops::Range<usize> {
        let s = self.state.borrow();
        let n = s.slots.iter().filter(|sl| sl.bound.is_some()).count();
        s.first..s.first + n
    }

    fn set_selection(&self, index: Option<usize>) -> bool {
        let changed = {
            let mut s = self.state.borrow_mut();
            if s.selected == index {
                false
            } else {
                s.selected = index;
                s.selected_key = match (&s.key, index.and_then(|i| s.model.get(i))) {
                    (Some(k), Some(item)) => Some(k(&item)),
                    _ => None,
                };
                true
            }
        };
        if changed {
            self.selection_changed.emit(&index);
        }
        changed
    }

    fn on_change(&self, change: ListChange) {
        let sel = self.state.borrow().selected;
        let new_sel = match (change, sel) {
            (_, None) => None,
            (ListChange::Inserted { index, count }, Some(s)) if s >= index => Some(s + count),
            (ListChange::Removed { index, count }, Some(s)) if s >= index && s < index + count => {
                None
            }
            (ListChange::Removed { index, count }, Some(s)) if s >= index + count => {
                Some(s - count)
            }
            (ListChange::Reset, Some(_)) => {
                let s = self.state.borrow();
                match (&s.key, s.selected_key) {
                    (Some(k), Some(want)) => s.model.position(|item| k(item) == want),
                    _ => None,
                }
            }
            (_, s) => s,
        };
        if new_sel != sel {
            self.set_selection(new_sel);
        }
        match change {
            ListChange::Changed { index } => self.rebind_index(index),
            _ => self.refresh(true),
        }
    }

    /// Relie seulement la ligne de `index`, si elle est affichée.
    fn rebind_index(&self, index: usize) {
        let job = {
            let s = self.state.borrow();
            s.slots
                .iter()
                .find(|sl| sl.bound == Some(index))
                .map(|sl| sl.widget.clone())
                .zip(s.model.get(index))
                .map(|(w, item)| (w, item, s.bind.clone(), s.selected == Some(index)))
        };
        if let Some((w, item, bind, selected)) = job {
            bind(&w, &item, RowState { index, selected });
        }
    }

    /// Recalcule les lignes nécessaires ; `force` relie toutes les lignes
    /// visibles (changement de modèle ou de sélection).
    fn refresh(&self, force: bool) {
        let c = ctx();
        let (first, want, n, h) = {
            let s = self.state.borrow();
            let n = s.model.len();
            let h = s.row_height;
            let (offset, height) = s.viewport;
            if height.is_infinite() {
                (0, n, n, h)
            } else if height <= 0.0 {
                (0, 0, n, h)
            } else {
                let top_row = (offset.max(0.0) / h).floor() as usize;
                let visible = (height / h).ceil() as usize + 1;
                let first = top_row.saturating_sub(s.overscan).min(n);
                let want = (visible + 2 * s.overscan).min(n - first);
                (first, want, n, h)
            }
        };

        // Nouvelles lignes, insérées avant l'espace du bas.
        loop {
            let (len, create, content) = {
                let s = self.state.borrow();
                (s.slots.len(), s.create.clone(), s.content)
            };
            if len >= want {
                break;
            }
            let widget = create();
            let id = widget.widget_id();
            c.set(
                id,
                Prop::MinSize {
                    width: -1,
                    height: h as i32,
                },
            );
            c.insert(content, id, len + 1);
            self.state.borrow_mut().slots.push(Slot {
                widget,
                id,
                bound: None,
            });
        }

        // Réserve trop grande (la fenêtre a beaucoup rétréci) : on libère.
        let excess: Vec<WidgetId> = {
            let mut s = self.state.borrow_mut();
            let keep = (want * 2).max(want + 2 * s.overscan);
            if s.slots.len() > keep {
                s.slots.drain(keep..).map(|sl| sl.id).collect()
            } else {
                Vec::new()
            }
        };
        for id in excess {
            c.destroy(id);
        }

        // Liaisons, hors de tout emprunt (le délégué peut lire la vue).
        let mut jobs = Vec::new();
        let mut hide = Vec::new();
        let mut show = Vec::new();
        {
            let mut s = self.state.borrow_mut();
            s.first = first;
            let selected = s.selected;
            let model = s.model.clone();
            for (i, slot) in s.slots.iter_mut().enumerate() {
                if i < want {
                    let index = first + i;
                    if slot.bound.is_none() {
                        show.push(slot.id);
                    }
                    if force || slot.bound != Some(index) {
                        if let Some(item) = model.get(index) {
                            jobs.push((
                                slot.widget.clone(),
                                item,
                                RowState {
                                    index,
                                    selected: selected == Some(index),
                                },
                            ));
                        }
                    }
                    slot.bound = Some(index);
                } else if slot.bound.take().is_some() {
                    hide.push(slot.id);
                }
            }
        }
        for id in show {
            c.set(id, Prop::Visible(true));
        }
        for id in hide {
            c.set(id, Prop::Visible(false));
        }
        let bind = self.state.borrow().bind.clone();
        for (w, item, row) in jobs {
            bind(&w, &item, row);
        }

        // Espaces qui donnent au contenu sa hauteur totale.
        let heights = (
            (first as f64 * h) as i32,
            ((n - first - want) as f64 * h) as i32,
        );
        let (top, bottom, before) = {
            let s = self.state.borrow();
            (s.top, s.bottom, s.spacer_heights)
        };
        if heights.0 != before.0 {
            c.set(
                top,
                Prop::MinSize {
                    width: -1,
                    height: heights.0,
                },
            );
        }
        if heights.1 != before.1 {
            c.set(
                bottom,
                Prop::MinSize {
                    width: -1,
                    height: heights.1,
                },
            );
        }
        self.state.borrow_mut().spacer_heights = heights;
    }
}

impl<T: Clone + 'static, W: Widget + Clone + 'static> Widget for VirtualListView<T, W> {
    fn widget_id(&self) -> WidgetId {
        self.id
    }
}
