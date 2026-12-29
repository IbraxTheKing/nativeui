//! Règles de mise en page communes à tous les backends.

use nativeui_backend_uikit::layout::*;
use nativeui_platform::Align;

const V: Arrange = Arrange::Line { horizontal: false };
const H: Arrange = Arrange::Line { horizontal: true };

/// Feuilles : `id` 100 et plus. Taille naturelle 50 × 20, sauf les « textes »
/// (200 et plus), larges de 300 et hauts de 20 par ligne.
fn measure(id: u64, room: Size) -> Size {
    if id < 200 {
        return Size::new(50.0, 20.0);
    }
    let w = room.w.min(300.0);
    Size::new(w, 20.0 * (300.0 / w).ceil())
}

struct T(Tree);

impl T {
    fn new() -> Self {
        Self(Tree::default())
    }

    fn add(&mut self, id: u64, a: Arrange, children: &[u64], f: impl FnOnce(&mut Node)) {
        let mut n = Node::new(a);
        n.children = children.to_vec();
        f(&mut n);
        self.0.nodes.insert(id, n);
    }

    fn leaf(&mut self, id: u64) {
        self.add(id, Arrange::Leaf, &[], |_| {});
    }

    fn at(&self, root: u64, w: f64, h: f64, id: u64) -> (f64, f64, f64, f64) {
        let p = *self
            .0
            .layout(root, Size::new(w, h), &measure)
            .iter()
            .find(|p| p.id == id)
            .expect("vue posée");
        (p.x, p.y, p.w, p.h)
    }
}

#[test]
fn boite_verticale() {
    let mut t = T::new();
    t.add(1, V, &[100, 101, 102], |n| {
        n.spacing = 10.0;
        n.padding = Edges {
            top: 5.0,
            right: 6.0,
            bottom: 7.0,
            left: 8.0,
        };
    });
    t.leaf(100);
    t.add(101, Arrange::Leaf, &[], |n| n.vexpand = Some(true));
    t.add(102, Arrange::Leaf, &[], |n| n.halign = Align::End);
    assert_eq!(t.at(1, 200.0, 300.0, 100), (8.0, 5.0, 186.0, 20.0));
    assert_eq!(t.at(1, 200.0, 300.0, 101), (8.0, 35.0, 186.0, 228.0));
    assert_eq!(t.at(1, 200.0, 300.0, 102), (144.0, 273.0, 50.0, 20.0));
}

/// Un titre long cède la place au bouton, pas l'inverse.
#[test]
fn le_texte_extensible_cede() {
    let mut t = T::new();
    t.add(1, H, &[200, 100], |_| {});
    t.add(200, Arrange::Leaf, &[], |n| n.hexpand = Some(true));
    t.leaf(100);
    assert_eq!(t.at(1, 150.0, 100.0, 200), (0.0, 0.0, 100.0, 100.0));
    assert_eq!(t.at(1, 150.0, 100.0, 100), (100.0, 0.0, 50.0, 100.0));
}

#[test]
fn l_extension_remonte_et_se_partage() {
    let mut t = T::new();
    t.add(1, H, &[2, 3], |_| {});
    t.add(2, V, &[100], |_| {});
    t.add(3, V, &[101], |_| {});
    t.add(100, Arrange::Leaf, &[], |n| n.hexpand = Some(true));
    t.add(101, Arrange::Leaf, &[], |n| n.hexpand = Some(true));
    assert_eq!(t.at(1, 200.0, 50.0, 3), (100.0, 0.0, 100.0, 50.0));
    // Un refus explicite l'emporte sur le contenu.
    t.0.nodes.get_mut(&3).unwrap().hexpand = Some(false);
    assert_eq!(t.at(1, 200.0, 50.0, 3), (150.0, 0.0, 50.0, 50.0));
}

#[test]
fn espace_elastique() {
    let mut t = T::new();
    t.add(1, H, &[100, 5, 101], |_| {});
    t.leaf(100);
    t.add(5, Arrange::Spacer, &[], |_| {});
    t.leaf(101);
    assert_eq!(t.at(1, 300.0, 20.0, 101).0, 250.0);
}

/// La hauteur dépend de la largeur, à travers l'imbrication et le défilement.
#[test]
fn defilement() {
    let mut t = T::new();
    t.add(1, Arrange::Scroll, &[2], |_| {});
    t.add(2, V, &[200, 201], |n| n.spacing = 10.0);
    t.leaf(200);
    t.leaf(201);
    let out = t.0.layout(1, Size::new(100.0, 80.0), &measure);
    assert_eq!(out[0].content, Some(130.0), "deux textes de trois lignes");
    assert_eq!(t.at(1, 100.0, 80.0, 201), (0.0, 70.0, 100.0, 60.0));
    // Contenu court : il remplit la zone visible.
    assert_eq!(t.at(1, 300.0, 400.0, 2).3, 400.0);
}

