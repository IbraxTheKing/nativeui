//! Mutations : arbre des vues et propriétés.

use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{ClassType, MainThreadOnly};
use objc2_core_foundation::{CGAffineTransform, CGPoint};
use objc2_foundation::{NSCalendar, NSDateComponents, NSInteger};
use objc2_ui_kit::*;

use nativeui_platform::*;

use super::canvas::Canvas;
use super::classes::Delegate;
use super::rows::Row;
use super::style::{self, ns};
use super::widgets::{self, Parts, TABS};
use super::{menus, retain, Entry, UiKitBackend};
use crate::layout::{Edges, Size};

fn edges(m: &Margins) -> Edges {
    Edges {
        top: m.top as f64,
        right: m.right as f64,
        bottom: m.bottom as f64,
        left: m.left as f64,
    }
}

fn row(i: &ListItem) -> Row {
    Row {
        title: i.title.clone(),
        subtitle: i.subtitle.clone(),
        icon: i.icon,
        indent: i.indent,
        ..Row::default()
    }
}

impl UiKitBackend {
    pub(crate) fn mutate(&self, m: Mutation) {
        let _busy = self.work();
        match m {
            Mutation::Create { id, kind } => {
                let e = widgets::create(self.mtm, id, kind);
                self.tree
                    .borrow_mut()
                    .nodes
                    .insert(id.0, widgets::node(kind));
                self.entries.borrow_mut().insert(id, e);
                self.chrome(id);
            }
            Mutation::Set { id, prop } => self.set(id, prop),
            Mutation::Insert {
                parent,
                child,
                index,
            } => self.insert(parent, child, index),
            Mutation::Remove { parent, child } => self.remove(parent, child),
            Mutation::Destroy { id } => self.destroy(id),
            Mutation::Present { window } => self.present(window),
            Mutation::Close { window } => self.close(window),
        }
        self.invalidate();
    }

    // ── Arbre ───────────────────────────────────────────────────────────

    fn insert(&self, parent: WidgetId, child: WidgetId, index: usize) {
        {
            let mut entries = self.entries.borrow_mut();
            let Some(view) = entries.get(&child).map(|c| c.view.clone()) else {
                return;
            };
            let Some(p) = entries.get_mut(&parent) else {
                return;
            };
            let index = index.min(p.children.len());
            // L'ordre des vues est aussi celui de VoiceOver.
            match p.children.get(index).copied() {
                Some(next) => {
                    let (host, next) = (p.view.clone(), entries.get(&next).map(|n| n.view.clone()));
                    match next {
                        Some(n) => host.insertSubview_belowSubview(&view, &n),
                        None => host.addSubview(&view),
                    }
                }
                None => p.view.addSubview(&view),
            }
            let p = entries.get_mut(&parent).expect("parent présent");
            p.children.insert(index, child);
            // La page affichée ne change pas parce qu'une autre arrive avant.
            if matches!(p.kind, WidgetKind::Stack) && index <= p.page && p.children.len() > 1 {
                p.page += 1;
            }
            let animated = p.animated;
            if let Some(c) = entries.get_mut(&child) {
                c.parent = Some(parent);
            }
            if animated {
                self.transitions
                    .borrow_mut()
                    .push((child, StackTransition::Crossfade));
            }
            if let Some(n) = self.tree.borrow_mut().nodes.get_mut(&parent.0) {
                n.children.insert(index, child.0);
            }
        }
        self.pages(parent);
        self.enable(child);
    }

    fn remove(&self, parent: WidgetId, child: WidgetId) {
        {
            let mut entries = self.entries.borrow_mut();
            if let Some(c) = entries.get_mut(&child) {
                c.view.removeFromSuperview();
                c.parent = None;
            }
            if let Some(p) = entries.get_mut(&parent) {
                if let Some(i) = p.children.iter().position(|c| *c == child) {
                    p.children.remove(i);
                    if matches!(p.kind, WidgetKind::Stack) && i < p.page {
                        p.page -= 1;
                    }
                }
            }
            let mut tree = self.tree.borrow_mut();
            if let Some(p) = tree.nodes.get_mut(&parent.0) {
                p.children.retain(|c| *c != child.0);
            }
            if let Some(c) = tree.nodes.get_mut(&child.0) {
                c.off_page = false;
            }
        }
        self.show(child);
        self.pages(parent);
    }

    fn destroy(&self, id: WidgetId) {
        self.close(id);
        let parent = self.entries.borrow().get(&id).and_then(|e| e.parent);
        if let Some(p) = parent {
            self.remove(p, id);
        }
        self.tree.borrow_mut().nodes.remove(&id.0);
        // Libérée hors de l'emprunt : une vue qui disparaît peut rappeler.
        let gone = self.entries.borrow_mut().remove(&id);
        if let Some(e) = gone {
            e.view.removeFromSuperview();
        }
    }

