//! Mise en page et dessin des widgets simulés.

use std::collections::HashMap;

use nativeui_backend_uikit::layout::{Arrange, Edges, Node as Cell, Placed, Size, Tree as Layout, HANDLE};
use nativeui_platform::{Align, ButtonStyle, Capability, Color, Margins, NativeMaterial, Orientation, Platform, Prop, SplitPane, StandardIcon as Std, TextStyle, Tone, WidgetId, WidgetKind as K};

use super::build::{self, Hole, Origin};
use super::profile::Look;
use super::scene::{Op, Rect, Scene};
use super::text::{markdown, plain, Font};
use super::tree::{prop, Tree, Widget};
use super::{Form, Note, NoteKind, Path, View};
use crate::document::Node;

/// Effet d'un clic sur une zone.
#[derive(Clone, PartialEq, Debug)]
pub enum Part {
    /// Bouton.
    Press,
    /// Bascule cet attribut, qui vaut ceci.
    Toggle(&'static str, bool),
    /// Choix d'une liste.
    Choose(usize),
    Tab(usize),
    /// Ouvre ou ferme une liste déroulante.
    Open,
    /// À côté d'une liste ouverte.
    Dismiss,
    Close,
    /// Bouton d'un champ numérique.
    Step(f64),
    /// Champ de texte.
    Focus,
    /// Clavier virtuel : le champ garde la main.
    Keyboard,
    /// Curseur, dont voici la piste.
    Slide(Rect),
    Split { area: Rect, horizontal: bool, keep_end: bool },
}

/// Zone sensible.
#[derive(Clone, Debug)]
pub struct Hit {
    pub rect: Rect,
    pub path: Path,
    pub part: Part,
}

pub struct Drawn {
    pub scene: Scene,
    pub hits: Vec<Hit>,
    pub scrolls: Vec<(Rect, Path, f64)>,
    pub notes: Vec<Note>,
}

/// Taille d'un contenu que seul le code remplit.
const STAND_IN: Size = Size::new(120.0, 48.0);
/// Place de la fenêtre dans la mise en page ; Core compte à partir de 1.
const WINDOW: u64 = u64::MAX;
/// Texte et icône d'un bouton.
const GAP: f64 = 8.0;

pub fn is_field(name: &str) -> bool {
    matches!(name, "LineEdit" | "PasswordField" | "SearchField" | "TextEdit")
}

fn edges(m: Margins) -> Edges {
    Edges { top: m.top as f64, right: m.right as f64, bottom: m.bottom as f64, left: m.left as f64 }
}

/// Texte d'un nombre, avec les décimales demandées.
fn number_text(v: f64, digits: Option<u32>) -> String {
    match digits {
        Some(d) => format!("{v:.*}", d.min(10) as usize),
        None => format!("{v}"),
    }
}

struct Painter<'a> {
    v: &'a View<'a>,
    look: Look,
    tree: &'a Tree,
    placed: HashMap<u64, Placed>,
    out: Drawn,
    /// Le contenu est plus haut que l'écran : une seule remarque le dit.
    overflow: bool,
    /// Opacité héritée.
    alpha: f64,
    enabled: bool,
    clip: Rect,
    /// Liste à ouvrir par-dessus tout le reste.
    open: Option<(Rect, Vec<String>, Option<usize>, Path)>,
}

/// Fenêtre demandée, entre des bornes raisonnables.
fn screen(v: &View) -> (f64, f64) {
    let o = v.options;
    if o.profile.form == Form::Desktop {
        let asked = |name| build::number(v.root, name).filter(|n| v.root.name == "Window" && *n > 0.0);
        let (w, h) = o.size.unwrap_or((asked("width").unwrap_or(o.profile.size.0), asked("height").unwrap_or(o.profile.size.1)));
        return (w.clamp(120.0, 4000.0), h.clamp(80.0, 4000.0));
    }
    let (w, h) = o.profile.size;
    if o.landscape { (h, w) } else { (w, h) }
}

pub fn draw(v: &View) -> Drawn {
    let (w, h) = screen(v);
    let tree = v.backend.tree.borrow();
    let all = Rect::new(0.0, 0.0, w, h);
    let mut p = Painter {
        v,
        look: v.look,
        tree: &tree,
        placed: HashMap::new(),
        out: Drawn { scene: Scene { width: w, height: h, ops: Vec::new() }, hits: Vec::new(), scrolls: Vec::new(), notes: Vec::new() },
        overflow: false,
        alpha: 1.0,
        enabled: true,
        clip: all,
        open: None,
    };
    p.fill(all, 0.0, p.look.window);
    let top = p.window_bar();
    let content = Rect::new(0.0, top, w, (h - top).max(0.0));
    if let Some(b) = &v.built {
        let mut layout = p.arrange(b.root);
        let measure = |id: u64, room: Size| p.measure(WidgetId(id), room);
        let placed = layout.layout(WINDOW, Size::new(content.w, content.h), &measure);
        // Une zone défilante se contente de la place qu'on lui laisse.
        layout.nodes.values_mut().filter(|n| n.arrange == Arrange::Scroll).for_each(|n| n.children.clear());
        let wanted = layout.natural(WINDOW, Size::new(content.w, f64::INFINITY), &measure).h;
        p.placed = placed.into_iter().map(|x| (x.id, x)).collect();
        if wanted > content.h + 1.0 {
            p.overflow = true;
            p.note(Vec::new(), NoteKind::Layout, format!("le contenu demande {} pixels de haut et l'écran en offre {} : le mettre dans une ScrollArea", wanted.ceil(), content.h.floor()));
        }
        p.clip = content;
        p.out.scene.ops.push(Op::Clip(content));
        p.widget(b.root, content.x, content.y);
        p.out.scene.ops.push(Op::Unclip);
        p.clip = all;
    }
    p.system_bars();
    p.popup();
    p.limits(top);
    if v.options.profile.form == Form::Desktop {
        p.stroke(all, 0.0, p.look.divider, 1.0);
    }
    p.out
}