#[test]
fn grille() {
    let mut t = T::new();
    t.add(1, Arrange::Grid, &[100, 101, 102, 103], |n| {
        n.row_spacing = 4.0;
        n.column_spacing = 6.0;
    });
    t.add(100, Arrange::Leaf, &[], |n| n.cell = (0, 0, 1, 1));
    t.add(101, Arrange::Leaf, &[], |n| {
        n.cell = (0, 1, 1, 1);
        n.hexpand = Some(true);
    });
    t.add(102, Arrange::Leaf, &[], |n| n.cell = (1, 0, 1, 2));
    // Ligne 5 : les lignes vides ne prennent pas de place.
    t.add(103, Arrange::Leaf, &[], |n| n.cell = (5, 0, 1, 1));
    assert_eq!(t.at(1, 200.0, 100.0, 101), (56.0, 0.0, 144.0, 20.0));
    assert_eq!(t.at(1, 200.0, 100.0, 102), (0.0, 24.0, 200.0, 20.0));
    assert_eq!(t.at(1, 200.0, 100.0, 103).1, 48.0);
}

#[test]
fn grille_fluide() {
    let mut t = T::new();
    t.add(1, Arrange::Flow, &[100, 101, 102], |n| n.spacing = 10.0);
    for id in 100..103 {
        t.leaf(id);
    }
    assert_eq!(t.at(1, 115.0, 100.0, 101), (62.5, 0.0, 52.5, 20.0));
    assert_eq!(t.at(1, 115.0, 100.0, 102), (0.0, 30.0, 52.5, 20.0));
    let free = t.0.natural(1, Size::new(FREE, FREE), &measure);
    assert_eq!((free.w, free.h), (170.0, 20.0));
}

#[test]
fn volets() {
    let mut t = T::new();
    t.add(1, Arrange::Split { horizontal: true }, &[100, 101], |n| {
        n.split = Some(80.0)
    });
    t.leaf(100);
    t.leaf(101);
    assert_eq!(
        t.at(1, 300.0, 50.0, 101),
        (80.0 + HANDLE, 0.0, 220.0 - HANDLE, 50.0)
    );
    t.0.nodes.get_mut(&1).unwrap().keep_end = true;
    assert_eq!(t.at(1, 300.0, 50.0, 101), (220.0, 0.0, 80.0, 50.0));
    // Un seul volet visible : toute la place, sans poignée.
    t.0.nodes.get_mut(&100).unwrap().visible = false;
    assert_eq!(t.at(1, 300.0, 50.0, 101), (0.0, 0.0, 300.0, 50.0));
    assert_eq!(t.0.handle_middle(1, Size::new(300.0, 50.0), &measure), None);
}

#[test]
fn largeur_maximale_et_marges() {
    let mut t = T::new();
    t.add(1, Arrange::Layer, &[100], |_| {});
    t.add(100, Arrange::Leaf, &[], |n| {
        n.max_width = Some(120.0);
        n.margins = Edges {
            top: 2.0,
            right: 10.0,
            bottom: 2.0,
            left: 30.0,
        };
    });
    assert_eq!(t.at(1, 240.0, 60.0, 100), (70.0, 2.0, 120.0, 56.0));
}

#[test]
fn page_masquee() {
    let mut t = T::new();
    t.add(1, Arrange::Layer, &[100, 101], |_| {});
    t.leaf(100);
    t.add(101, Arrange::Leaf, &[], |n| n.off_page = true);
    assert_eq!(t.0.layout(1, Size::new(10.0, 10.0), &measure).len(), 2);
}

#[test]
fn droite_a_gauche() {
    let mut t = T::new();
    t.0.rtl = true;
    t.add(1, H, &[100, 101], |n| {
        n.padding = Edges {
            left: 10.0,
            right: 20.0,
            ..Default::default()
        }
    });
    t.leaf(100);
    t.leaf(101);
    assert_eq!(t.at(1, 230.0, 20.0, 100).0, 160.0);
    assert_eq!(t.at(1, 230.0, 20.0, 101).0, 110.0);
}

/// Trop peu de place : personne ne déborde.
#[test]
fn place_insuffisante() {
    let mut t = T::new();
    t.add(1, H, &[100, 101, 102], |n| n.spacing = 5.0);
    for id in 100..103 {
        t.leaf(id);
    }
    for p in t.0.layout(1, Size::new(90.0, 20.0), &measure) {
        assert!(p.x + p.w <= 90.0 + 1e-9, "{p:?}");
    }
}

/// Trente niveaux imbriqués ne doivent pas doubler les mesures à chaque niveau.
#[test]
fn imbrication_profonde() {
    let mut t = T::new();
    for id in 1..30 {
        t.add(id, if id % 2 == 0 { H } else { V }, &[id + 1], |_| {});
    }
    t.add(30, V, &[200], |_| {});
    t.leaf(200);
    let calls = std::cell::Cell::new(0);
    t.0.layout(1, Size::new(100.0, 100.0), &|id, room| {
        calls.set(calls.get() + 1);
        measure(id, room)
    });
    assert!(calls.get() < 50, "{} mesures", calls.get());
}