    fn present(&self, id: WidgetId) {
        let (window, popup) = match self.entries.borrow().get(&id).map(|e| &e.parts) {
            Some(Parts::Window(w)) => (Some(w.clone()), None),
            Some(Parts::Popup(p)) => (None, Some(p.clone())),
            _ => return,
        };
        if let Some(w) = window {
            {
                let mut shown = self.windows.borrow_mut();
                shown.retain(|w| *w != id);
                shown.push(id);
            }
            w.window
                .setOverrideUserInterfaceStyle(self.interface_style());
            style::tint(&w.window, &style::accent());
            w.present(self.windows.borrow().len() > 1);
        }
        if let Some(p) = popup {
            let anchor = p.owner.get().and_then(|o| self.view(o));
            if let Some(top) = self.top_controller() {
                p.present(&top, anchor.as_deref());
            }
        }
    }

    fn close(&self, id: WidgetId) {
        let entries = self.entries.borrow();
        match entries.get(&id).map(|e| &e.parts) {
            Some(Parts::Window(w)) => {
                let w = w.clone();
                self.windows.borrow_mut().retain(|x| *x != id);
                w.hide();
            }
            Some(Parts::Popup(p)) => p.hide(),
            _ => {}
        }
    }

    pub(crate) fn interface_style(&self) -> UIUserInterfaceStyle {
        match self.scheme.get() {
            ColorScheme::System => UIUserInterfaceStyle::Unspecified,
            ColorScheme::Light => UIUserInterfaceStyle::Light,
            ColorScheme::Dark => UIUserInterfaceStyle::Dark,
        }
    }

    /// Une seule page est visible ; les autres gardent leur état.
    fn pages(&self, id: WidgetId) {
        let children = {
            let entries = self.entries.borrow();
            let Some(e) = entries.get(&id) else { return };
            let shown = match (&e.parts, e.kind) {
                (Parts::Expander(x), _) => x.open.get().then_some(0),
                (_, WidgetKind::Stack | WidgetKind::TabView) => {
                    Some(e.page.min(e.children.len().saturating_sub(1)))
                }
                _ => return,
            };
            let mut tree = self.tree.borrow_mut();
            for (i, c) in e.children.iter().enumerate() {
                if let Some(n) = tree.nodes.get_mut(&c.0) {
                    n.off_page = shown != Some(i);
                }
            }
            if let Parts::Tabs(t) = &e.parts {
                t.refresh(id, e.page);
            }
            e.children.clone()
        };
        children.into_iter().for_each(|c| self.show(c));
    }

    fn show(&self, id: WidgetId) {
        let hidden = self
            .tree
            .borrow()
            .nodes
            .get(&id.0)
            .is_some_and(|n| !n.visible || n.off_page);
        if let Some(e) = self.entries.borrow().get(&id) {
            if !matches!(e.parts, Parts::Window(_) | Parts::Popup(_)) {
                e.view.setHidden(hidden);
            }
        }
    }

    /// Change la page affichée ; `true` si elle a changé.
    pub(crate) fn show_page(&self, id: WidgetId, page: usize) -> bool {
        let next = {
            let mut entries = self.entries.borrow_mut();
            let Some(e) = entries.get_mut(&id) else {
                return false;
            };
            if e.page == page {
                return false;
            }
            e.page = page;
            e.children.get(page).map(|c| (*c, e.transition, e.kind))
        };
        self.pages(id);
        if let Some((c, t, WidgetKind::Stack)) = next {
            self.transitions.borrow_mut().push((c, t));
        }
        self.invalidate();
        true
    }

    /// Case cochée ou section repliée par l'utilisateur : le nouvel état.
    pub(crate) fn flip(&self, id: WidgetId) -> Option<bool> {
        let now = {
            let mut entries = self.entries.borrow_mut();
            let e = entries.get_mut(&id)?;
            match &e.parts {
                Parts::Expander(x) => {
                    x.open.set(!x.open.get());
                    x.refresh();
                    x.open.get()
                }
                _ => {
                    e.look.checked = !e.look.checked;
                    widgets::refresh(e, id);
                    e.look.checked
                }
            }
        };
        self.chrome(id);
        self.pages(id);
        self.invalidate();
        Some(now)
    }

    pub(crate) fn look<R>(&self, id: WidgetId, f: impl FnOnce(&widgets::Look) -> R) -> Option<R> {
        self.entries.borrow().get(&id).map(|e| f(&e.look))
    }

    pub(crate) fn window_parts(&self, id: WidgetId) -> Option<std::rc::Rc<super::window::Window>> {
        match &self.entries.borrow().get(&id)?.parts {
            Parts::Window(w) => Some(w.clone()),
            _ => None,
        }
    }

