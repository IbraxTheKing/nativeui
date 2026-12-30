//! Tableau virtualisé.

use std::cell::Cell;
use std::cmp::Ordering;
use std::rc::Rc;

use nativeui::prelude::*;

use crate::SortFilter;

/// Sens d'un tri.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortOrder {
    /// Du plus petit au plus grand.
    Ascending,
    /// Du plus grand au plus petit.
    Descending,
}

type Compare<T> = Rc<dyn Fn(&T, &T) -> Ordering>;

/// Colonne d'un [`Table`].
pub struct Column<T> {
    title: String,
    text: Rc<dyn Fn(&T) -> String>,
    width: Option<i32>,
    align: Align,
    compare: Option<Compare<T>>,
}

impl<T> Column<T> {
    /// Colonne qui montre `text(élément)`.
    pub fn new(title: &str, text: impl Fn(&T) -> String + 'static) -> Self {
        Self { title: title.into(), text: Rc::new(text), width: None, align: Align::Start, compare: None }
    }

    /// Largeur en pixels logiques ; un texte trop long finit par « … », sauf
    /// dans une colonne alignée à droite, à prévoir assez large. La
    /// première colonne sans largeur prend la place restante, les suivantes
    /// ont 120.
    pub fn width(mut self, px: i32) -> Self {
        self.width = Some(px.max(16));
        self
    }

    /// Aligne à droite : nombres, dates.
    pub fn align_end(mut self) -> Self {
        self.align = Align::End;
        self
    }

    /// Rend l'en-tête cliquable, pour trier avec `compare`.
    pub fn sorted_by(mut self, compare: impl Fn(&T, &T) -> Ordering + 'static) -> Self {
        self.compare = Some(Rc::new(compare));
        self
    }
}

/// Ligne recyclée : ses cellules, et l'indice qu'elle montre en ce moment.
/// Hauteur d'une ligne, sauf avis du style (`--row-height`).
const ROW_HEIGHT: i32 = 32;

#[derive(Clone)]
struct Row {
    root: HBoxLayout,
    cells: Rc<Vec<Label>>,
    index: Rc<Cell<usize>>,
}

impl Widget for Row {
    fn widget_id(&self) -> WidgetId {
        self.root.widget_id()
    }
}

struct State<T: Clone + 'static> {
    data: SortFilter<T>,
    list: VirtualListView<T, Row>,
    headers: Vec<Option<PushButton>>,
    columns: Rc<Vec<Column<T>>>,
    sort: Property<Option<(usize, SortOrder)>>,
    selected: Signal<Option<T>>,
}

/// Tableau : des colonnes de texte, des lignes virtualisées, un tri par
/// en-tête, une ligne sélectionnée.
///
/// Un million de lignes ne coûte que les widgets de celles qui se voient. La
/// sélection suit l'élément, reconnu par sa clé, quand le tri ou le filtre
/// change.
pub struct Table<T: Clone + 'static>(Component<State<T>>);

impl<T: Clone + 'static> Clone for Table<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: Clone + 'static> Widget for Table<T> {
    fn widget_id(&self) -> WidgetId {
        self.0.widget_id()
    }
}

const SPACING: i32 = 10;

/// Fond de la ligne choisie : l'accent, assez léger pour que le texte se lise.
fn accent() -> Color {
    let accent = Application::instance().and_then(|a| a.appearance().accent);
    accent.unwrap_or(Color::rgb(0x35, 0x84, 0xe4)).with_alpha(56)
}

/// Donne à une cellule ou à un en-tête la place de sa colonne.
fn size(w: &impl Widget, width: Option<i32>) {
    match width {
        Some(px) => {
            w.set_fixed_width(px);
            w.set_maximum_width(px);
        }
        None => w.set_hexpand(true),
    }
}

