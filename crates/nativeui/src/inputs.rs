//! Saisie multiligne, images, listes déroulantes, segments et listes.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use nativeui_core::{Property, Signal};
use nativeui_platform::{ImageData, ListItem, Prop, TextStyle, UiEvent, WidgetId, WidgetKind};

use crate::widget::{ctx, impl_widget};

type Selection = (WidgetId, Rc<RefCell<Option<usize>>>, Signal<Option<usize>>);

fn selection_widget(kind: WidgetKind) -> Selection {
    let c = ctx();
    let id = c.create(kind);
    let current = Rc::new(RefCell::new(None));
    let changed = Signal::new();
    let (cur, sig) = (current.clone(), changed.clone());
    c.on_event(
        id,
        Rc::new(move |e| {
            if let UiEvent::SelectionChanged(_, i) = e {
                *cur.borrow_mut() = *i;
                sig.emit(i);
            }
        }),
    );
    (id, current, changed)
}

// ── TextEdit ────────────────────────────────────────────────────────────

/// Texte multiligne (`QPlainTextEdit`).
#[derive(Clone)]
pub struct TextEdit {
    id: WidgetId,
    text: Property<String>,
    text_changed: Signal<String>,
}

impl TextEdit {
    /// Zone de texte vide.
    pub fn new() -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::TextEdit);
        let text = Property::new(String::new());
        let text_changed = Signal::new();
        let (t, s) = (text.clone(), text_changed.clone());
        c.on_event(
            id,
            Rc::new(move |e| {
                if let UiEvent::TextChanged(_, v) = e {
                    t.set(v.clone());
                    s.emit(v);
                }
            }),
        );
        Self {
            id,
            text,
            text_changed,
        }
    }

    /// Éditeur de code : police à chasse fixe.
    pub fn code() -> Self {
        let t = Self::new();
        ctx().set(t.id, Prop::TextStyle(TextStyle::Monospace));
        t
    }

    /// Retour à la ligne automatique (activé par défaut).
    pub fn set_wrap(&self, wrap: bool) {
        ctx().set(self.id, Prop::Wrap(wrap));
    }

    /// Cadre autour du texte (activé par défaut) ; `false` pour un éditeur
    /// qui occupe tout son volet.
    pub fn set_framed(&self, framed: bool) {
        ctx().set(self.id, Prop::Framed(framed));
    }

    /// Remplace le texte.
    pub fn set_plain_text(&self, t: impl Into<String>) {
        let t = t.into();
        self.text.set(t.clone());
        ctx().set(self.id, Prop::Text(t));
    }

    /// Texte complet.
    pub fn to_plain_text(&self) -> String {
        self.text.get()
    }

    /// Émis à chaque frappe de l'utilisateur.
    pub fn text_changed(&self) -> &Signal<String> {
        &self.text_changed
    }
}

impl Default for TextEdit {
    fn default() -> Self {
        Self::new()
    }
}

// ── ImageView ───────────────────────────────────────────────────────────

/// Affiche une image RGBA (`QLabel::setPixmap`).
#[derive(Clone)]
pub struct ImageView {
    id: WidgetId,
}

impl ImageView {
    /// Image vide.
    pub fn new() -> Self {
        Self {
            id: ctx().create(WidgetKind::Image),
        }
    }

    /// `rgba` : `width * height * 4` octets.
    pub fn set_rgba(&self, width: u32, height: u32, rgba: Vec<u8>) {
        ctx().set(
            self.id,
            Prop::ImageData(Some(ImageData {
                width,
                height,
                rgba: Arc::new(rgba),
            })),
        );
    }

    /// Retire l'image.
    pub fn clear(&self) {
        ctx().set(self.id, Prop::ImageData(None));
    }
}

impl Default for ImageView {
    fn default() -> Self {
        Self::new()
    }
}

// ── ComboBox & SegmentedControl ─────────────────────────────────────────