    pub(crate) fn refresh_tree(&self, id: WidgetId) {
        let _busy = self.work();
        if let Some(Entry {
            parts: Parts::Rows { table, rows, tree },
            ..
        }) = self.entries.borrow().get(&id)
        {
            rows.set_rows(table, tree.rows());
            rows.select(table, tree.selected_row());
        }
        self.invalidate();
    }

    /// Place prise par ce que le widget dessine lui-même (en-tête, onglets).
    fn chrome(&self, id: WidgetId) {
        let entries = self.entries.borrow();
        let Some(e) = entries.get(&id) else { return };
        let mut tree = self.tree.borrow_mut();
        let Some(n) = tree.nodes.get_mut(&id.0) else {
            return;
        };
        match &e.parts {
            Parts::Tabs(_) => n.padding.top = TABS,
            Parts::Expander(x) => {
                let side = if x.open.get() { 16.0 } else { 0.0 };
                n.padding = Edges {
                    top: x.height(),
                    right: 16.0,
                    bottom: side,
                    left: 16.0,
                };
                n.min = Size::new(200.0, x.height());
            }
            _ => {}
        }
    }

    /// Un widget est actif si lui et tous ses parents le sont.
    fn enable(&self, id: WidgetId) {
        let entries = self.entries.borrow();
        let mut on = true;
        let mut at = Some(id);
        while let Some(e) = at.and_then(|a| entries.get(&a)) {
            on &= e.enabled;
            at = e.parent;
        }
        let mut todo = vec![(id, on)];
        while let Some((id, on)) = todo.pop() {
            let Some(e) = entries.get(&id) else { continue };
            let on = on && e.enabled;
            match (&e.parts, e.view.downcast_ref::<UIControl>()) {
                (Parts::Number(n), _) => {
                    n.field.setEnabled(on);
                    n.stepper.setEnabled(on);
                }
                (Parts::Expander(x), _) => x.header.setEnabled(on),
                (_, Some(c)) => c.setEnabled(on),
                (Parts::Rows { table, .. }, _) => {
                    table.setAllowsSelection(on);
                    table.setAlpha(if on { 1.0 } else { 0.5 });
                }
                _ if e.kind == WidgetKind::TextEdit => {
                    if let Some(t) = e.view.downcast_ref::<UITextView>() {
                        t.setEditable(on);
                    }
                }
                _ => {}
            }
            todo.extend(e.children.iter().map(|c| (*c, on)));
        }
    }

    // ── Propriétés ──────────────────────────────────────────────────────

    fn set(&self, id: WidgetId, prop: Prop) {
        let Some(kind) = self.entries.borrow().get(&id).map(|e| e.kind) else {
            return;
        };
        let done = self.set_layout(id, kind, &prop) || self.set_tree(id, &prop) || {
            let mut entries = self.entries.borrow_mut();
            match entries.get_mut(&id) {
                Some(e) => self.set_common(id, e, &prop) || self.set_own(id, e, &prop),
                None => true,
            }
        };
        if !done {
            report_unsupported_prop(Platform::IOS, kind, &prop);
        }
        if matches!(prop, Prop::Expanded(_) | Prop::Subtitle(_)) {
            self.chrome(id);
            self.pages(id);
        }
        if let Prop::Text(_) = prop {
            self.relabel(id);
        }
    }