impl<T: Clone + 'static> Table<T> {
    /// Tableau de `model`. `key` identifie un élément : numéro, empreinte du
    /// chemin…
    pub fn new(model: &ListModel<T>, key: impl Fn(&T) -> u64 + 'static, mut columns: Vec<Column<T>>) -> Self {
        // Une seule colonne élastique : au-delà, chaque ligne partagerait la
        // place selon ses propres textes et les colonnes ne seraient plus droites.
        let elastic = columns.iter().position(|c| c.width.is_none());
        for (i, c) in columns.iter_mut().enumerate() {
            if Some(i) != elastic {
                c.width.get_or_insert(120);
            }
        }
        let columns = Rc::new(columns);
        let data = SortFilter::new(model);

        let root = VBoxLayout::new();
        let head = HBoxLayout::with_spacing(SPACING);
        head.add_spacing(0);
        let mut headers = Vec::new();
        for c in columns.iter() {
            let slot = HBoxLayout::new();
            size(&slot, c.width);
            if c.align == Align::End {
                slot.add_stretch();
            }
            // Un vrai bouton : le tri s'atteint aussi au clavier.
            headers.push(c.compare.as_ref().map(|_| {
                let b = PushButton::new(&c.title);
                b.set_style(ButtonStyle::Flat);
                b.set_compact(true);
                slot.add_widget(&b);
                b
            }));
            if c.compare.is_none() {
                slot.add_widget(&Label::styled(&c.title, TextStyle::Caption));
            }
            head.add_widget(&slot);
        }
        head.add_spacing(0);
        root.add_widget(&head);
        root.add_widget(&Separator::new());

        let picked: Signal<usize> = Signal::new();
        let (cols, pick) = (columns.clone(), picked.clone());
        let last_focus: Rc<Cell<Option<WidgetId>>> = Rc::default();
        let create = move || {
            // Les bords sont des espaces : une marge intérieure s'ajouterait à
            // la hauteur de la ligne.
            let root = HBoxLayout::with_spacing(SPACING);
            root.add_spacing(0);
            let cells: Vec<Label> = cols
                .iter()
                .map(|c| {
                    let slot = HBoxLayout::new();
                    size(&slot, c.width);
                    let l = Label::new("");
                    l.set_valign(Align::Center);
                    if c.align == Align::End {
                        slot.add_stretch();
                    } else {
                        l.set_elided(true);
                        l.set_hexpand(true);
                    }
                    slot.add_widget(&l);
                    root.add_widget(&slot);
                    l
                })
                .collect();
            root.add_spacing(0);
            let row = Row { root, cells: Rc::new(cells), index: Rc::default() };
            let (index, p) = (row.index.clone(), pick.clone());
            row.on_click(move || p.emit(&index.get()));
            // Au clavier, Tab passe de ligne en ligne et choisit. Le focus qui
            // revient sur la même ligne (retour à la fenêtre) ne choisit rien :
            // le défilement a pu y mettre un autre élément.
            row.set_focusable(true);
            let (index, p, last, id) = (row.index.clone(), pick.clone(), last_focus.clone(), row.widget_id());
            row.on_focus_changed(move |on| {
                if on && last.replace(Some(id)) != Some(id) {
                    p.emit(&index.get());
                }
            });
            row.set_accessible_role(AccessibleRole::ListItem);
            row
        };
        let cols = columns.clone();
        let list = VirtualListView::new(data.view(), ROW_HEIGHT, create, move |row: &Row, item: &T, state| {
            row.index.set(state.index);
            for (l, c) in row.cells.iter().zip(cols.iter()) {
                l.set_text((c.text)(item));
            }
            row.set_class("selected", state.selected);
            row.set_tint(state.selected.then(accent));
            row.set_accessible_state(AccessibleState { selected: Some(state.selected), ..Default::default() });
        });
        list.set_key(key);
        list.set_vexpand(true);
        root.add_widget(&list);
        root.set_accessible_role(AccessibleRole::List);

        let me = Component::new(&root, State { data, list, headers, columns, sort: Property::new(None), selected: Signal::new() });
        me.on(&picked, |me, i| me.list.set_selected(Some(*i)));
        me.on(me.list.selection_changed(), |me, i| {
            let item = i.and_then(|i| me.data.view().get(i));
            me.selected.emit(&item);
        });
        for (i, b) in me.headers.iter().enumerate() {
            if let Some(b) = b {
                me.on(b.clicked(), move |me, _| {
                    let next = match me.sort.get() {
                        Some((c, SortOrder::Ascending)) if c == i => SortOrder::Descending,
                        _ => SortOrder::Ascending,
                    };
                    me.sort.set(Some((i, next)));
                });
            }
        }
        // `--row-height` : la densité choisie par le style ou le thème.
        let density = |me: &Component<State<T>>| {
            if let Some(h) = me.style_number("--row-height") {
                me.list.set_row_height(h as i32);
            } else {
                me.list.set_row_height(ROW_HEIGHT);
            }
        };
        me.on(&nativeui::theme::style_changed(), move |me, _| density(me));
        // Le style n'est connu qu'une fois le tableau placé dans la fenêtre.
        let weak = me.downgrade();
        Timer::single_shot(0, move || {
            if let Some(me) = weak.upgrade() {
                density(&me);
            }
        });
        me.on(me.sort.changed(), |me, sort| Self(me.clone()).apply_sort(*sort));
        Self(me)
    }

    fn apply_sort(&self, sort: Option<(usize, SortOrder)>) {
        for (i, (b, c)) in self.0.headers.iter().zip(self.0.columns.iter()).enumerate() {
            let Some(b) = b else { continue };
            b.set_text(match sort {
                Some((s, SortOrder::Ascending)) if s == i => format!("{} ▲", c.title),
                Some((s, SortOrder::Descending)) if s == i => format!("{} ▼", c.title),
                _ => c.title.clone(),
            });
        }
        let compare = sort.and_then(|(i, order)| Some((self.0.columns.get(i)?.compare.clone()?, order)));
        match compare {
            Some((c, SortOrder::Ascending)) => self.0.data.set_sort(move |a, b| c(a, b)),
            Some((c, SortOrder::Descending)) => self.0.data.set_sort(move |a, b| c(b, a)),
            None => self.0.data.clear_sort(),
        }
    }

    /// La vue affichée : filtre, correspondance avec le modèle. Le tri se règle
    /// par [`Table::sort`], que les en-têtes suivent.
    pub fn data(&self) -> &SortFilter<T> {
        &self.0.data
    }

    /// Colonne et sens du tri. `None` : l'ordre du modèle.
    pub fn sort(&self) -> &Property<Option<(usize, SortOrder)>> {
        &self.0.sort
    }

    /// Élément sélectionné.
    pub fn selected(&self) -> Option<T> {
        self.0.data.view().get(self.0.list.selected()?)
    }

    /// Émis quand la sélection change ; `None` quand l'élément disparaît, du
    /// modèle ou du filtre.
    pub fn selection_changed(&self) -> &Signal<Option<T>> {
        &self.0.selected
    }

    /// Sélectionne l'élément `index` du **modèle**, et le montre. Sans effet
    /// s'il est filtré.
    pub fn select(&self, index: Option<usize>) {
        let row = index.and_then(|i| self.0.data.row_of(i));
        if row.is_some() || index.is_none() {
            self.0.list.set_selected(row);
        }
    }
}