impl Painter<'_> {
    fn widget_of(&self, id: WidgetId) -> &Widget {
        self.tree.widget(id)
    }

    fn origin(&self, id: WidgetId) -> Option<&Origin> {
        self.v.built.as_ref()?.origins.get(&id)
    }

    fn node(&self, path: &Path) -> Option<&Node> {
        path.iter().try_fold(self.v.root, |n, i| n.children.get(*i))
    }

    fn platform(&self) -> Platform {
        self.v.options.profile.platform
    }

    fn mobile(&self) -> bool {
        self.v.options.profile.is_mobile()
    }

    fn note(&mut self, path: Path, kind: NoteKind, message: impl Into<String>) {
        let n = Note { path, kind, message: message.into() };
        if !self.out.notes.contains(&n) {
            self.out.notes.push(n);
        }
    }

    // ── Mise en page ────────────────────────────────────────────────────

    fn arrange(&self, root: WidgetId) -> Layout {
        let mut t = Layout::default();
        let mut window = Cell::new(Arrange::Layer);
        window.children.push(root.0);
        t.nodes.insert(WINDOW, window);
        for (id, (kind, w)) in &self.tree.nodes {
            t.nodes.insert(id.0, self.cell(*id, *kind, w));
        }
        for (kind, w) in self.tree.nodes.values() {
            if matches!(kind, K::Stack | K::TabView) {
                let page = prop!(w, CurrentPage).unwrap_or(0);
                for (_, c) in w.children.iter().enumerate().filter(|(i, _)| *i != page) {
                    t.nodes.entry(c.0).and_modify(|n| n.off_page = true);
                }
            }
        }
        t
    }

    fn cell(&self, id: WidgetId, kind: K, w: &Widget) -> Cell {
        let hole = self.origin(id).is_some_and(|o| o.hole.is_some());
        let mut n = Cell::new(match kind {
            _ if hole => Arrange::Leaf,
            K::Box(o) => Arrange::Line { horizontal: o == Orientation::Horizontal },
            K::Card => Arrange::Line { horizontal: false },
            K::Grid => Arrange::Grid,
            K::Flow => Arrange::Flow,
            K::Splitter(o) => Arrange::Split { horizontal: o == Orientation::Horizontal },
            K::ScrollArea => Arrange::Scroll,
            K::Spacer => Arrange::Spacer,
            K::Stack | K::Overlay | K::TabView | K::Expander => Arrange::Layer,
            _ => Arrange::Leaf,
        });
        n.children = w.children.iter().map(|c| c.0).collect();
        match kind {
            K::Canvas | K::TabView => (n.hexpand, n.vexpand) = (Some(true), Some(true)),
            K::ItemList | K::Tree | K::TextEdit | K::ScrollArea => n.hexpand = Some(true),
            // Un contrôle garde sa taille ; un texte ou un champ prend la largeur.
            K::Button | K::Badge | K::Icon | K::Switch | K::Segmented | K::ComboBox | K::Spinner | K::DatePicker => n.halign = Align::Start,
            _ => {}
        }
        for p in &w.props {
            match p {
                Prop::Visible(v) => n.visible = *v,
                Prop::HExpand(v) => n.hexpand = Some(*v),
                Prop::VExpand(v) => n.vexpand = Some(*v),
                Prop::HAlign(a) => n.halign = *a,
                Prop::VAlign(a) => n.valign = *a,
                Prop::Margins(m) => n.margins = edges(*m),
                Prop::Padding(m) if kind.is_container() && !matches!(kind, K::Expander | K::TabView) => n.padding = edges(*m),
                Prop::MinSize { width, height } => n.min = Size::new((*width).max(0) as f64, (*height).max(0) as f64),
                Prop::MaxWidth(w) => n.max_width = (*w > 0).then_some(*w as f64),
                Prop::GridCell { row, column, row_span, column_span } => {
                    // Un numéro de ligne absurde ne doit pas réserver la mémoire qui va avec.
                    let at = |v: i32| v.clamp(0, 1000) as usize;
                    n.cell = (at(*row), at(*column), at(*row_span).max(1), at(*column_span).max(1));
                }
                Prop::Homogeneous(h) => n.homogeneous = *h,
                Prop::SplitPosition(p) => n.split = (*p >= 0).then_some(*p as f64),
                Prop::SplitKeep(p) => n.keep_end = *p == SplitPane::End,
                _ => {}
            }
        }
        let spacing = prop!(w, Spacing).map_or(0.0, |s| s as f64);
        n.spacing = spacing;
        n.row_spacing = prop!(w, RowSpacing).map_or(spacing, |s| s as f64);
        n.column_spacing = prop!(w, ColumnSpacing).map_or(spacing, |s| s as f64);
        match kind {
            K::TabView => n.padding.top = self.look.tabs,
            K::Expander => {
                let open = prop!(w, Expanded).unwrap_or(true);
                n.padding = Edges { top: self.expander_header(w), right: 16.0, bottom: if open && !w.children.is_empty() { 16.0 } else { 0.0 }, left: 16.0 };
                n.min.w = n.min.w.max(200.0);
                if !open {
                    n.children.clear();
                }
            }
            _ => {}
        }
        n
    }

    fn expander_header(&self, w: &Widget) -> f64 {
        let s = &self.look.scale;
        let subtitle = prop!(w, Subtitle).filter(|t| !t.is_empty()).map_or(0.0, |_| s.font(TextStyle::Caption).line);
        (s.font(TextStyle::Body).line + subtitle + 16.0).max(self.look.row + 4.0)
    }

    fn font(&self, kind: K, w: &Widget) -> Font {
        let default = if kind == K::Badge { TextStyle::Caption } else { TextStyle::Body };
        self.look.scale.font(prop!(w, TextStyle).unwrap_or(default))
    }

    fn body(&self) -> Font {
        self.look.scale.font(TextStyle::Body)
    }

    /// Hauteur et marge de côté d'un bouton.
    fn button_size(&self, w: &Widget) -> (f64, f64) {
        let (h, side) = self.look.button;
        match (prop!(w, Compact) == Some(true), prop!(w, ButtonStyle) == Some(ButtonStyle::Link)) {
            (true, _) => ((h * 0.75).round(), (side * 0.6).round()),
            (_, true) => (h, 4.0),
            _ => (h, side),
        }
    }

    /// Taille naturelle d'un widget sans enfant.
    fn measure(&self, id: WidgetId, room: Size) -> Size {
        let (kind, w) = (self.tree.kind(id), self.widget_of(id));
        if self.origin(id).is_some_and(|o| o.hole.is_some()) {
            return STAND_IN;
        }
        let l = &self.look;
        let body = self.body();
        let text = prop!(w, Text).unwrap_or_default();
        match kind {
            K::Label | K::RichText if self.is_markdown(id) => {
                let (mut width, mut height) = (0.0f64, 0.0);
                for (lines, font, indent, _) in self.blocks(&text, room.w) {
                    width = lines.iter().map(|t| font.width(t) + indent).fold(width, f64::max);
                    height += lines.len() as f64 * font.line + 8.0;
                }
                Size::new(width.ceil(), (height - 8.0).max(0.0))
            }
            K::Label | K::RichText => {
                let f = self.font(kind, w);
                let lines = self.lines(kind, w, &f, room.w);
                Size::new(lines.iter().map(|t| f.width(t)).fold(0.0, f64::max).ceil(), lines.len() as f64 * f.line)
            }
            K::Badge => {
                let f = self.font(kind, w);
                Size::new((f.width(&text) + 16.0).ceil(), f.line + 4.0)
            }
            K::Button => {
                let (h, side) = self.button_size(w);
                let icon = prop!(w, Icon).map(|_| self.icon_size(w));
                let inner = match (icon, text.is_empty()) {
                    (Some(i), true) => return Size::new(h.max(i + 8.0), h.max(i + 8.0)),
                    (Some(i), false) => i + GAP + self.font(kind, w).width(&text),
                    (None, _) => self.font(kind, w).width(&text),
                };
                Size::new((inner + 2.0 * side).ceil(), h.max(self.font(kind, w).line + 8.0))
            }
            K::LineEdit | K::PasswordField | K::SearchField => Size::new(200.0, l.field.0),
            K::TextEdit => Size::new(200.0, 96.0),
            K::Switch => Size::new(l.switch.0, if self.mobile() { l.switch.1.max(44.0) } else { l.switch.1 }),
            K::CheckBox => {
                let label = if text.is_empty() { 0.0 } else { GAP + body.width(&text) };
                Size::new((l.check + label).ceil(), if self.mobile() { l.button.0 } else { l.check.max(body.line) + 4.0 })
            }
            K::Slider => Size::new(120.0, l.slider),
            K::ProgressBar => Size::new(120.0, 4.0),
            K::NumberField => Size::new(if self.mobile() { 180.0 } else { 140.0 }, l.field.0),
            K::Icon => {
                let s = self.icon_size(w);
                Size::new(s, s)
            }
            K::ComboBox => {
                let items = prop!(w, Items).unwrap_or_default();
                let widest = items.iter().map(|t| body.width(t)).fold(24.0, f64::max);
                Size::new((widest + 2.0 * l.field.1 + 28.0).ceil(), l.button_drawn.max(l.field.0.min(l.button.0)))
            }
            K::Segmented => {
                let items = prop!(w, Items).unwrap_or_default();
                let widest = items.iter().map(|t| body.width(t)).fold(0.0, f64::max);
                Size::new(((widest + 24.0) * items.len() as f64).ceil(), if self.platform() == Platform::IOS { 32.0 } else { l.button_drawn })
            }
            K::DatePicker => Size::new((body.width("31/12/2026") + 2.0 * l.field.1 + 28.0).ceil(), l.button_drawn),
            K::Separator => Size::new(1.0, 1.0),
            K::Spinner => {
                // `min` agrandit ou réduit l'anneau : sa taille est celle demandée.
                let s = if w.props.iter().any(|p| matches!(p, Prop::MinSize { .. })) { 0.0 } else { 20.0 };
                Size::new(s, s)
            }
            K::InfoBar => {
                let inner = (room.w - self.info_sides(w)).max(40.0);
                let caption = l.scale.font(TextStyle::Body);
                let lines = if text.is_empty() { 0 } else { caption.wrap(&text, inner).len() };
                let title = f64::from(u8::from(prop!(w, Title).is_some_and(|t| !t.is_empty())));
                let widest = caption.width(&text).max(l.scale.font(TextStyle::Strong).width(&prop!(w, Title).unwrap_or_default()));
                Size::new((widest + self.info_sides(w)).ceil(), (title + lines as f64) * body.line + 24.0)
            }
            _ => Size::default(),
        }
    }

    /// Place de l'icône, des marges et de la croix d'une `InfoBar`.
    fn info_sides(&self, w: &Widget) -> f64 {
        24.0 + 16.0 + 12.0 + if prop!(w, Closable) == Some(true) { 32.0 } else { 0.0 }
    }

    fn icon_size(&self, w: &Widget) -> f64 {
        prop!(w, IconSize).unwrap_or(self.look.icon).clamp(1, 1024) as f64
    }

    fn is_markdown(&self, id: WidgetId) -> bool {
        self.origin(id).is_some_and(|o| o.name == "Markdown")
    }

    fn blocks(&self, text: &str, room: f64) -> Vec<(Vec<String>, Font, f64, TextStyle)> {
        let block = |b: super::text::Block| {
            let f = self.look.scale.font(b.style);
            (f.wrap(&b.text, (room - b.indent).max(1.0)), f, b.indent, b.style)
        };
        markdown(text).into_iter().map(block).collect()
    }

    fn lines(&self, kind: K, w: &Widget, f: &Font, room: f64) -> Vec<String> {
        let text = prop!(w, Text).unwrap_or_default();
        let text = if kind == K::RichText { plain(&text) } else { text };
        if prop!(w, Wrap).unwrap_or(kind == K::RichText) {
            // La tolérance absorbe l'arrondi d'une largeur calculée au plus juste.
            return f.wrap(&text, room + 0.5);
        }
        text.split('\n').map(String::from).collect()
    }

    // ── Tracés ──────────────────────────────────────────────────────────

    fn shade(&self, c: Color) -> Color {
        c.with_alpha((c.a as f64 * self.alpha).round() as u8)
    }

    fn rect(&mut self, rect: Rect, radius: f64, fill: Option<Color>, stroke: Option<(Color, f64)>, dashed: bool) {
        let radius = radius.min(rect.w / 2.0).min(rect.h / 2.0).max(0.0);
        let (fill, stroke) = (fill.map(|c| self.shade(c)), stroke.map(|(c, w)| (self.shade(c), w)));
        if fill.is_some_and(|c| c.a > 0) || stroke.is_some_and(|(c, w)| c.a > 0 && w > 0.0) {
            self.out.scene.ops.push(Op::Rect { rect, radius, fill, stroke, dashed });
        }
    }

    fn fill(&mut self, rect: Rect, radius: f64, c: Color) {
        self.rect(rect, radius, Some(c), None, false);
    }

    fn stroke(&mut self, rect: Rect, radius: f64, c: Color, width: f64) {
        self.rect(rect, radius, None, Some((c, width)), false);
    }

    fn text(&mut self, x: f64, y: f64, text: impl Into<String>, font: Font, c: Color, align: f64) {
        let text = text.into();
        if !text.is_empty() {
            let color = self.shade(c);
            self.out.scene.ops.push(Op::Text { x, y, text, font, color, align });
        }
    }

    fn icon(&mut self, rect: Rect, icon: Std, c: Color) {
        let color = self.shade(c);
        self.out.scene.ops.push(Op::Icon { rect, icon, color });
    }

    /// Texte sur une ligne, coupé et signalé s'il ne tient pas.
    fn label(&mut self, path: &Path, area: Rect, text: &str, font: Font, c: Color, align: f64) {
        let shown = font.fit(text, area.w);
        if shown != text {
            self.note(path.clone(), NoteKind::Layout, format!("texte coupé, faute de place : « {text} »"));
        }
        self.text(area.x + align * area.w, area.middle(), shown, font, c, align);
    }

    fn hit(&mut self, rect: Rect, path: &Path, part: Part) {
        let seen = rect.cut(&self.clip);
        if self.enabled && seen.w > 0.0 && seen.h > 0.0 {
            self.out.hits.push(Hit { rect: seen, path: path.clone(), part });
        }
    }

    // ── Widgets ─────────────────────────────────────────────────────────

    /// Dessine un widget et son contenu ; `x`, `y` : coin de son parent.
    fn widget(&mut self, id: WidgetId, x: f64, y: f64) {
        let Some(at) = self.placed.get(&id.0).copied() else { return };
        let kind = self.tree.kind(id);
        let w = self.widget_of(id).clone();
        let origin = self.origin(id).cloned();
        let path = origin.as_ref().map(|o| o.path.clone()).unwrap_or_default();
        let (dx, dy) = w.props.iter().find_map(|p| if let Prop::Translation { x, y } = p { Some((*x, *y)) } else { None }).unwrap_or_default();
        let r = Rect::new(x + at.x + dx, y + at.y + dy, at.w, at.h);
        let (alpha, enabled) = (self.alpha, self.enabled);
        self.alpha *= prop!(w, Opacity).unwrap_or(1.0);
        if prop!(w, Enabled) == Some(false) && self.enabled {
            self.enabled = false;
            self.alpha *= 0.4;
        }
        if (at.w < 1.0 || at.h < 1.0) && !w.children.is_empty() | !kind.is_container() && !matches!(kind, K::Spacer | K::Separator) && prop!(w, Text).is_none_or(|t| !t.is_empty()) {
            if !self.overflow {
                self.note(path.clone(), NoteKind::Layout, "n'a plus de place sur cet écran");
            }
            (self.alpha, self.enabled) = (alpha, enabled);
            return;
        }
        match origin.as_ref().and_then(|o| o.hole) {
            Some(h) => self.stand_in(origin.as_ref(), h, r),
            None => {
                self.surface(kind, &w, r);
                self.control(id, kind, &w, r, &path);
                if kind == K::ScrollArea {
                    self.scroll(&w, &at, r, &path);
                } else {
                    for c in &w.children {
                        self.widget(*c, r.x, r.y);
                    }
                }
                if let (K::Splitter(o), [a, b]) = (kind, w.children.as_slice()) {
                    self.handle(o == Orientation::Horizontal, *a, *b, &w, r, &path);
                }
            }
        }
        (self.alpha, self.enabled) = (alpha, enabled);
    }

    fn scroll(&mut self, w: &Widget, at: &Placed, r: Rect, path: &Path) {
        let max = (at.content.unwrap_or(r.h) - r.h).max(0.0);
        let asked = self.v.session.scroll.get(path).copied();
        let end = prop!(w, FollowEnd) == Some(true);
        let y = asked.unwrap_or(if end { max } else { 0.0 }).min(max);
        let before = self.clip;
        self.clip = r.cut(&before);
        self.out.scrolls.push((self.clip, path.clone(), max));
        self.out.scene.ops.push(Op::Clip(self.clip));
        for c in &w.children {
            self.widget(*c, r.x, r.y - y);
        }
        self.out.scene.ops.push(Op::Unclip);
        self.clip = before;
        if max > 0.0 {
            let h = (r.h * r.h / (r.h + max)).max(24.0).min(r.h);
            let bar = Rect::new(r.x + r.w - 6.0, r.y + 2.0 + (r.h - h - 4.0).max(0.0) * y / max, 4.0, h);
            self.fill(bar, 2.0, self.look.dim.with_alpha(130));
        }
    }

    fn handle(&mut self, horizontal: bool, a: WidgetId, b: WidgetId, w: &Widget, r: Rect, path: &Path) {
        let (Some(first), Some(_)) = (self.placed.get(&a.0), self.placed.get(&b.0)) else { return };
        // Le volet peut être plus petit que sa case : la poignée suit la case.
        let first_margins = prop!(self.widget_of(a), Margins).unwrap_or_default();
        let (grip, line) = if horizontal {
            let x = r.x + first.x + first.w + first_margins.right as f64;
            (Rect::new(x, r.y, HANDLE, r.h), Rect::new(x + HANDLE / 2.0, r.y, 1.0, r.h))
        } else {
            let y = r.y + first.y + first.h + first_margins.bottom as f64;
            (Rect::new(r.x, y, r.w, HANDLE), Rect::new(r.x, y + HANDLE / 2.0, r.w, 1.0))
        };
        self.fill(line, 0.0, self.look.divider);
        let keep_end = prop!(w, SplitKeep) == Some(SplitPane::End);
        self.hit(grip, path, Part::Split { area: r, horizontal, keep_end });
    }

    /// Emplacement d'un contenu que l'aperçu n'a pas.
    fn stand_in(&mut self, o: Option<&Origin>, hole: Hole, r: Rect) {
        let Some(o) = o else { return };
        self.rect(r.inset(0.5, 0.5), 6.0, Some(self.look.dim.with_alpha(20)), Some((self.look.dim, 1.0)), true);
        let id = self.node(&o.path).and_then(|n| n.attr("id")).map(|i| format!(" #{i}")).unwrap_or_default();
        let f = self.look.scale.font(TextStyle::Caption);
        let text = f.fit(&format!("{}{id}", o.name), r.w - 8.0);
        self.text(r.x + r.w / 2.0, r.middle(), text, f, self.look.dim, 0.5);
        let why = match hole {
            Hole::Slot => "rempli par le code de l'application",
            Hole::Module => "composant d'un module : l'aperçu n'exécute pas son code",
            Hole::Content => "contenu fourni par le code de l'application",
        };
        self.note(o.path.clone(), NoteKind::Preview, format!("{why} ; sa taille est indicative"));
    }

    /// Fond et contour d'un conteneur.
    fn surface(&mut self, kind: K, w: &Widget, r: Rect) {
        if !kind.is_container() {
            return;
        }
        let card = matches!(kind, K::Card | K::Expander);
        let background = prop!(w, Background).flatten().or(prop!(w, Tint).flatten().filter(|_| card));
        let border = prop!(w, Border).flatten().map(|(c, width)| (c, width as f64));
        let fill = background.or(card.then_some(self.look.card));
        let stroke = border.or(card.then_some((self.look.card_line, 1.0)));
        let radius = prop!(w, CornerRadius).map_or(if card { self.look.card_radius } else { 0.0 }, |r| r as f64);
        self.rect(r, radius, fill, stroke, false);
    }

    /// Couleur du texte d'un widget.
    fn ink(&self, w: &Widget, default: Color) -> Color {
        prop!(w, Foreground).flatten().or(prop!(w, Tone).filter(|t| *t != Tone::Neutral).map(|t| self.look.tone(t))).unwrap_or(default)
    }

    fn control(&mut self, id: WidgetId, kind: K, w: &Widget, r: Rect, path: &Path) {
        let l = self.look;
        let body = self.body();
        let text = prop!(w, Text).unwrap_or_default();
        let checked = prop!(w, Checked) == Some(true);
        match kind {
            K::Label | K::RichText if self.is_markdown(id) => {
                let mut y = r.y;
                let ink = self.ink(w, l.text);
                for (lines, font, indent, style) in self.blocks(&text, r.w) {
                    if style == TextStyle::Monospace {
                        self.fill(Rect::new(r.x, y - 4.0, r.w, lines.len() as f64 * font.line + 8.0), 4.0, l.dim.with_alpha(28));
                    }
                    for t in lines {
                        self.text(r.x + indent, y + font.line / 2.0, t, font, ink, 0.0);
                        y += font.line;
                    }
                    y += 8.0;
                }
            }
            K::Label | K::RichText => {
                let f = self.font(kind, w);
                let ink = self.ink(w, l.text);
                let lines = self.lines(kind, w, &f, r.w);
                let shown = ((r.h / f.line + 0.1) as usize).max(1);
                if lines.len() > shown {
                    self.note(path.clone(), NoteKind::Layout, format!("texte coupé, faute de place : « {text} »"));
                }
                let top = r.middle() - lines.len().min(shown) as f64 * f.line / 2.0;
                for (i, t) in lines.iter().take(shown).enumerate() {
                    self.label(path, Rect::new(r.x, top + i as f64 * f.line, r.w, f.line), t, f, ink, 0.0);
                }
            }
            K::Badge => {
                let tone = prop!(w, Tone).unwrap_or_default();
                let c = if tone == Tone::Neutral { l.dim } else { l.tone(tone) };
                let radius = prop!(w, CornerRadius).map_or(r.h / 2.0, |r| r as f64);
                self.fill(r, radius, prop!(w, Background).flatten().unwrap_or(c.with_alpha(40)));
                let ink = prop!(w, Foreground).flatten().unwrap_or(c);
                self.label(path, r.inset(6.0, 0.0), &text, self.font(kind, w), ink, 0.5);
            }
            K::Button => self.button(w, r, path),
            K::LineEdit | K::PasswordField | K::SearchField | K::TextEdit => self.field(kind, w, r, path),
            K::Switch => {
                let track = Rect::new(r.x, r.middle() - l.switch.1 / 2.0, l.switch.0, l.switch.1);
                let hollow = matches!(self.platform(), Platform::Windows | Platform::Android);
                let (radius, inner) = (track.h / 2.0, track.h - if hollow { 8.0 } else { 4.0 });
                let knob = match (checked, hollow) {
                    (true, _) => l.on_accent,
                    (false, true) => l.dim,
                    (false, false) => Color::hex("#ffffff"),
                };
                if checked {
                    self.fill(track, radius, l.accent);
                } else {
                    self.rect(track, radius, Some(if hollow { l.window } else { l.track }), hollow.then_some((l.dim, 1.0)), false);
                }
                let pad = (track.h - inner) / 2.0;
                // Le bouton d'iOS 26 est une pastille large.
                let wide = if self.platform() == Platform::IOS { inner * 1.6 } else { inner };
                let x = if checked { track.x + track.w - pad - wide } else { track.x + pad };
                self.fill(Rect::new(x, track.y + pad, wide, inner), inner / 2.0, knob);
                self.hit(r, path, Part::Toggle("checked", checked));
            }
            K::CheckBox => {
                let square = Rect::new(r.x, r.middle() - l.check / 2.0, l.check, l.check);
                let radius = if self.platform() == Platform::IOS { l.check / 2.0 } else { 4.0 };
                if checked {
                    self.fill(square, radius, l.accent);
                    self.icon(square.inset(3.0, 3.0), Std::Check, l.on_accent);
                } else {
                    self.stroke(square, radius, l.dim, 1.5);
                }
                let after = l.check + GAP;
                self.label(path, Rect::new(r.x + after, r.y, (r.w - after).max(0.0), r.h), &text, body, l.text, 0.0);
                self.hit(r, path, Part::Toggle("checked", checked));
            }
            K::Slider => {
                let (min, max) = w.props.iter().find_map(|p| if let Prop::Range { min, max, .. } = p { Some((*min, *max)) } else { None }).unwrap_or((0.0, 100.0));
                let knob = if self.mobile() { 28.0 } else { 18.0 };
                let track = Rect::new(r.x + knob / 2.0, r.middle() - 2.0, (r.w - knob).max(1.0), 4.0);
                let at = if max > min { ((prop!(w, Value).unwrap_or(min) - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
                self.fill(track, 2.0, l.track);
                self.fill(Rect { w: track.w * at, ..track }, 2.0, l.accent);
                let middle = track.x + track.w * at;
                if self.platform() == Platform::Android {
                    self.fill(Rect::new(middle - 2.0, r.middle() - 22.0, 4.0, 44.0), 2.0, l.accent);
                } else {
                    let (fill, line) = if self.platform() == Platform::Windows { (l.accent, l.control) } else { (Color::hex("#ffffff"), l.divider) };
                    self.rect(Rect::new(middle - knob / 2.0, r.middle() - knob / 2.0, knob, knob), knob / 2.0, Some(fill), Some((line, 1.0)), false);
                }
                self.hit(r, path, Part::Slide(track));
            }
            K::ProgressBar => {
                let bar = Rect::new(r.x, r.middle() - 2.0, r.w, 4.0);
                self.fill(bar, 2.0, l.track);
                let ink = self.ink(w, l.accent);
                self.fill(Rect { w: r.w * prop!(w, Value).unwrap_or(0.0).clamp(0.0, 1.0), ..bar }, 2.0, ink);
            }
            K::NumberField => {
                self.rect(r, l.radius, Some(l.field_fill), Some((l.field_line, 1.0)), false);
                let value = number_text(prop!(w, Value).unwrap_or(0.0), prop!(w, Digits));
                let step = (r.h).clamp(24.0, 44.0);
                self.label(path, Rect::new(r.x + l.field.1, r.y, (r.w - l.field.1 - 2.0 * step).max(0.0), r.h), &value, body, l.text, 0.0);
                for (i, (sign, by)) in [("−", -1.0), ("+", 1.0)].into_iter().enumerate() {
                    let b = Rect::new(r.x + r.w - (2 - i) as f64 * step, r.y, step, r.h);
                    self.text(b.x + b.w / 2.0, b.middle(), sign, body, l.text, 0.5);
                    self.hit(b, path, Part::Step(by));
                }
            }
            K::Icon => {
                let s = r.w.min(r.h).min(self.icon_size(w));
                let ink = self.ink(w, l.text);
                self.icon(r.centered(s, s), prop!(w, Icon).unwrap_or(Std::Info), ink);
            }
            K::ComboBox | K::DatePicker => {
                let date = kind == K::DatePicker;
                let items = prop!(w, Items).unwrap_or_default();
                let selected = prop!(w, SelectedIndex).flatten().filter(|i| *i < items.len());
                let shown = if date { "31/12/2026".into() } else { selected.map(|i| items[i].clone()).unwrap_or_default() };
                self.rect(r, l.radius, Some(l.control), Some((l.control_line, 1.0)), false);
                self.label(path, Rect::new(r.x + l.field.1, r.y, (r.w - l.field.1 - 28.0).max(0.0), r.h), &shown, body, l.text, 0.0);
                self.icon(Rect::new(r.x + r.w - 26.0, r.middle() - 7.0, 14.0, 14.0), if date { Std::Calendar } else { Std::ChevronDown }, l.dim);
                if date {
                    self.note(path.clone(), NoteKind::Preview, "le calendrier du système n'est pas simulé");
                } else {
                    self.hit(r, path, Part::Open);
                    if self.v.session.popup.as_ref() == Some(path) && self.enabled {
                        self.open = Some((r, items, selected, path.clone()));
                    }
                }
            }
            K::Segmented => self.segmented(w, r, path),
            K::Separator => self.fill(r, 0.0, l.divider),
            K::Spinner => {
                let ring = r.centered(r.w.min(r.h), r.w.min(r.h));
                self.stroke(ring, ring.w / 2.0, l.track, 2.5);
                // Un quart de tour figé : l'aperçu ne joue pas les animations.
                self.out.scene.ops.push(Op::Clip(Rect::new(ring.x + ring.w / 2.0, ring.y, ring.w / 2.0, ring.h / 2.0)));
                self.stroke(ring, ring.w / 2.0, l.accent, 2.5);
                self.out.scene.ops.push(Op::Unclip);
            }
            K::InfoBar => self.info_bar(w, r, path),
            K::TabView => self.tabs(w, r, path),
            K::Expander => {
                let header = Rect { h: self.expander_header(w), ..r };
                let subtitle = prop!(w, Subtitle).unwrap_or_default();
                let small = l.scale.font(TextStyle::Caption);
                let room = Rect::new(r.x + 16.0, r.y, (r.w - 56.0).max(0.0), header.h);
                let both = if subtitle.is_empty() { 0.0 } else { small.line };
                self.label(path, Rect { h: header.h - both, ..room }, &prop!(w, Title).unwrap_or_default(), body, l.text, 0.0);
                if !subtitle.is_empty() {
                    self.label(path, Rect { y: header.middle(), h: small.line, ..room }, &subtitle, small, l.dim, 0.0);
                }
                let open = prop!(w, Expanded).unwrap_or(true);
                self.icon(Rect::new(r.x + r.w - 32.0, header.middle() - 8.0, 16.0, 16.0), if open { Std::ChevronUp } else { Std::ChevronDown }, l.dim);
                self.hit(header, path, Part::Toggle("expanded", open));
            }
            _ => {}
        }
    }

    fn button(&mut self, w: &Widget, r: Rect, path: &Path) {
        let l = self.look;
        let (h, side) = self.button_size(w);
        // La cible du doigt déborde du bouton dessiné.
        let outer = (l.button.0 - l.button_drawn) * h / l.button.0;
        let drawn = r.inset(0.0, outer / 2.0);
        let plain = if self.mobile() { l.accent } else { l.text };
        let style = prop!(w, ButtonStyle).unwrap_or_default();
        let (fill, line, ink) = match style {
            ButtonStyle::Accent => (Some(l.accent), None, l.on_accent),
            ButtonStyle::Destructive => (Some(l.error), None, l.on_error),
            ButtonStyle::Flat => (None, None, plain),
            ButtonStyle::Link => (None, None, l.accent),
            ButtonStyle::Tonal => (Some(l.tonal), None, l.on_tonal),
            ButtonStyle::Glass => (Some(l.control.with_alpha(170)), Some(l.divider), l.text),
            _ => (Some(l.control), Some(l.control_line), plain),
        };
        let (fill, ink) = if prop!(w, Checked) == Some(true) && style != ButtonStyle::Accent { (Some(l.tonal), l.on_tonal) } else { (fill, ink) };
        let fill = prop!(w, Background).flatten().or(prop!(w, Tint).flatten()).or(fill);
        let border = prop!(w, Border).flatten().map(|(c, width)| (c, width as f64)).or(line.map(|c| (c, 1.0)));
        let radius = prop!(w, CornerRadius).map_or(l.button_radius, |r| r as f64);
        self.rect(drawn, radius, fill, border, false);
        let ink = self.ink(w, ink);
        let f = self.font(K::Button, w);
        let text = prop!(w, Text).unwrap_or_default();
        match prop!(w, Icon) {
            Some(i) => {
                let s = self.icon_size(w);
                if text.is_empty() {
                    self.icon(drawn.centered(s, s), i, ink);
                } else {
                    let total = (s + GAP + f.width(&text)).min(r.w - 2.0 * side + 1.0).max(s);
                    let x = r.x + (r.w - total) / 2.0;
                    self.icon(Rect::new(x, r.middle() - s / 2.0, s, s), i, ink);
                    self.label(path, Rect::new(x + s + GAP, r.y, (total - s - GAP).max(0.0), r.h), &text, f, ink, 0.0);
                }
            }
            None => self.label(path, r.inset(side.min(r.w / 2.0), 0.0), &text, f, ink, 0.5),
        }
        self.hit(r, path, Part::Press);
        let target = self.v.options.profile.target;
        if self.enabled && !self.overflow && r.w.min(r.h) + 0.5 < target {
            self.note(path.clone(), NoteKind::Layout, format!("cible de {} × {} : au doigt, {target} × {target} est conseillé", r.w.round(), r.h.round()));
        }
    }

    fn field(&mut self, kind: K, w: &Widget, r: Rect, path: &Path) {
        let l = self.look;
        let area = kind == K::TextEdit;
        let focused = self.enabled && self.v.session.focus.as_ref() == Some(path);
        if prop!(w, Framed) != Some(false) {
            let line = if focused { (l.accent, 2.0) } else { (l.field_line, 1.0) };
            let radius = if kind == K::SearchField && self.mobile() { r.h / 2.0 } else { l.radius };
            self.rect(r, radius, Some(l.field_fill), Some(line), false);
        }
        let text = prop!(w, Text).unwrap_or_default();
        let f = self.font(kind, w);
        let mut inner = r.inset(l.field.1, 8.0_f64.min(r.h / 4.0));
        if kind == K::SearchField {
            self.icon(Rect::new(inner.x, r.middle() - 8.0, 16.0, 16.0), Std::Search, l.dim);
            inner = Rect::new(inner.x + 24.0, inner.y, (inner.w - 24.0).max(0.0), inner.h);
        }
        self.out.scene.ops.push(Op::Clip(inner));
        // Fin du dernier mot, pour le curseur.
        let mut end = (inner.x, r.middle());
        if area {
            let lines = f.wrap(&text, inner.w);
            // Le texte tapé reste visible : les dernières lignes d'abord.
            let shown = ((inner.h / f.line) as usize).max(1);
            let from = if focused { lines.len().saturating_sub(shown) } else { 0 };
            let ink = self.ink(w, l.text);
            for (i, t) in lines.iter().skip(from).take(shown).enumerate() {
                end = (inner.x + f.width(t), inner.y + (i as f64 + 0.5) * f.line);
                self.text(inner.x, end.1, t.clone(), f, ink, 0.0);
            }
        } else if text.is_empty() {
            self.text(inner.x, end.1, prop!(w, Placeholder).unwrap_or_default(), f, l.dim, 0.0);
        } else {
            let shown = if kind == K::PasswordField { "•".repeat(text.chars().count()) } else { text };
            let width = f.width(&shown);
            let x = if focused { inner.x - (width + 2.0 - inner.w).max(0.0) } else { inner.x };
            self.text(x, end.1, shown, f, l.text, 0.0);
            end.0 = x + width;
        }
        if focused {
            self.fill(Rect::new(end.0 + 1.0, end.1 - f.size * 0.6, 1.5, f.size * 1.2), 0.0, l.accent);
        }
        self.out.scene.ops.push(Op::Unclip);
        self.hit(r, path, Part::Focus);
    }

    fn segmented(&mut self, w: &Widget, r: Rect, path: &Path) {
        let l = self.look;
        let items = prop!(w, Items).unwrap_or_default();
        let selected = prop!(w, SelectedIndex).flatten();
        let android = self.platform() == Platform::Android;
        let radius = if android { r.h / 2.0 } else { l.radius };
        self.rect(r, radius, Some(if android { l.window } else { l.dim.with_alpha(36) }), android.then_some((l.control_line, 1.0)), false);
        let width = r.w / items.len().max(1) as f64;
        for (i, t) in items.iter().enumerate() {
            let cell = Rect::new(r.x + i as f64 * width, r.y, width, r.h);
            let on = selected == Some(i);
            if on {
                let inner = if android { cell } else { cell.inset(2.0, 2.0) };
                self.fill(inner, if android { radius } else { (radius - 2.0).max(0.0) }, if android { l.tonal } else if self.v.options.dark { l.dim.with_alpha(140) } else { Color::hex("#ffffff") });
            }
            self.label(path, cell.inset(4.0, 0.0), t, self.body(), if on && android { l.on_tonal } else { l.text }, 0.5);
            self.hit(cell, path, Part::Choose(i));
        }
    }

    fn info_bar(&mut self, w: &Widget, r: Rect, path: &Path) {
        let l = self.look;
        let tone = prop!(w, Tone).unwrap_or_default();
        let c = if tone == Tone::Neutral { l.accent } else { l.tone(tone) };
        self.rect(r, l.radius.max(4.0), Some(c.with_alpha(28)), Some((c.with_alpha(90), 1.0)), false);
        let sign = match tone {
            Tone::Success => Std::Success,
            Tone::Warning => Std::Warning,
            Tone::Error => Std::Error,
            _ => Std::Info,
        };
        let f = self.body();
        self.icon(Rect::new(r.x + 12.0, r.y + 12.0 + (f.line - 16.0) / 2.0, 16.0, 16.0), sign, c);
        let room = Rect::new(r.x + 40.0, r.y + 12.0, (r.w - self.info_sides(w)).max(0.0), f.line);
        let mut y = room.y;
        let title = prop!(w, Title).unwrap_or_default();
        if !title.is_empty() {
            self.label(path, room, &title, l.scale.font(TextStyle::Strong), l.text, 0.0);
            y += f.line;
        }
        let text = prop!(w, Text).unwrap_or_default();
        if !text.is_empty() {
            for t in f.wrap(&text, room.w.max(40.0)) {
                self.text(room.x, y + f.line / 2.0, t, f, l.text, 0.0);
                y += f.line;
            }
        }
        if prop!(w, Closable) == Some(true) {
            let b = Rect::new(r.x + r.w - 40.0, r.y, 40.0, 40.0_f64.min(r.h));
            self.icon(b.centered(14.0, 14.0), Std::Close, l.dim);
            self.hit(b, path, Part::Close);
        }
    }

    fn tabs(&mut self, w: &Widget, r: Rect, path: &Path) {
        let l = self.look;
        let tabs = prop!(w, Tabs).unwrap_or_default();
        let current = prop!(w, CurrentPage).unwrap_or(0);
        let bar = Rect { h: l.tabs, ..r };
        let f = self.body();
        let phone = self.mobile();
        let mut x = r.x;
        self.fill(Rect::new(r.x, r.y + l.tabs - 1.0, r.w, 1.0), 0.0, l.divider);
        for (i, t) in tabs.iter().enumerate() {
            let icon = t.icon.map_or(0.0, |_| 24.0);
            let extra = icon + if t.closable { 22.0 } else { 0.0 };
            // Sur un téléphone, les onglets se partagent la largeur.
            let width = if phone { r.w / tabs.len() as f64 } else { (f.width(&t.title) + extra + 28.0).max(80.0) };
            let cell = Rect::new(x, bar.y, width, bar.h);
            let on = i == current;
            if on {
                self.fill(Rect::new(cell.x + 8.0, bar.y + bar.h - 3.0, width - 16.0, 3.0), 1.5, l.accent);
            }
            let c = if on { l.text } else { l.dim };
            let text_width = f.width(&t.title).min((width - extra - 12.0).max(0.0));
            let left = cell.x + (width - text_width - extra) / 2.0;
            if let Some(icon) = t.icon {
                self.icon(Rect::new(left, cell.middle() - 8.0, 16.0, 16.0), icon, c);
            }
            self.label(path, Rect::new(left + icon, cell.y, text_width, cell.h), &t.title, f, c, 0.0);
            self.hit(cell, path, Part::Tab(i));
            if t.closable {
                self.icon(Rect::new(left + icon + text_width + 8.0, cell.middle() - 6.0, 12.0, 12.0), Std::Close, l.dim);
            }
            if t.modified {
                self.fill(Rect::new(cell.x + width - 10.0, cell.y + 8.0, 6.0, 6.0), 3.0, l.accent);
            }
            x += width;
        }
        if x > r.x + r.w + 0.5 {
            self.note(path.clone(), NoteKind::Layout, "tous les onglets ne tiennent pas dans la largeur");
        }
    }

    // ── Autour du contenu ───────────────────────────────────────────────

    /// Barre de titre ; rend la place prise en haut.
    fn window_bar(&mut self) -> f64 {
        let l = self.look;
        let (w, title) = (self.out.scene.width, self.v.root.attr("title").filter(|_| self.v.root.name == "Window").unwrap_or_default().to_string());
        let platform = self.platform();
        let strong = l.scale.font(TextStyle::Strong);
        if self.mobile() {
            // Sans titre, l'application occupe aussi la place de la barre d'état.
            if title.is_empty() {
                return 0.0;
            }
            let bar = Rect::new(0.0, self.status(), w, l.title_bar);
            self.fill(Rect::new(0.0, 0.0, w, bar.y + bar.h), 0.0, l.bar);
            if platform == Platform::Android {
                self.label(&Vec::new(), bar.inset(16.0, 0.0), &title, Font { bold: false, ..l.scale.font(TextStyle::Title) }, l.text, 0.0);
            } else {
                self.label(&Vec::new(), bar.inset(56.0, 0.0), &title, strong, l.text, 0.5);
            }
            return bar.y + bar.h;
        }
        let bar = Rect::new(0.0, 0.0, w, l.title_bar);
        self.fill(bar, 0.0, l.bar);
        match platform {
            Platform::Windows => {
                let f = l.scale.font(TextStyle::Caption);
                self.text(16.0, bar.middle(), f.fit(&title, w - 170.0), f, l.text, 0.0);
                self.icon(Rect::new(w - 28.0, bar.middle() - 5.0, 10.0, 10.0), Std::Close, l.text);
                self.stroke(Rect::new(w - 74.0, bar.middle() - 5.0, 10.0, 10.0), 1.0, l.text, 1.0);
                self.fill(Rect::new(w - 120.0, bar.middle(), 10.0, 1.0), 0.0, l.text);
            }
            Platform::MacOS => {
                for (i, c) in ["#ff5f57", "#febc2e", "#28c840"].iter().enumerate() {
                    self.fill(Rect::new(13.0 + i as f64 * 20.0, bar.middle() - 6.0, 12.0, 12.0), 6.0, Color::hex(c));
                }
                self.text(w / 2.0, bar.middle(), strong.fit(&title, w - 160.0), strong, l.text, 0.5);
            }
            _ => {
                self.text(w / 2.0, bar.middle(), strong.fit(&title, w - 120.0), strong, l.text, 0.5);
                let b = Rect::new(w - 37.0, bar.middle() - 12.0, 24.0, 24.0);
                self.fill(b, 12.0, l.control);
                self.icon(b.centered(12.0, 12.0), Std::Close, l.text);
            }
        }
        bar.h
    }

    /// Hauteur de la barre d'état ; un iPhone couché n'en a pas.
    fn status(&self) -> f64 {
        let p = self.v.options.profile;
        if self.v.options.landscape && p.form == Form::Phone && p.platform == Platform::IOS { 0.0 } else { p.safe.0 }
    }

    /// Heure, barre de gestes et clavier, par-dessus l'application.
    fn system_bars(&mut self) {
        if !self.mobile() {
            return;
        }
        let l = self.look;
        let p = self.v.options.profile;
        let (w, h) = (self.out.scene.width, self.out.scene.height);
        let f = Font { size: 14.0, line: 18.0, bold: true, mono: false };
        let top = self.status();
        if top > 0.0 {
            let y = if top > 40.0 { top * 0.55 } else { top / 2.0 };
            self.text(24.0, y, "9:41", f, l.text, 0.0);
            self.icon(Rect::new(w - 42.0, y - 8.0, 16.0, 16.0), Std::Wifi, l.text);
        }
        if let Some(path) = self.v.session.focus.clone() {
            let k = p.keyboard.min(h * 0.55);
            let area = Rect::new(0.0, h - k, w, k);
            self.fill(area, 0.0, l.control.mix(l.dim, 0.18));
            let keys = [10.0, 9.0, 7.0];
            let (width, row) = ((w - 8.0) / 10.0, (k - p.safe.1 - 8.0) / 4.0);
            for (i, n) in keys.iter().enumerate() {
                let left = (w - n * width) / 2.0;
                for j in 0..*n as usize {
                    self.fill(Rect::new(left + j as f64 * width + 3.0, area.y + 8.0 + i as f64 * row, width - 6.0, row - 8.0), 5.0, l.window);
                }
            }
            self.fill(Rect::new(w * 0.25, area.y + 8.0 + 3.0 * row, w * 0.5, row - 8.0), 5.0, l.window);
            // Toute la surface, champ désactivé ou non.
            self.out.hits.push(Hit { rect: area, path: path.clone(), part: Part::Keyboard });
            let covered = self.placed_rect(&path).is_some_and(|r| r.y + r.h > area.y);
            if covered {
                self.note(path, NoteKind::Layout, "le clavier recouvre ce champ : le mettre dans une ScrollArea, ou suivre la hauteur du clavier");
            }
        }
        if p.safe.1 > 0.0 {
            let width = if p.platform == Platform::IOS { 134.0 } else { 108.0 };
            self.fill(Rect::new((w - width) / 2.0, h - 9.0, width, 4.0), 2.0, l.text);
        }
    }

    /// Place à l'écran d'un champ, d'après sa zone sensible.
    fn placed_rect(&self, path: &Path) -> Option<Rect> {
        self.out.hits.iter().find(|h| h.path == *path && h.part == Part::Focus).map(|h| h.rect)
    }

    fn popup(&mut self) {
        let Some((anchor, items, selected, path)) = self.open.take() else { return };
        let l = self.look;
        let (w, h) = (self.out.scene.width, self.out.scene.height);
        self.hit(Rect::new(0.0, 0.0, w, h), &path, Part::Dismiss);
        let width = anchor.w.max(120.0).min(w);
        let (below, above) = (h - anchor.y - anchor.h - 8.0, anchor.y - 8.0);
        let wanted = items.len() as f64 * l.row + 8.0;
        let down = wanted <= below || below >= above;
        let count = (((below.max(above) - 8.0) / l.row).max(1.0) as usize).min(items.len());
        let height = count as f64 * l.row + 8.0;
        let y = if down { anchor.y + anchor.h + 4.0 } else { anchor.y - height - 4.0 };
        let x = anchor.x.min(w - width).max(0.0);
        let panel = Rect::new(x, y, width, height);
        self.rect(panel, l.radius.max(8.0), Some(l.card), Some((l.divider, 1.0)), false);
        // Une longue liste s'ouvre sur le choix courant.
        let from = selected.map_or(0, |s| (s + 1).saturating_sub(count));
        for (row, i) in (from..items.len()).take(count).enumerate() {
            let cell = Rect::new(panel.x + 4.0, panel.y + 4.0 + row as f64 * l.row, panel.w - 8.0, l.row);
            let on = selected == Some(i);
            if on {
                self.fill(cell, l.radius, l.tonal);
            }
            self.label(&path, cell.inset(8.0, 0.0), &items[i], self.body(), if on { l.on_tonal } else { l.text }, 0.0);
            self.hit(cell, &path, Part::Choose(i));
        }
        if count < items.len() {
            self.note(path, NoteKind::Preview, "la liste ouverte ne montre pas tous les choix ; celle du système défile");
        }
    }

    // ── Remarques ───────────────────────────────────────────────────────

    fn limits(&mut self, top: f64) {
        let v = self.v;
        let platform = self.platform();
        let name = match platform {
            Platform::Windows => "Windows",
            Platform::MacOS => "macOS",
            Platform::Android => "Android",
            Platform::IOS => "iOS",
            _ => "Linux",
        };
        let value = |n: &Node, a: &str| n.attr(a).map(str::trim).map(String::from);
        let mut found: Vec<(Path, NoteKind, String)> = Vec::new();
        let mut bound = false;
        v.root.walk(&mut |path, n, _| {
            let mut add = |kind, m: String| found.push((path.to_vec(), kind, m));
            bound |= n.attrs.iter().any(|a| a.name.starts_with("bind:"));
            if n.attr("native-class").is_some() {
                add(NoteKind::Preview, "native-class n'est pas simulée".into());
                if platform != Platform::Linux {
                    add(NoteKind::Platform, format!("native-class n'a d'effet que sous Linux, pas sous {name}"));
                }
            }
            let glass = value(n, "material").filter(|m| !matches!(m.as_str(), "solid" | "none")).is_some() || build::flag(n, "glass") == Some(true);
            if glass {
                let translucent = v.caps.surface_materials.iter().any(|m: &NativeMaterial| m.is_translucent());
                if translucent {
                    add(NoteKind::Preview, "la transparence du matériau n'est pas simulée".into());
                } else {
                    add(NoteKind::Platform, format!("ce matériau est opaque sous {name}"));
                }
            }
            if value(n, "button-style").as_deref() == Some("glass") && !matches!(platform, Platform::MacOS | Platform::IOS) {
                add(NoteKind::Platform, format!("bouton ordinaire sous {name} : le verre n'existe que chez Apple"));
            }
            if n.attr("tooltip").is_some() && v.options.profile.is_mobile() {
                add(NoteKind::Platform, "au doigt, une bulle d'aide ne s'affiche pas au survol : l'information doit aussi se trouver ailleurs".into());
            }
            if n.attr("scale").is_some() {
                add(NoteKind::Preview, "l'agrandissement (scale) n'est pas simulé".into());
            }
            if let Some(cap) = capability(&n.name).filter(|c| !v.caps.supports(*c)) {
                add(NoteKind::Platform, format!("{} n'est pas pris en charge sous {name} ({cap:?})", n.name));
            }
        });
        for (path, kind, message) in found {
            self.note(path, kind, message);
        }
        let root = Vec::new;
        if bound {
            self.note(root(), NoteKind::Preview, "les liaisons (bind:) montrent les valeurs écrites dans la vue, pas celles de l'application");
        }
        if self.mobile() {
            if top == 0.0 && v.built.is_some() && self.status() > 0.0 {
                self.note(root(), NoteKind::Layout, "sans titre de fenêtre, le contenu passe sous la barre d'état : tenir compte de la zone sûre");
            }
            if v.options.landscape && platform == Platform::IOS && v.options.profile.safe.0 > 40.0 {
                self.note(root(), NoteKind::Preview, "l'encoche, sur le côté en mode couché, n'est pas dessinée");
            }
        }
        self.note(root(), NoteKind::Preview, format!("mesures et couleurs indicatives ; texte dessiné en Inter, pas dans la police du système ({})", v.options.profile.font));
    }
}

/// Capacité dont dépend un composant.
fn capability(element: &str) -> Option<Capability> {
    match element {
        "Canvas" => Some(Capability::Canvas),
        _ => None,
    }
}