    /// Propriétés de mise en page.
    fn set_layout(&self, id: WidgetId, kind: WidgetKind, prop: &Prop) -> bool {
        let mut tree = self.tree.borrow_mut();
        let Some(n) = tree.nodes.get_mut(&id.0) else {
            return true;
        };
        match prop {
            Prop::HExpand(v) => n.hexpand = Some(*v),
            Prop::VExpand(v) => n.vexpand = Some(*v),
            Prop::HAlign(a) => {
                n.halign = *a;
                let align = match a {
                    Align::Center => NSTextAlignment::Center,
                    Align::End => NSTextAlignment::Right,
                    _ => NSTextAlignment::Natural,
                };
                if kind == WidgetKind::Label {
                    if let Some(l) = self
                        .entries
                        .borrow()
                        .get(&id)
                        .and_then(|e| e.view.downcast_ref::<UILabel>().map(retain))
                    {
                        l.setTextAlignment(align);
                    }
                }
            }
            Prop::VAlign(a) => n.valign = *a,
            Prop::Margins(m) if kind == WidgetKind::Window => n.padding = edges(m),
            Prop::Margins(m) => n.margins = edges(m),
            Prop::Padding(m)
                if kind.is_container()
                    && !matches!(kind, WidgetKind::Expander | WidgetKind::TabView) =>
            {
                n.padding = edges(m)
            }
            Prop::MinSize { width, height } => {
                n.min = Size::new((*width).max(0) as f64, (*height).max(0) as f64)
            }
            Prop::MaxWidth(w) => n.max_width = (*w > 0).then_some(*w as f64),
            Prop::GridCell {
                row,
                column,
                row_span,
                column_span,
            } => {
                let at = |v: i32| v.max(0) as usize;
                n.cell = (
                    at(*row),
                    at(*column),
                    at(*row_span).max(1),
                    at(*column_span).max(1),
                );
            }
            Prop::Spacing(s)
                if matches!(
                    kind,
                    WidgetKind::Box(_) | WidgetKind::Card | WidgetKind::Grid | WidgetKind::Flow
                ) =>
            {
                (n.spacing, n.row_spacing, n.column_spacing) = (*s as f64, *s as f64, *s as f64);
            }
            Prop::RowSpacing(s) if kind == WidgetKind::Grid => n.row_spacing = *s as f64,
            Prop::ColumnSpacing(s) if kind == WidgetKind::Grid => n.column_spacing = *s as f64,
            Prop::Homogeneous(h)
                if matches!(
                    kind,
                    WidgetKind::Box(_) | WidgetKind::Card | WidgetKind::Grid
                ) =>
            {
                n.homogeneous = *h
            }
            Prop::Homogeneous(false) => {}
            Prop::SplitPosition(p) if matches!(kind, WidgetKind::Splitter(_)) => {
                n.split = (*p >= 0).then_some(*p as f64)
            }
            Prop::SplitKeep(p) if matches!(kind, WidgetKind::Splitter(_)) => {
                n.keep_end = *p == SplitPane::End
            }
            _ => return false,
        }
        true
    }

    /// Propriétés qui touchent plusieurs widgets.
    fn set_tree(&self, id: WidgetId, prop: &Prop) -> bool {
        match prop {
            Prop::Visible(on) => {
                if let Some(n) = self.tree.borrow_mut().nodes.get_mut(&id.0) {
                    n.visible = *on;
                }
                self.show(id);
            }
            Prop::Enabled(on) => {
                if let Some(e) = self.entries.borrow_mut().get_mut(&id) {
                    e.enabled = *on;
                }
                self.enable(id);
            }
            Prop::CurrentPage(page)
                if self
                    .entries
                    .borrow()
                    .get(&id)
                    .is_some_and(|e| matches!(e.kind, WidgetKind::Stack | WidgetKind::TabView)) =>
            {
                if !self.show_page(id, *page) {
                    self.pages(id);
                }
            }
            Prop::AccessibleLabelledBy(label) => {
                if let Some(e) = self.entries.borrow_mut().get_mut(&id) {
                    e.labelled_by = *label;
                }
                if let Some(l) = label {
                    self.relabel(*l);
                }
            }
            _ => return false,
        }
        true
    }

    /// UIKit n'a pas de relation « étiqueté par » : le nom suit le texte de
    /// l'étiquette.
    fn relabel(&self, label: WidgetId) {
        let entries = self.entries.borrow();
        let Some(text) = entries.get(&label).map(|l| ns(&l.look.text)) else {
            return;
        };
        for e in entries.values().filter(|e| e.labelled_by == Some(label)) {
            widgets::focus_view(e).setAccessibilityLabel(Some(&text), self.mtm);
        }
    }

