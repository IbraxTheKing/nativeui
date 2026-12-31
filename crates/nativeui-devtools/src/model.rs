//! Un widget tel que l'application l'a décrit : la dernière valeur de chaque
//! propriété, gestes de l'utilisateur compris.

use std::collections::{BTreeMap, HashMap};

use nativeui_platform::*;

pub struct Widget {
    pub kind: WidgetKind,
    pub parent: Option<WidgetId>,
    pub children: Vec<WidgetId>,
    pub props: BTreeMap<String, Prop>,
    pub classes: Vec<String>,
}

/// Nom de la propriété, sans formater les gros contenus.
pub fn name(p: &Prop) -> String {
    match p {
        Prop::DrawOps(_) => "DrawOps".into(),
        Prop::ImageData(_) => "ImageData".into(),
        Prop::ListItems(_) => "ListItems".into(),
        Prop::TreeItems(_) => "TreeItems".into(),
        Prop::Text(_) => "Text".into(),
        p => prop_name(p),
    }
}

/// Actions ponctuelles : jouées une fois, jamais gardées.
pub fn is_action(p: &Prop) -> bool {
    matches!(p, Prop::Focus | Prop::PopupMenu { .. } | Prop::Toast { .. } | Prop::ScrollOffset(_))
}

impl Widget {
    pub fn new(kind: WidgetKind) -> Self {
        Self { kind, parent: None, children: Vec::new(), props: BTreeMap::new(), classes: Vec::new() }
    }

    /// Garde la valeur d'une propriété.
    pub fn set(&mut self, p: Prop) {
        match p {
            Prop::StyleClass(c) => {
                if !self.classes.contains(&c) {
                    self.classes.push(c);
                }
            }
            Prop::ListItemsSplice { index, remove, insert } => {
                let mut list = self.list_items().to_vec();
                let at = index.min(list.len());
                let end = (at + remove).min(list.len());
                list.splice(at..end, insert);
                self.props.insert("ListItems".into(), Prop::ListItems(list));
            }
            Prop::Items(ref list) if self.kind == WidgetKind::ComboBox && !list.is_empty() && self.selected_index().is_none() => {
                self.props.insert("SelectedIndex".into(), Prop::SelectedIndex(Some(0)));
                self.props.insert("Items".into(), p);
            }
            p if is_action(&p) => {}
            p => {
                self.props.insert(name(&p), p);
            }
        }
    }

    pub fn prop(&self, name: &str) -> Option<&Prop> {
        self.props.get(name)
    }

    pub fn has_class(&self, c: &str) -> bool {
        self.classes.iter().any(|x| x == c)
    }

    /// Booléen, faux par défaut.
    pub fn on(&self, name: &str) -> bool {
        self.flag(name).unwrap_or(false)
    }

    pub fn flag(&self, name: &str) -> Option<bool> {
        use Prop::*;
        match self.prop(name)? {
            Checked(b) | Visible(b) | Enabled(b) | Wrap(b) | Elided(b) | Compact(b) | Expanded(b) | Closable(b) | BackEnabled(b) | SidebarVisible(b) | ReportViewport(b)
            | FollowEnd(b) => Some(*b),
            _ => None,
        }
    }

    pub fn string(&self, name: &str) -> &str {
        use Prop::*;
        match self.prop(name) {
            Some(Text(s) | Title(s) | Subtitle(s) | PageTitle(s) | SidebarTitle(s) | SelectedNavigation(s)) => s,
            _ => "",
        }
    }

    pub fn int(&self, name: &str) -> Option<i32> {
        match self.prop(name)? {
            Prop::IconSize(n) | Prop::CornerRadius(n) => Some(*n),
            _ => None,
        }
    }

    pub fn text_style(&self, default: TextStyle) -> TextStyle {
        if let Some(Prop::TextStyle(s)) = self.prop("TextStyle") { *s } else { default }
    }

    pub fn button_style(&self) -> ButtonStyle {
        if let Some(Prop::ButtonStyle(s)) = self.prop("ButtonStyle") { *s } else { ButtonStyle::default() }
    }

    pub fn spans(&self) -> &[TextSpan] {
        if let Some(Prop::Spans(s)) = self.prop("Spans") { s } else { &[] }
    }

    pub fn items(&self) -> Vec<String> {
        if let Some(Prop::Items(s)) = self.prop("Items") { s.clone() } else { Vec::new() }
    }

    pub fn list_items(&self) -> &[ListItem] {
        if let Some(Prop::ListItems(s)) = self.prop("ListItems") { s } else { &[] }
    }

    pub fn tree_items(&self) -> &[TreeItem] {
        if let Some(Prop::TreeItems(s)) = self.prop("TreeItems") { s } else { &[] }
    }