macro_rules! choice_widget {
    ($name:ident, $kind:expr, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone)]
        pub struct $name {
            id: WidgetId,
            current: Rc<RefCell<Option<usize>>>,
            changed: Signal<Option<usize>>,
            items: Rc<RefCell<Vec<String>>>,
        }

        impl $name {
            /// Choix proposés.
            pub fn new(items: &[&str]) -> Self {
                let (id, current, changed) = selection_widget($kind);
                let w = Self {
                    id,
                    current,
                    changed,
                    items: Rc::new(RefCell::new(Vec::new())),
                };
                w.set_items(items);
                w
            }

            /// Remplace les choix.
            pub fn set_items(&self, items: &[&str]) {
                let v: Vec<String> = items.iter().map(|s| s.to_string()).collect();
                *self.items.borrow_mut() = v.clone();
                ctx().set(self.id, Prop::Items(v));
            }

            /// Change le choix.
            pub fn set_current_index(&self, i: Option<usize>) {
                *self.current.borrow_mut() = i;
                ctx().set(self.id, Prop::SelectedIndex(i));
            }

            /// Index du choix courant.
            pub fn current_index(&self) -> Option<usize> {
                *self.current.borrow()
            }

            /// Texte du choix courant.
            pub fn current_text(&self) -> Option<String> {
                self.current_index()
                    .and_then(|i| self.items.borrow().get(i).cloned())
            }

            /// Émis quand l'utilisateur change la sélection.
            pub fn current_index_changed(&self) -> &Signal<Option<usize>> {
                &self.changed
            }
        }
    };
}

choice_widget!(
    ComboBox,
    WidgetKind::ComboBox,
    "Liste déroulante (`QComboBox`)."
);
choice_widget!(
    SegmentedControl,
    WidgetKind::Segmented,
    "Choix exclusif en segments : `NSSegmentedControl`, boutons liés GNOME, `SelectorBar` WinUI."
);

// ── ListWidget ──────────────────────────────────────────────────────────

/// Liste de lignes sélectionnables (`QListWidget`), avec indentation pour
/// représenter une arborescence.
#[derive(Clone)]
pub struct ListWidget {
    id: WidgetId,
    current: Rc<RefCell<Option<usize>>>,
    changed: Signal<Option<usize>>,
    context_menu: Signal<(Option<usize>, f32, f32)>,
    popup: crate::system::PopupActions,
    rows_dropped: Signal<(usize, Option<usize>)>,
    files_dropped: Signal<(Option<usize>, Vec<std::path::PathBuf>)>,
    /// Copie des lignes envoyées au backend, pour n'envoyer que les
    /// différences (`Prop::ListItemsSplice`).
    items: Rc<RefCell<Vec<ListItem>>>,
}

impl ListWidget {
    /// Liste vide.
    pub fn new() -> Self {
        let c = ctx();
        let id = c.create(WidgetKind::ItemList);
        let current = Rc::new(RefCell::new(None));
        let changed = Signal::new();
        let context_menu = Signal::new();
        let popup = crate::system::PopupActions::default();
        let (rows_dropped, files_dropped) = (Signal::new(), Signal::new());
        let (cur, sig, menu, pop) = (
            current.clone(),
            changed.clone(),
            context_menu.clone(),
            popup.clone(),
        );
        let (rd, fd) = (rows_dropped.clone(), files_dropped.clone());
        c.on_event(
            id,
            Rc::new(move |e| match e {
                UiEvent::SelectionChanged(_, i) => {
                    *cur.borrow_mut() = *i;
                    sig.emit(i);
                }
                UiEvent::ContextMenuRequested { row, x, y, .. } => menu.emit(&(*row, *x, *y)),
                UiEvent::ActionTriggered(_, aid) => {
                    pop.trigger(aid);
                }
                UiEvent::RowDropped { from, to, .. } => rd.emit(&(*from, *to)),
                UiEvent::FilesDropped { row, paths, .. } => fd.emit(&(*row, paths.clone())),
                _ => {}
            }),
        );
        Self {
            id,
            current,
            changed,
            context_menu,
            popup,
            rows_dropped,
            files_dropped,
            items: Rc::default(),
        }
    }

    /// Glisser-déposer : les lignes peuvent être glissées sur une autre
    /// ([`ListWidget::rows_dropped`]) et les fichiers du système déposés
    /// sur une ligne ([`ListWidget::files_dropped`]).
    pub fn set_drag_and_drop(&self, enabled: bool) {
        ctx().set(self.id, Prop::AcceptDrops(enabled));
    }

    /// Ligne glissée (`from`) sur la ligne `to` (`None` : sous les lignes).
    pub fn rows_dropped(&self) -> &Signal<(usize, Option<usize>)> {
        &self.rows_dropped
    }

    /// Fichiers du système déposés sur la ligne visée (`None` : le vide).
    pub fn files_dropped(&self) -> &Signal<(Option<usize>, Vec<std::path::PathBuf>)> {
        &self.files_dropped
    }