    fn set_common(&self, id: WidgetId, e: &mut Entry, prop: &Prop) -> bool {
        let v = e.view.clone();
        let mtm = self.mtm;
        let popup_or_window = matches!(e.parts, Parts::Window(_) | Parts::Popup(_));
        match prop {
            // Affichée par le pointeur d'un iPad ; lue par VoiceOver sinon.
            Prop::Tooltip(t) => match v.downcast_ref::<UIControl>() {
                Some(c) => c.setToolTip((!t.is_empty()).then(|| ns(t)).as_deref()),
                None => v.setAccessibilityHint(Some(&ns(t)), mtm),
            },
            Prop::Opacity(o) => v.setAlpha(o.clamp(0.0, 1.0)),
            Prop::Translation { x, y } => {
                let t = v.transform();
                v.setTransform(CGAffineTransform {
                    tx: *x,
                    ty: *y,
                    ..t
                });
            }
            Prop::Scale { x, y } => {
                let t = v.transform();
                v.setTransform(CGAffineTransform { a: *x, d: *y, ..t });
            }
            // Le centre suit au prochain placement (voir `put`).
            Prop::TransformOrigin { x, y } => v.layer().setAnchorPoint(CGPoint::new(*x, *y)),
            Prop::ContextMenu(m) => {
                // Un texte modifiable a déjà le menu d'édition du système.
                if e.kind == WidgetKind::TextEdit {
                    return m.is_none();
                }
                e.context_menu = m.clone();
                let ready = v
                    .interactions()
                    .iter()
                    .any(|i| i.isKindOfClass(UIContextMenuInteraction::class()));
                // Canvas et listes ont déjà leur interaction.
                if m.is_some() && !ready && !matches!(e.parts, Parts::Rows { .. }) {
                    e.delegate
                        .get_or_insert_with(|| Delegate::new(mtm, id))
                        .add_context_menu(&v);
                    v.setUserInteractionEnabled(true);
                }
            }
            Prop::PopupMenu { menu, x, y } => {
                if !menus::fill_opening(id, menu) {
                    let (menu, x, y) = (menu.clone(), *x as f64, *y as f64);
                    let view = objc2::rc::Weak::from_retained(&v);
                    // Après l'événement en cours : une feuille ne s'ouvre pas
                    // pendant qu'une autre se ferme.
                    self.later(move || {
                        if let Some(v) = view.load() {
                            menus::sheet(&v, id, &menu, x, y);
                        }
                    });
                }
            }
            Prop::Focus => {
                let target = widgets::focus_view(e);
                self.later(move || {
                    target.becomeFirstResponder();
                });
            }
            Prop::ReportTouch(on) => widgets::raw_touch(e, id, *on),
            Prop::Clickable(on) if !popup_or_window => {
                let tap = v.gestureRecognizers().and_then(|l| {
                    l.iter()
                        .find(|g| g.name().is_some_and(|n| n.to_string() == "nativeui.clic"))
                });
                if let Some(t) = tap {
                    t.setEnabled(*on);
                } else if *on {
                    let target = super::classes::Target::new(mtm, move |_| {
                        super::emit(UiEvent::Clicked(id))
                    });
                    // SAFETY : la cible est retenue par `keep`.
                    let tap = unsafe {
                        UITapGestureRecognizer::initWithTarget_action(
                            UITapGestureRecognizer::alloc(mtm),
                            Some(&target),
                            Some(super::classes::Target::action()),
                        )
                    };
                    tap.setName(Some(&ns("nativeui.clic")));
                    v.addGestureRecognizer(&tap);
                    v.setUserInteractionEnabled(true);
                    e.keep.push(objc2::rc::Retained::into_super(target));
                }
                if *on {
                    v.setAccessibilityTraits(
                        v.accessibilityTraits(mtm) | unsafe { UIAccessibilityTraitButton },
                        mtm,
                    );
                }
            }
            // Fournis par l'application pour ses feuilles de style.
            Prop::StyleClass(_) => {}
            Prop::AcceptDrops(on) => return !on,
            Prop::AnimatedChildren(on) => e.animated = *on,
            Prop::Material(m) => return *m == NativeMaterial::Solid || material(e, *m),
            Prop::AccessibleName(n) => {
                widgets::focus_view(e).setAccessibilityLabel(Some(&ns(n)), mtm)
            }
            Prop::AccessibleDescription(d) => {
                widgets::focus_view(e).setAccessibilityHint(Some(&ns(d)), mtm)
            }
            Prop::AccessibleHidden(h) => v.setAccessibilityElementsHidden(*h, mtm),
            Prop::AccessibleRole(r) => role(&v, *r),
            Prop::AccessibleState(s) => {
                // SAFETY : constantes d'UIKit.
                let selected = unsafe { UIAccessibilityTraitSelected };
                if let Some(on) = s.selected {
                    let t = v.accessibilityTraits(mtm);
                    v.setAccessibilityTraits(if on { t | selected } else { t & !selected }, mtm);
                }
                let value = match (s.checked, s.expanded) {
                    (Some(true), _) => Some(super::label("coché", "checked")),
                    (Some(false), _) => Some(super::label("non coché", "not checked")),
                    (_, Some(true)) => Some(super::label("déplié", "expanded")),
                    (_, Some(false)) => Some(super::label("replié", "collapsed")),
                    _ => None,
                };
                if let Some(t) = value {
                    v.setAccessibilityValue(Some(&ns(&t)), mtm);
                }
                return !(s.busy || s.invalid || s.required);
            }
            _ => return false,
        }
        true
    }