    pub fn navigation(&self) -> (&[NavItem], &[NavItem]) {
        if let Some(Prop::Navigation { items, footer }) = self.prop("Navigation") { (items, footer) } else { (&[], &[]) }
    }

    pub fn selected_index(&self) -> Option<usize> {
        if let Some(Prop::SelectedIndex(i)) = self.prop("SelectedIndex") { *i } else { None }
    }

    /// Page affichée d'une pile ou d'un `TabView`.
    pub fn page(&self) -> usize {
        if let Some(Prop::CurrentPage(i)) = self.prop("CurrentPage") { *i } else { 0 }
    }

    /// Lignes visibles d'une arborescence : rang dans `tree_items`, niveau.
    pub fn tree_lines(&self) -> Vec<(usize, u32)> {
        let items = self.tree_items();
        let mut children: HashMap<Option<u64>, Vec<usize>> = HashMap::new();
        for (i, it) in items.iter().enumerate() {
            children.entry(it.parent).or_default().push(i);
        }
        let mut lines = Vec::new();
        let mut stack: Vec<(usize, u32)> = children.get(&None).into_iter().flatten().rev().map(|i| (*i, 0)).collect();
        while let Some((i, level)) = stack.pop() {
            lines.push((i, level));
            if items[i].expanded {
                stack.extend(children.get(&Some(items[i].id)).into_iter().flatten().rev().map(|c| (*c, level + 1)));
            }
        }
        lines
    }

    /// Ce que le vrai backend UIKit sait appliquer (`uikit/props.rs`) : une
    /// propriété qu'il refuse est refusée ici aussi.
    pub fn accepts(&self, p: &Prop) -> bool {
        use Prop as P;
        use WidgetKind as K;
        let k = self.kind;
        let popup = matches!(k, K::Dialog | K::Popover);
        let text = matches!(k, K::Label | K::Badge | K::RichText | K::TextEdit);
        match p {
            // Mise en page, et ce que tout widget accepte.
            P::HExpand(_) | P::VExpand(_) | P::HAlign(_) | P::VAlign(_) | P::Margins(_) | P::MinSize { .. } | P::MaxWidth(_) | P::GridCell { .. } => true,
            P::Visible(_) | P::Enabled(_) | P::AccessibleLabelledBy(_) | P::Tooltip(_) | P::Opacity(_) | P::Translation { .. } | P::Scale { .. } | P::TransformOrigin { .. } => true,
            P::PopupMenu { .. } | P::Focus | P::ReportTouch(_) | P::StyleClass(_) | P::AcceptDrops(_) | P::AnimatedChildren(_) => true,
            P::AccessibleName(_) | P::AccessibleDescription(_) | P::AccessibleHidden(_) | P::AccessibleRole(_) | P::AccessibleState(_) => true,
            P::Padding(_) => k.is_container() && !matches!(k, K::Expander | K::TabView),
            P::Spacing(_) => matches!(k, K::Box(_) | K::Card | K::Grid | K::Flow),
            P::RowSpacing(_) | P::ColumnSpacing(_) => k == K::Grid,
            P::Homogeneous(on) => !on || matches!(k, K::Box(_) | K::Card | K::Grid),
            P::SplitPosition(_) | P::SplitKeep(_) => matches!(k, K::Splitter(_)),
            P::CurrentPage(_) => matches!(k, K::Stack | K::TabView),
            P::ContextMenu(m) => k != K::TextEdit || m.is_none(),
            P::Clickable(_) => k != K::Window && !popup,
            P::DragFiles(f) => k != K::Window || f.is_empty(),
            P::Material(m) => *m == NativeMaterial::Solid || (k == K::Card && matches!(m, NativeMaterial::LiquidGlass(_) | NativeMaterial::Vibrancy(_))),
            // Fenêtre, dialogue et bulle.
            P::Title(_) => matches!(k, K::Window | K::Expander | K::InfoBar) || popup,
            P::Subtitle(_) => matches!(k, K::Window | K::Expander | K::InfoBar),
            P::PageTitle(_)
            | P::SidebarTitle(_)
            | P::Navigation { .. }
            | P::SelectedNavigation(_)
            | P::SidebarVisible(_)
            | P::ToolbarActions(_)
            | P::MenuBar(_)
            | P::WindowShortcuts(_)
            | P::Search(_)
            | P::BackEnabled(_)
            | P::Toast { .. } => k == K::Window,
            P::DefaultSize { .. } => k == K::Window || popup,
            P::Owner(_) | P::ContentButtons(_) => popup,
            P::Compact(_) => matches!(k, K::Window | K::Button | K::ItemList | K::Tree),
            P::Background(_) => !popup && !matches!(k, K::NumberField | K::Expander | K::InfoBar | K::TabView | K::ItemList | K::Tree | K::ComboBox),
            // Contenu.
            P::Text(_) => matches!(k, K::Label | K::Badge | K::LineEdit | K::PasswordField | K::SearchField | K::TextEdit | K::Button | K::CheckBox | K::InfoBar),
            P::Placeholder(_) | P::Keyboard(_) => matches!(k, K::LineEdit | K::PasswordField | K::SearchField),
            P::Wrap(on) => match k {
                K::Label | K::Badge => true,
                K::TextEdit | K::RichText => *on,
                K::ItemList | K::Tree => !on,
                _ => false,
            },
            P::Elided(on) => matches!(k, K::Label | K::Badge) || !on,
            P::Framed(_) => k == K::TextEdit,
            P::Selectable(on) => matches!(k, K::RichText | K::TextEdit) || !on,
            P::Value(_) => matches!(k, K::Slider | K::ProgressBar | K::NumberField),
            P::Range { .. } => matches!(k, K::Slider | K::ProgressBar | K::NumberField),
            P::Digits(_) => k == K::NumberField,
            P::Date(_) => k == K::DatePicker,
            P::Items(_) => matches!(k, K::Segmented | K::ComboBox),
            P::SelectedIndex(_) => matches!(k, K::Segmented | K::ComboBox | K::ItemList | K::Tree),
            P::ListItems(_) | P::ListItemsSplice { .. } | P::TreeItems(_) | P::SelectedItem(_) => matches!(k, K::ItemList | K::Tree),
            P::Tabs(_) => k == K::TabView,
            P::ImageData(_) => k == K::Image,
            P::Checked(_) => matches!(k, K::Switch | K::Spinner | K::Button | K::CheckBox),
            P::Expanded(_) => k == K::Expander,
            P::StackTransition(_) => k == K::Stack,
            P::FollowEnd(_) | P::ReportViewport(_) | P::ScrollOffset(_) => k == K::ScrollArea,
            P::DrawOps(_) | P::CanvasFont(_) | P::CaretRect(..) | P::CapturedShortcuts(_) | P::Cursor(_) => k == K::Canvas,
            P::Icon(_) | P::IconSize(_) => matches!(k, K::Icon | K::Button),
            P::ButtonStyle(_) | P::ButtonMenu(_) => k == K::Button,
            P::Tone(_) => text || matches!(k, K::Icon | K::ProgressBar | K::Button | K::InfoBar),
            P::Foreground(_) => text || matches!(k, K::Icon | K::Button),
            P::TextStyle(_) => matches!(k, K::Label | K::RichText | K::TextEdit | K::Button),
            P::Spans(_) => k == K::RichText,
            P::Tint(_) => matches!(k, K::Button | K::Card),
            P::Closable(_) | P::InfoAction(_) => k == K::InfoBar,
            P::CornerRadius(_) | P::Border(_) => k != K::Window && !popup,
            _ => false,
        }
    }
}