    /// Clic droit, touche Menu ou Maj+F10 : ligne visée et point dans la
    /// liste ; répondre par [`ListWidget::popup_menu`]. La sélection ne
    /// change pas.
    pub fn context_menu_requested(&self) -> &Signal<(Option<usize>, f32, f32)> {
        &self.context_menu
    }

    /// Ouvre un menu contextuel natif au point `(x, y)` de la liste.
    pub fn popup_menu(&self, menu: &crate::Menu, x: f32, y: f32) {
        self.popup.popup(self.id, menu, x, y);
    }

    /// Lignes serrées, pour les arborescences d'IDE.
    pub fn set_compact(&self, compact: bool) {
        ctx().set(self.id, Prop::Compact(compact));
    }

    /// Remplace les lignes. Seule la partie qui diffère de la liste
    /// actuelle est envoyée au backend (préfixe et suffixe communs gardés) :
    /// les lignes natives inchangées ne sont pas reconstruites, et rien
    /// n'est envoyé si la liste est identique. L'index sélectionné est
    /// conservé.
    pub fn set_items(&self, items: Vec<ListItem>) {
        let old = self.items.replace(Vec::new());
        let diff = nativeui_platform::Splice::between(&old, &items);
        let insert = diff
            .as_ref()
            .map(|d| items[d.insert.clone()].to_vec())
            .unwrap_or_default();
        *self.items.borrow_mut() = items;
        if let Some(d) = diff {
            self.splice(old.len(), d.index, d.remove, insert);
        }
    }

    /// Insère des lignes avant `index` (borné à la longueur).
    pub fn insert_items(&self, index: usize, insert: Vec<ListItem>) {
        let len = self.items.borrow().len();
        let index = index.min(len);
        self.items
            .borrow_mut()
            .splice(index..index, insert.iter().cloned());
        self.splice(len, index, 0, insert);
    }

    /// Retire les lignes de `range` (bornée à la longueur).
    pub fn remove_items(&self, range: std::ops::Range<usize>) {
        let len = self.items.borrow().len();
        let (start, end) = (range.start.min(len), range.end.min(len));
        if start >= end {
            return;
        }
        self.items.borrow_mut().drain(start..end);
        self.splice(len, start, end - start, Vec::new());
    }

    /// Remplace la ligne `index` ; rien n'est envoyé si elle est identique.
    pub fn set_item(&self, index: usize, item: ListItem) {
        let len = self.items.borrow().len();
        if index >= len || self.items.borrow()[index] == item {
            return;
        }
        self.items.borrow_mut()[index] = item.clone();
        self.splice(len, index, 1, vec![item]);
    }

    /// Lignes actuelles.
    pub fn items(&self) -> Vec<ListItem> {
        self.items.borrow().clone()
    }

    /// Nombre de lignes.
    pub fn len(&self) -> usize {
        self.items.borrow().len()
    }

    /// La liste est-elle vide ?
    pub fn is_empty(&self) -> bool {
        self.items.borrow().is_empty()
    }

    /// Envoie la modification au backend : rien si elle est vide, la liste
    /// entière si elle remplace tout ou si le backend ne sait pas
    /// appliquer un `ListItemsSplice`.
    fn splice(&self, old_len: usize, index: usize, remove: usize, insert: Vec<ListItem>) {
        if remove == 0 && insert.is_empty() {
            return;
        }
        let c = ctx();
        if (remove == old_len && old_len > 0)
            || old_len == 0
            || !c
                .capabilities()
                .supports(nativeui_platform::Capability::IncrementalLists)
        {
            c.set(self.id, Prop::ListItems(self.items.borrow().clone()));
        } else {
            c.set(
                self.id,
                Prop::ListItemsSplice {
                    index,
                    remove,
                    insert,
                },
            );
        }
    }

    /// Sélectionne une ligne, ou aucune.
    pub fn set_current_row(&self, i: Option<usize>) {
        *self.current.borrow_mut() = i;
        ctx().set(self.id, Prop::SelectedIndex(i));
    }

    /// Ligne sélectionnée.
    pub fn current_row(&self) -> Option<usize> {
        *self.current.borrow()
    }

    /// La sélection change.
    pub fn current_row_changed(&self) -> &Signal<Option<usize>> {
        &self.changed
    }
}

impl Default for ListWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl_widget!(TextEdit, ImageView, ComboBox, SegmentedControl, ListWidget);