    fn set_own(&self, id: WidgetId, e: &mut Entry, prop: &Prop) -> bool {
        match &e.parts {
            Parts::Window(w) => return w.set(prop),
            Parts::Popup(p) => return p.set(prop),
            Parts::Number(n) if n.set(prop) => return true,
            Parts::Expander(x) => return x.set(prop),
            Parts::Info(i) => return i.set(prop),
            Parts::Tabs(t) => {
                if let Prop::Tabs(items) = prop {
                    *t.items.borrow_mut() = items.clone();
                    t.refresh(id, e.page);
                    return true;
                }
                return false;
            }
            Parts::Rows { table, rows, tree } => match prop {
                Prop::ListItems(items) => rows.set_rows(table, items.iter().map(row).collect()),
                Prop::ListItemsSplice {
                    index,
                    remove,
                    insert,
                } => rows.splice(table, *index, *remove, insert.iter().map(row).collect()),
                Prop::SelectedIndex(i) => rows.select(table, *i),
                Prop::TreeItems(items) => {
                    *tree.items.borrow_mut() = items.clone();
                    rows.set_rows(table, tree.rows());
                    rows.select(table, tree.selected_row());
                }
                Prop::SelectedItem(i) => {
                    tree.selected.set(*i);
                    rows.select(table, tree.selected_row());
                }
                Prop::Compact(on) => rows.set_compact(table, *on),
                Prop::Wrap(on) => return !on,
                _ => return false,
            },
            Parts::Combo { items, selected } => match prop {
                Prop::Items(list) => {
                    *items.borrow_mut() = list.clone();
                    if selected.get().is_none() && !list.is_empty() {
                        selected.set(Some(0));
                    }
                    widgets::combo(e, id);
                }
                Prop::SelectedIndex(i) => {
                    selected.set(*i);
                    widgets::combo(e, id);
                }
                _ => return false,
            },
            _ => return self.set_view(id, e, prop),
        }
        true
    }