/// Propriété à garder après un geste.
pub fn kept(e: &UiEvent, widgets: &HashMap<WidgetId, Widget>) -> Option<(WidgetId, Prop)> {
    let kind = |id: &WidgetId| widgets.get(id).map(|w| w.kind);
    Some(match e {
        UiEvent::TextChanged(id, t) => (*id, Prop::Text(t.clone())),
        UiEvent::Toggled(id, on) => (*id, if kind(id) == Some(WidgetKind::Expander) { Prop::Expanded(*on) } else { Prop::Checked(*on) }),
        UiEvent::ValueChanged(id, v) => (*id, Prop::Value(*v)),
        UiEvent::SelectionChanged(id, i) if kind(id) == Some(WidgetKind::TabView) => (*id, Prop::CurrentPage((*i)?)),
        UiEvent::SelectionChanged(id, i) => (*id, Prop::SelectedIndex(*i)),
        UiEvent::DateChanged(id, d) => (*id, Prop::Date(*d)),
        UiEvent::NavigationSelected(id, page) => {
            // La recherche d'une barre d'onglets est un bouton, pas une page.
            let w = widgets.get(id)?;
            if w.has_class("tabs") && !w.navigation().0.iter().any(|i| i.id == *page) {
                return None;
            }
            (*id, Prop::SelectedNavigation(page.clone()))
        }
        UiEvent::SplitMoved(id, p) => (*id, Prop::SplitPosition(*p)),
        UiEvent::TreeSelected(id, i) => (*id, Prop::SelectedItem(*i)),
        UiEvent::TreeExpanded { id, item, expanded } => {
            let mut items = widgets.get(id)?.tree_items().to_vec();
            items.iter_mut().filter(|i| i.id == *item).for_each(|i| i.expanded = *expanded);
            (*id, Prop::TreeItems(items))
        }
        _ => return None,
    })
}
