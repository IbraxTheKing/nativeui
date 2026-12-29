//! Mise en page, en Rust pur : mêmes règles que les autres backends.
//!
//! UIKit propose Auto Layout, mais « remplir / étendre / aligner » s'y traduit
//! par des priorités de contraintes difficiles à prévoir. Ici, l'arbre donne
//! directement le cadre de chaque vue ; il se teste sans iOS
//! (`tests/mise_en_page.rs`).
//!
//! Un enfant a une taille naturelle, une marge, un alignement, et peut
//! réclamer la place libre ; un conteneur la réclame si l'un de ses enfants
//! visibles la réclame. Les distances sont en points.

use std::cell::RefCell;
use std::collections::HashMap;

use nativeui_platform::Align;

/// « Autant que tu veux » : contenu d'une zone défilante.
pub const FREE: f64 = f64::INFINITY;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

impl Size {
    pub const fn new(w: f64, h: f64) -> Self {
        Self { w, h }
    }

    fn get(self, horizontal: bool) -> f64 {
        if horizontal {
            self.w
        } else {
            self.h
        }
    }

    /// Taille donnée par son sens principal et son travers.
    fn along(horizontal: bool, main: f64, cross: f64) -> Self {
        if horizontal {
            Self::new(main, cross)
        } else {
            Self::new(cross, main)
        }
    }
}