    fn set_view(&self, id: WidgetId, e: &mut Entry, prop: &Prop) -> bool {
        use WidgetKind as K;
        let (v, kind) = (e.view.clone(), e.kind);
        let l = &mut e.look;
        match prop {
            Prop::Text(t) => {
                l.text = t.clone();
                match kind {
                    K::Label | K::Badge => {
                        v.downcast_ref::<UILabel>().unwrap().setText(Some(&ns(t)))
                    }
                    K::LineEdit | K::PasswordField | K::SearchField => {
                        let f = v.downcast_ref::<UITextField>().unwrap();
                        // Remettre le même texte déplacerait le curseur.
                        if f.text().is_none_or(|old| old.to_string() != *t) {
                            f.setText(Some(&ns(t)));
                        }
                    }
                    K::TextEdit => {
                        let f = v.downcast_ref::<UITextView>().unwrap();
                        if f.text().to_string() != *t {
                            f.setText(Some(&ns(t)));
                        }
                    }
                    K::Button | K::CheckBox => widgets::refresh(e, id),
                    _ => return false,
                }
                return true;
            }
            Prop::Placeholder(t) => {
                let Some(f) = v.downcast_ref::<UITextField>() else {
                    return false;
                };
                f.setPlaceholder(Some(&ns(t)));
                return true;
            }
            Prop::Keyboard(k) => {
                l.hint = *k;
                let Some(f) = v.downcast_ref::<UITextField>() else {
                    return false;
                };
                widgets::keyboard(f, kind, *k);
                return true;
            }
            Prop::Wrap(on) => {
                match (v.downcast_ref::<UILabel>(), kind) {
                    (Some(l), _) => l.setNumberOfLines(if *on { 0 } else { 1 }),
                    // `UITextView` va toujours à la ligne.
                    (None, K::TextEdit | K::RichText) => return *on,
                    _ => return false,
                }
                return true;
            }
            Prop::Framed(on) => return widgets::framed(e, *on),
            Prop::Selectable(on) => {
                let Some(t) = v.downcast_ref::<UITextView>() else {
                    return !on;
                };
                t.setSelectable(*on);
                return true;
            }
            Prop::Value(x) => {
                let (min, max, _) = l.range.unwrap_or((0.0, 1.0, 0.0));
                match kind {
                    K::Slider => v.downcast_ref::<UISlider>().unwrap().setValue(*x as f32),
                    K::ProgressBar => {
                        let part = if max > min {
                            (x - min) / (max - min)
                        } else {
                            0.0
                        };
                        v.downcast_ref::<UIProgressView>()
                            .unwrap()
                            .setProgress(part.clamp(0.0, 1.0) as f32);
                    }
                    _ => return false,
                }
                return true;
            }
            Prop::Range { min, max, step } => {
                l.range = Some((*min, *max, *step));
                let Some(s) = v.downcast_ref::<UISlider>() else {
                    return false;
                };
                s.setMinimumValue(*min as f32);
                s.setMaximumValue(*max as f32);
                return true;
            }
            Prop::Date(d) => {
                let Some(p) = v.downcast_ref::<UIDatePicker>() else {
                    return false;
                };
                // `UIDatePicker` montre toujours une date : `None` laisse celle
                // du jour.
                if let Some((y, m, d)) = d {
                    let c = NSDateComponents::new();
                    c.setYear(*y as NSInteger);
                    c.setMonth(*m as NSInteger);
                    c.setDay(*d as NSInteger);
                    if let Some(date) = NSCalendar::currentCalendar().dateFromComponents(&c) {
                        p.setDate(&date);
                    }
                }
                return true;
            }
            Prop::Items(list) => {
                let Some(s) = v.downcast_ref::<UISegmentedControl>() else {
                    return false;
                };
                let old = s.selectedSegmentIndex();
                s.removeAllSegments();
                for (i, t) in list.iter().enumerate() {
                    s.insertSegmentWithTitle_atIndex_animated(Some(&ns(t)), i, false);
                }
                s.setSelectedSegmentIndex(if old < list.len() as NSInteger {
                    old
                } else {
                    -1
                });
                return true;
            }
            Prop::SelectedIndex(i) => {
                let Some(s) = v.downcast_ref::<UISegmentedControl>() else {
                    return false;
                };
                s.setSelectedSegmentIndex(i.map_or(-1, |i| i as NSInteger));
                return true;
            }
            Prop::ImageData(data) => {
                let Some(i) = v.downcast_ref::<UIImageView>().filter(|_| kind == K::Image) else {
                    return false;
                };
                i.setImage(data.as_ref().and_then(super::services::image).as_deref());
                return true;
            }
            Prop::Checked(on) => {
                l.checked = *on;
                match kind {
                    K::Switch => v.downcast_ref::<UISwitch>().unwrap().setOn(*on),
                    K::Spinner => {
                        let s = v.downcast_ref::<UIActivityIndicatorView>().unwrap();
                        if *on {
                            s.startAnimating()
                        } else {
                            s.stopAnimating()
                        }
                    }
                    K::Button | K::CheckBox => widgets::refresh(e, id),
                    _ => return false,
                }
                return true;
            }
            Prop::StackTransition(t) => {
                e.transition = *t;
                return kind == K::Stack;
            }
            Prop::FollowEnd(on) => {
                l.follow_end = *on;
                return kind == K::ScrollArea;
            }
            Prop::ReportViewport(on) => {
                let Some(s) = v
                    .downcast_ref::<UIScrollView>()
                    .filter(|_| kind == K::ScrollArea)
                else {
                    return false;
                };
                if *on {
                    let d = e
                        .delegate
                        .get_or_insert_with(|| Delegate::new(self.mtm, id));
                    // SAFETY : référence faible ; l'entrée retient le délégué.
                    unsafe { s.setDelegate(Some(ProtocolObject::from_ref(&**d))) };
                    // Hauteur visible du départ, une fois la vue placée.
                    let s = objc2::rc::Weak::from_retained(&retain(s));
                    self.later(move || {
                        if let Some(s) = s.load() {
                            super::emit(UiEvent::ViewportChanged {
                                id,
                                offset: s.contentOffset().y,
                                height: UIView::bounds(&s).size.height,
                            });
                        }
                    });
                } else {
                    // SAFETY : aucune référence.
                    unsafe { s.setDelegate(None) };
                }
                return true;
            }
            Prop::ScrollOffset(y) => {
                if v.downcast_ref::<UIScrollView>()
                    .filter(|_| kind == K::ScrollArea)
                    .is_none()
                {
                    return false;
                }
                // Le contenu demandé peut ne pas encore être mis en page.
                let (view, y) = (objc2::rc::Weak::from_retained(&v), *y);
                self.later(move || {
                    if let Some(v) = view.load() {
                        if let Some(s) = v.downcast_ref::<UIScrollView>() {
                            let end =
                                (s.contentSize().height - UIView::bounds(s).size.height).max(0.0);
                            s.setContentOffset(CGPoint::new(0.0, y.clamp(0.0, end)));
                        }
                    }
                });
                return true;
            }
            Prop::DrawOps(_)
            | Prop::CanvasFont(_)
            | Prop::CaretRect(..)
            | Prop::CapturedShortcuts(_)
            | Prop::Cursor(_) => {
                let Some(c) = v.downcast_ref::<Canvas>() else {
                    return false;
                };
                match prop {
                    Prop::DrawOps(ops) => c.set_ops(ops.clone()),
                    Prop::CanvasFont(f) => c.set_font(f),
                    Prop::CapturedShortcuts(s) => c.set_captured(s.clone()),
                    Prop::CaretRect(..) => c.set_editor(),
                    // Le pointeur d'un iPad garde sa forme.
                    _ => {}
                }
                return true;
            }
            // ── Apparence ──
            Prop::Icon(i) => l.icon = Some(*i),
            Prop::IconSize(s) => l.icon_size = Some(*s),
            Prop::ButtonStyle(s) => l.button = *s,
            Prop::ButtonMenu(m) => l.menu = m.clone(),
            Prop::Compact(on) => l.compact = *on,
            Prop::Tone(t) => l.tone = Some(*t),
            Prop::TextStyle(s) => l.text_style = Some(*s),
            Prop::Spans(s) => l.spans = s.clone(),
            Prop::Foreground(c) => l.foreground = *c,
            Prop::Background(c) => l.background = *c,
            Prop::Tint(c) => l.tint = *c,
            Prop::CornerRadius(r) => l.radius = Some(*r),
            Prop::Border(b) => {
                l.border = *b;
                if b.is_none() {
                    v.layer().setBorderWidth(0.0);
                }
            }
            _ => return false,
        }
        widgets::refresh(e, id);
        match prop {
            Prop::Icon(_) | Prop::IconSize(_) => matches!(kind, K::Icon | K::Button),
            Prop::ButtonStyle(_) | Prop::ButtonMenu(_) | Prop::Compact(_) => kind == K::Button,
            Prop::Tone(_) => matches!(
                kind,
                K::Label
                    | K::Badge
                    | K::RichText
                    | K::TextEdit
                    | K::Icon
                    | K::ProgressBar
                    | K::Button
            ),
            Prop::Foreground(_) => matches!(
                kind,
                K::Label | K::Badge | K::RichText | K::TextEdit | K::Icon | K::Button
            ),
            Prop::TextStyle(_) => matches!(kind, K::Label | K::RichText | K::TextEdit | K::Button),
            Prop::Spans(_) => kind == K::RichText,
            Prop::Tint(_) => matches!(kind, K::Button | K::Card),
            _ => true,
        }
    }

    /// `f` au tour de boucle suivant, sur le thread principal.
    pub(crate) fn later(&self, f: impl FnOnce() + 'static) {
        dispatch2::DispatchQueue::main().exec_async(super::services::on_main(f));
    }
}

/// Fond translucide du système derrière une carte.
fn material(e: &Entry, m: NativeMaterial) -> bool {
    if e.kind != WidgetKind::Card {
        return false;
    }
    let mtm = e.view.mtm();
    let effect: objc2::rc::Retained<UIVisualEffect> = match m {
        NativeMaterial::LiquidGlass(s) if objc2::available!(ios = 26.0) => {
            let style = if s == GlassStyle::Clear {
                UIGlassEffectStyle::Clear
            } else {
                UIGlassEffectStyle::Regular
            };
            objc2::rc::Retained::into_super(UIGlassEffect::effectWithStyle(style, mtm))
        }
        NativeMaterial::Vibrancy(k) => {
            let style = match k {
                VibrancyKind::Menu | VibrancyKind::Popover => UIBlurEffectStyle::SystemMaterial,
                VibrancyKind::HudWindow => UIBlurEffectStyle::SystemThickMaterial,
                _ => UIBlurEffectStyle::SystemThinMaterial,
            };
            objc2::rc::Retained::into_super(UIBlurEffect::effectWithStyle(style, mtm))
        }
        _ => return false,
    };
    for v in e
        .view
        .subviews()
        .iter()
        .filter(|v| v.downcast_ref::<UIVisualEffectView>().is_some())
    {
        v.removeFromSuperview();
    }
    let v = UIVisualEffectView::initWithEffect(UIVisualEffectView::alloc(mtm), Some(&effect));
    v.setFrame(e.view.bounds());
    v.setAutoresizingMask(UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight);
    v.layer().setCornerRadius(e.view.layer().cornerRadius());
    v.setClipsToBounds(true);
    e.view.insertSubview_atIndex(&v, 0);
    e.view.setBackgroundColor(Some(&UIColor::clearColor()));
    true
}

fn role(v: &UIView, r: AccessibleRole) {
    use AccessibleRole as R;
    let mtm = v.mtm();
    // SAFETY : constantes d'UIKit.
    let traits = unsafe {
        match r {
            R::Button | R::MenuItem | R::CheckBox | R::Switch | R::RadioButton | R::Tab => {
                UIAccessibilityTraitButton
            }
            R::Link => UIAccessibilityTraitLink,
            R::Heading(_) => UIAccessibilityTraitHeader,
            R::Image => UIAccessibilityTraitImage,
            R::Label => UIAccessibilityTraitStaticText,
            R::SearchInput => UIAccessibilityTraitSearchField,
            R::Slider => UIAccessibilityTraitAdjustable,
            R::Status | R::ProgressBar => UIAccessibilityTraitUpdatesFrequently,
            _ => UIAccessibilityTraitNone,
        }
    };
    match r {
        R::Presentation => v.setIsAccessibilityElement(false, mtm),
        R::Generic
        | R::Group
        | R::List
        | R::Tree
        | R::TabList
        | R::TabPanel
        | R::Toolbar
        | R::Menu
        | R::Dialog
        | R::Alert => {}
        _ => {
            v.setIsAccessibilityElement(true, mtm);
            v.setAccessibilityTraits(traits, mtm);
        }
    }
}