/// Haut, droite, bas, gauche.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Edges {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl Edges {
    fn width(&self) -> f64 {
        self.left + self.right
    }

    fn height(&self) -> f64 {
        self.top + self.bottom
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Arrange {
    /// Vue du système : sa taille vient de la fonction de mesure.
    Leaf,
    /// Espace élastique, dans le sens de la boîte qui le contient.
    Spacer,
    Line {
        horizontal: bool,
    },
    Grid,
    Flow,
    /// Enfants superposés, chacun dans toute la place.
    Layer,
    Split {
        horizontal: bool,
    },
    /// Défile verticalement ; un seul enfant.
    Scroll,
}

/// Largeur de la poignée entre deux volets, assez pour le doigt.
pub const HANDLE: f64 = 16.0;

#[derive(Clone, Debug)]
pub struct Node {
    pub arrange: Arrange,
    pub children: Vec<u64>,
    pub visible: bool,
    /// Page d'une pile qui n'est pas affichée.
    pub off_page: bool,
    /// `None` : comme le contenu.
    pub hexpand: Option<bool>,
    pub vexpand: Option<bool>,
    pub halign: Align,
    pub valign: Align,
    pub margins: Edges,
    pub padding: Edges,
    pub min: Size,
    pub max_width: Option<f64>,
    /// Ligne, colonne, nombre de lignes, nombre de colonnes.
    pub cell: (usize, usize, usize, usize),
    pub spacing: f64,
    pub row_spacing: f64,
    pub column_spacing: f64,
    pub homogeneous: bool,
    /// Taille du volet gardé ; `None` : sa taille naturelle.
    pub split: Option<f64>,
    pub keep_end: bool,
}

impl Node {
    pub fn new(arrange: Arrange) -> Self {
        Self {
            arrange,
            children: Vec::new(),
            visible: true,
            off_page: false,
            hexpand: None,
            vexpand: None,
            halign: Align::Fill,
            valign: Align::Fill,
            margins: Edges::default(),
            padding: Edges::default(),
            min: Size::default(),
            max_width: None,
            cell: (0, 0, 1, 1),
            spacing: 0.0,
            row_spacing: 0.0,
            column_spacing: 0.0,
            homogeneous: false,
            split: None,
            keep_end: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placed {
    pub id: u64,
    /// Dans le repère de la vue parente.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Hauteur du contenu d'une zone défilante.
    pub content: Option<f64>,
}

/// Taille naturelle d'une vue du système dans la place donnée (qui peut être
/// [`FREE`]).
pub type Measure<'a> = &'a dyn Fn(u64, Size) -> Size;

#[derive(Default)]
pub struct Tree {
    pub nodes: HashMap<u64, Node>,
    /// Écriture de droite à gauche.
    pub rtl: bool,
}

/// Une mise en page : l'arbre, la mesure et ce qui est déjà calculé. Sans
/// cache, chaque niveau d'imbrication doublerait le nombre de mesures.
struct Pass<'a> {
    tree: &'a Tree,
    measure: Measure<'a>,
    cache: RefCell<HashMap<Key, Size>>,
    out: RefCell<Vec<Placed>>,
}

type Key = (u64, u64, u64, bool, bool);

impl Tree {
    /// Place `root` dans `size` et tout son contenu. Les enfants suivent leur
    /// parent dans la liste.
    pub fn layout(&self, root: u64, size: Size, measure: Measure) -> Vec<Placed> {
        let pass = self.pass(measure);
        pass.put(root, 0.0, 0.0, size);
        pass.out.into_inner()
    }

    /// Taille naturelle de `root`, marges comprises.
    pub fn natural(&self, root: u64, room: Size, measure: Measure) -> Size {
        self.pass(measure).wanted(root, room, false, false)
    }

    fn pass<'a>(&'a self, measure: Measure<'a>) -> Pass<'a> {
        Pass {
            tree: self,
            measure,
            cache: RefCell::default(),
            out: RefCell::default(),
        }
    }

    fn shown(&self, n: &Node) -> Vec<u64> {
        n.children
            .iter()
            .copied()
            .filter(|c| self.nodes.get(c).is_some_and(|c| c.visible && !c.off_page))
            .collect()
    }

    fn expands(&self, id: u64, horizontal: bool, parent: &Node) -> bool {
        let n = &self.nodes[&id];
        if let Some(own) = if horizontal { n.hexpand } else { n.vexpand } {
            return own;
        }
        match n.arrange {
            Arrange::Spacer => parent.arrange == Arrange::Line { horizontal },
            Arrange::Leaf => false,
            _ => self
                .shown(n)
                .into_iter()
                .any(|c| self.expands(c, horizontal, n)),
        }
    }

    /// Milieu de la poignée de deux volets, dans le sens de lecture.
    pub fn handle_middle(&self, id: u64, size: Size, measure: Measure) -> Option<f64> {
        let n = self.nodes.get(&id)?;
        let Arrange::Split { horizontal } = n.arrange else {
            return None;
        };
        let shown = self.shown(n);
        (shown.len() == 2).then(|| {
            let (first, _) = self.pass(measure).split(n, &shown, horizontal, size);
            first + HANDLE / 2.0
        })
    }
}

impl Pass<'_> {
    /// Taille d'une vue sans ses marges. `fw`, `fh` : dimension imposée, pas
    /// seulement un maximum.
    fn size(&self, id: u64, room: Size, fw: bool, fh: bool) -> Size {
        let key = (id, room.w.to_bits(), room.h.to_bits(), fw, fh);
        if let Some(s) = self.cache.borrow().get(&key) {
            return *s;
        }
        let n = &self.tree.nodes[&id];
        let (px, py) = (n.padding.width(), n.padding.height());
        let inner = Size::new((room.w - px).max(0.0), (room.h - py).max(0.0));
        let s = self.natural(
            id,
            n,
            inner,
            fw && room.w.is_finite(),
            fh && room.h.is_finite(),
        );
        let s = Size::new(
            if fw && room.w.is_finite() {
                room.w
            } else {
                (s.w + px).min(room.w)
            },
            if fh && room.h.is_finite() {
                room.h
            } else {
                (s.h + py).min(room.h)
            },
        );
        self.cache.borrow_mut().insert(key, s);
        s
    }

    /// Taille voulue par un enfant, marges comprises.
    fn wanted(&self, id: u64, room: Size, fw: bool, fh: bool) -> Size {
        let n = &self.tree.nodes[&id];
        let (mx, my) = (n.margins.width(), n.margins.height());
        let iw = (room.w - mx).max(0.0).min(n.max_width.unwrap_or(FREE));
        let ih = (room.h - my).max(0.0);
        let (ew, eh) = (fw && n.halign == Align::Fill, fh && n.valign == Align::Fill);
        let mut s = self.size(id, Size::new(iw, ih), ew, eh);
        let min_w = n.min.w.min(iw);
        if s.w < min_w && !ew {
            // La hauteur d'un texte dépend de la largeur retenue.
            s = Size::new(min_w, self.size(id, Size::new(min_w, ih), true, eh).h);
        }
        Size::new(s.w + mx, s.h.max(n.min.h.min(ih)) + my)
    }

    fn natural(&self, id: u64, n: &Node, room: Size, fw: bool, fh: bool) -> Size {
        let shown = self.tree.shown(n);
        match n.arrange {
            Arrange::Leaf => (self.measure)(id, room),
            Arrange::Spacer => Size::default(),
            Arrange::Line { horizontal } => {
                let (fixed_main, fixed_cross) = if horizontal { (fw, fh) } else { (fh, fw) };
                let cross = room.get(!horizontal);
                let sizes = self.mains(n, &shown, horizontal, room, fixed_main, fixed_cross);
                let other = shown.iter().zip(&sizes).fold(0.0f64, |m, (c, s)| {
                    // Un travers imposé ne l'est pas pour l'enfant : c'est sa taille à lui qu'on cherche.
                    let (cw, ch) = if horizontal {
                        (true, false)
                    } else {
                        (false, true)
                    };
                    m.max(
                        self.wanted(*c, Size::along(horizontal, *s, cross), cw, ch)
                            .get(!horizontal),
                    )
                });
                Size::along(
                    horizontal,
                    sizes.iter().sum::<f64>() + gaps(n.spacing, shown.len()),
                    other,
                )
            }
            Arrange::Grid => {
                let columns = self.tracks(n, &shown, true, room.w, fw, None, room.h);
                let rows = self.tracks(n, &shown, false, room.h, fh, Some(&columns), 0.0);
                Size::new(columns.total(), rows.total())
            }
            Arrange::Flow => {
                let w = if room.w.is_finite() {
                    room.w
                } else {
                    // Largeur libre : une seule ligne.
                    shown
                        .iter()
                        .map(|c| self.wanted(*c, Size::new(FREE, FREE), false, false).w)
                        .sum::<f64>()
                        + gaps(n.spacing, shown.len())
                };
                Size::new(w, self.flow(n, &shown, w, false))
            }
            Arrange::Layer => shown.iter().fold(Size::default(), |m, c| {
                let s = self.wanted(*c, room, fw, fh);
                Size::new(m.w.max(s.w), m.h.max(s.h))
            }),
            Arrange::Split { horizontal } => {
                let mut out =
                    Size::along(horizontal, if shown.len() == 2 { HANDLE } else { 0.0 }, 0.0);
                for c in &shown {
                    let s = self.wanted(*c, room, !horizontal && fw, horizontal && fh);
                    out = Size::along(
                        horizontal,
                        out.get(horizontal) + s.get(horizontal),
                        out.get(!horizontal).max(s.get(!horizontal)),
                    );
                }
                out
            }
            Arrange::Scroll => shown.first().map_or(Size::default(), |c| {
                self.wanted(*c, Size::new(room.w, FREE), fw, false)
            }),
        }
    }

    /// Tailles des enfants d'une boîte, dans son sens.
    fn mains(
        &self,
        n: &Node,
        shown: &[u64],
        horizontal: bool,
        room: Size,
        fixed_main: bool,
        fixed_cross: bool,
    ) -> Vec<f64> {
        let cross = room.get(!horizontal);
        let space = (room.get(horizontal) - gaps(n.spacing, shown.len())).max(0.0);
        let wanted = |c: u64, main: f64| {
            let (fw, fh) = if horizontal {
                (false, fixed_cross)
            } else {
                (fixed_cross, false)
            };
            self.wanted(c, Size::along(horizontal, main, cross), fw, fh)
                .get(horizontal)
        };
        let expand: Vec<bool> = shown
            .iter()
            .map(|c| self.tree.expands(*c, horizontal, n))
            .collect();
        let mut sizes = vec![0.0; shown.len()];
        let mut left = space;
        // Les enfants qui s'étendent se partagent ce que laissent les autres.
        for (i, c) in shown.iter().enumerate().filter(|(i, _)| !expand[*i]) {
            sizes[i] = wanted(*c, left);
            left = (left - sizes[i]).max(0.0);
        }
        let mut flexible: Vec<f64> = shown
            .iter()
            .zip(&expand)
            .filter(|(_, e)| **e)
            .map(|(c, _)| wanted(*c, left))
            .collect();
        shrink(&mut flexible, left);
        let expanding = flexible.len();
        let mut next = flexible.into_iter();
        for (s, _) in sizes.iter_mut().zip(&expand).filter(|(_, e)| **e) {
            *s = next.next().unwrap_or_default();
        }
        if n.homogeneous && !shown.is_empty() {
            let count = shown.len() as f64;
            let mut each = sizes.iter().copied().fold(0.0, f64::max);
            if fixed_main && expanding > 0 || each * count > space {
                each = space / count;
            }
            sizes.fill(each);
        } else if fixed_main && expanding > 0 {
            let extra = space - sizes.iter().sum::<f64>();
            share(&mut sizes, &expand, extra);
        }
        sizes
    }

    /// Pistes d'une grille. `columns` : largeurs déjà fixées quand on calcule
    /// les lignes.
    #[allow(clippy::too_many_arguments)]
    fn tracks(
        &self,
        n: &Node,
        shown: &[u64],
        horizontal: bool,
        room: f64,
        fixed: bool,
        columns: Option<&Tracks>,
        cross: f64,
    ) -> Tracks {
        let cell = |id: u64| {
            let c = self.tree.nodes[&id].cell;
            if horizontal {
                (c.1, c.3.max(1))
            } else {
                (c.0, c.2.max(1))
            }
        };
        let count = shown
            .iter()
            .map(|c| cell(*c))
            .map(|(at, span)| at + span)
            .max()
            .unwrap_or(0);
        let gap = if horizontal {
            n.column_spacing
        } else {
            n.row_spacing
        };
        let mut t = Tracks {
            sizes: vec![0.0; count],
            used: vec![false; count],
            gap,
        };
        let mut expand = vec![false; count];
        // Les cellules simples d'abord ; une cellule étendue ne compte que
        // pour ce qui lui manque.
        for spanning in [false, true] {
            for c in shown {
                let (at, span) = cell(*c);
                if (span > 1) != spanning {
                    continue;
                }
                let need = match columns {
                    None => self.wanted(*c, Size::new(room, cross), false, false).w,
                    Some(cols) => {
                        let node = &self.tree.nodes[c].cell;
                        self.wanted(
                            *c,
                            Size::new(cols.span(node.1, node.3.max(1)), room),
                            true,
                            false,
                        )
                        .h
                    }
                };
                let range = at..at + span;
                let last = at + span - 1;
                if !spanning {
                    t.used[at] = true;
                } else if !t.used[range.clone()].iter().any(|u| *u) {
                    t.used[last] = true;
                }
                if self.tree.expands(*c, horizontal, n) && !expand[range].iter().any(|e| *e) {
                    expand[last] = true;
                }
                t.sizes[last] += (need - t.span(at, span)).max(0.0);
            }
        }
        let free = (room - t.gaps()).max(0.0);
        if n.homogeneous && count > 0 {
            let mut each = t.sizes.iter().copied().fold(0.0, f64::max);
            if fixed || each * count as f64 > free {
                each = free / count as f64;
            }
            t.sizes.fill(each);
            return t;
        }
        shrink(&mut t.sizes, free);
        if fixed {
            let extra = free - t.sizes.iter().sum::<f64>();
            share(&mut t.sizes, &expand, extra);
        }
        t
    }

    /// Grille fluide : autant de colonnes égales que la largeur le permet.
    /// Rend la hauteur ; `place` pose aussi les enfants.
    fn flow(&self, n: &Node, shown: &[u64], w: f64, place: bool) -> f64 {
        if shown.is_empty() {
            return 0.0;
        }
        let item = shown
            .iter()
            .map(|c| self.wanted(*c, Size::new(w, FREE), false, false).w)
            .fold(0.0, f64::max);
        // La tolérance absorbe l'arrondi d'une largeur calculée au plus juste.
        let columns =
            (((w + n.spacing + 0.01) / (item + n.spacing).max(1.0)) as usize).clamp(1, shown.len());
        let cell = ((w - gaps(n.spacing, columns)) / columns as f64).max(0.0);
        let mut y = 0.0;
        for line in shown.chunks(columns) {
            let row = line
                .iter()
                .map(|c| self.wanted(*c, Size::new(cell, FREE), true, false).h)
                .fold(0.0, f64::max);
            if place {
                for (k, c) in line.iter().enumerate() {
                    self.place(
                        n,
                        w,
                        *c,
                        k as f64 * (cell + n.spacing),
                        y,
                        Size::new(cell, row),
                    );
                }
            }
            y += row + n.spacing;
        }
        y - n.spacing
    }

    /// Taille du premier volet et du second.
    fn split(&self, n: &Node, shown: &[u64], horizontal: bool, size: Size) -> (f64, f64) {
        let room = (size.get(horizontal) - HANDLE).max(0.0);
        let kept = match n.split {
            Some(p) => p.clamp(0.0, room),
            None => {
                let pane = shown[usize::from(n.keep_end)];
                let s = self.wanted(
                    pane,
                    Size::along(horizontal, room, size.get(!horizontal)),
                    !horizontal,
                    horizontal,
                );
                s.get(horizontal).min(room / 2.0)
            }
        };
        if n.keep_end {
            (room - kept, kept)
        } else {
            (kept, room - kept)
        }
    }

    // ── Pose ────────────────────────────────────────────────────────────

    /// Pose une vue à sa taille finale, puis son contenu.
    fn put(&self, id: u64, x: f64, y: f64, size: Size) {
        let at = self.out.borrow().len();
        self.out.borrow_mut().push(Placed {
            id,
            x,
            y,
            w: size.w,
            h: size.h,
            content: None,
        });
        let n = &self.tree.nodes[&id];
        let shown = self.tree.shown(n);
        let room = Size::new(
            (size.w - n.padding.width()).max(0.0),
            (size.h - n.padding.height()).max(0.0),
        );
        match n.arrange {
            Arrange::Leaf | Arrange::Spacer => {}
            Arrange::Line { horizontal } => {
                let sizes = self.mains(n, &shown, horizontal, room, true, true);
                let mut main = 0.0;
                for (c, s) in shown.iter().zip(sizes) {
                    let (x, y) = if horizontal { (main, 0.0) } else { (0.0, main) };
                    self.place(
                        n,
                        room.w,
                        *c,
                        x,
                        y,
                        Size::along(horizontal, s, room.get(!horizontal)),
                    );
                    main += s + n.spacing;
                }
            }
            Arrange::Grid => {
                let columns = self.tracks(n, &shown, true, room.w, true, None, room.h);
                let rows = self.tracks(n, &shown, false, room.h, true, Some(&columns), 0.0);
                for c in shown {
                    let (row, col, rs, cs) = self.tree.nodes[&c].cell;
                    self.place(
                        n,
                        room.w,
                        c,
                        columns.start(col),
                        rows.start(row),
                        Size::new(columns.span(col, cs.max(1)), rows.span(row, rs.max(1))),
                    );
                }
            }
            Arrange::Flow => {
                self.flow(n, &shown, room.w, true);
            }
            Arrange::Layer => {
                for c in shown {
                    self.place(n, room.w, c, 0.0, 0.0, room);
                }
            }
            Arrange::Split { horizontal } => {
                if shown.len() < 2 {
                    for c in shown {
                        self.place(n, room.w, c, 0.0, 0.0, room);
                    }
                    return;
                }
                let cross = room.get(!horizontal);
                let (first, second) = self.split(n, &shown, horizontal, room);
                self.place(
                    n,
                    room.w,
                    shown[0],
                    0.0,
                    0.0,
                    Size::along(horizontal, first, cross),
                );
                let after = Size::along(horizontal, first + HANDLE, 0.0);
                self.place(
                    n,
                    room.w,
                    shown[1],
                    after.w,
                    after.h,
                    Size::along(horizontal, second, cross),
                );
            }
            Arrange::Scroll => {
                let Some(c) = shown.first() else { return };
                // Au moins la hauteur visible, pour qu'un contenu court puisse
                // s'étendre ou se centrer.
                let h = self
                    .wanted(*c, Size::new(room.w, FREE), true, false)
                    .h
                    .max(room.h);
                self.out.borrow_mut()[at].content = Some(h + n.padding.height());
                self.place(n, room.w, *c, 0.0, 0.0, Size::new(room.w, h));
            }
        }
    }

    /// Pose un enfant dans une case, selon ses marges et son alignement.
    /// `width` : largeur intérieure du parent, pour l'écriture de droite à
    /// gauche.
    fn place(&self, parent: &Node, width: f64, id: u64, x: f64, y: f64, case: Size) {
        let n = &self.tree.nodes[&id];
        let room = Size::new(
            (case.w - n.margins.width()).max(0.0),
            (case.h - n.margins.height()).max(0.0),
        );
        let (fill_w, fill_h) = (n.halign == Align::Fill, n.valign == Align::Fill);
        let mut halign = n.halign;
        let mut size = room;
        if let Some(max) = n.max_width.filter(|m| *m < room.w) {
            size.w = max;
            if fill_w {
                halign = Align::Center;
            }
        }
        if !fill_w || !fill_h {
            let s = self.wanted(id, case, fill_w, fill_h);
            if !fill_w {
                size.w = size.w.min(s.w - n.margins.width());
            }
            if !fill_h {
                size.h = size.h.min(s.h - n.margins.height());
            }
        }
        let left = n.margins.left + offset(halign, room.w - size.w);
        let top = n.margins.top + offset(n.valign, room.h - size.h);
        let x = if self.tree.rtl {
            width - x - left - size.w
        } else {
            x + left
        };
        self.put(
            id,
            parent.padding.left + x,
            parent.padding.top + y + top,
            size,
        );
    }
}

struct Tracks {
    sizes: Vec<f64>,
    /// Une piste vide ne prend pas d'espacement.
    used: Vec<bool>,
    gap: f64,
}

impl Tracks {
    fn gaps(&self) -> f64 {
        gaps(self.gap, self.used.iter().filter(|u| **u).count())
    }

    fn total(&self) -> f64 {
        self.sizes.iter().sum::<f64>() + self.gaps()
    }

    fn span(&self, at: usize, count: usize) -> f64 {
        let end = (at + count).min(self.sizes.len());
        self.sizes[at..end].iter().sum::<f64>()
            + gaps(self.gap, self.used[at..end].iter().filter(|u| **u).count())
    }

    fn start(&self, at: usize) -> f64 {
        self.sizes[..at]
            .iter()
            .zip(&self.used)
            .map(|(s, u)| s + if *u { self.gap } else { 0.0 })
            .sum()
    }
}

fn gaps(gap: f64, count: usize) -> f64 {
    gap * count.saturating_sub(1) as f64
}

fn offset(align: Align, free: f64) -> f64 {
    match align {
        Align::Center => free / 2.0,
        Align::End => free,
        _ => 0.0,
    }
}

/// Réduit les plus grands d'abord, jusqu'à tenir dans `room`.
fn shrink(sizes: &mut [f64], room: f64) {
    if sizes.iter().sum::<f64>() <= room {
        return;
    }
    let mut sorted = sizes.to_vec();
    sorted.sort_by(f64::total_cmp);
    let (mut left, mut cap) = (room, 0.0);
    for (i, s) in sorted.iter().enumerate() {
        cap = left / (sorted.len() - i) as f64;
        if *s > cap {
            break;
        }
        left -= s;
    }
    for s in sizes {
        *s = s.min(cap);
    }
}

fn share(sizes: &mut [f64], expand: &[bool], extra: f64) {
    let count = expand.iter().filter(|e| **e).count();
    if count == 0 || extra <= 0.0 {
        return;
    }
    for (s, _) in sizes.iter_mut().zip(expand).filter(|(_, e)| **e) {
        *s += extra / count as f64;
    }
}
