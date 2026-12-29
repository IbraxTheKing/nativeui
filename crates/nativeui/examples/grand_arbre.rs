//! Grande arborescence virtualisée : 100 000 dossiers racines, enfants
//! chargés au premier dépliage, une poignée de widgets de ligne.
//!
//! ```sh
//! cargo run -p nativeui --example grand_arbre
//! GRAND_ARBRE_DEPLIER=1 NATIVEUI_AUTO_SCREENSHOT=arbre.png cargo run -p nativeui --example grand_arbre
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nativeui::prelude::*;

/// Chemin d'un nœud : `[3, 1]` est le 2ᵉ enfant de la 4ᵉ racine.
type Node = Vec<u32>;

/// Ligne recyclée : un bouton plat qui retient l'indice qu'il affiche.
#[derive(Clone)]
struct Row {
    button: PushButton,
    index: Rc<Cell<usize>>,
}

impl Widget for Row {
    fn widget_id(&self) -> WidgetId {
        self.button.widget_id()
    }
}

fn key(n: &Node) -> u64 {
    n.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| {
        (h ^ x as u64).wrapping_mul(0x100_0000_01b3)
    })
}

fn main() {
    let app = Application::new("org.nativeui.grand-arbre");
    let window = MainWindow::new();
    window.set_window_title("Grande arborescence");
    window.resize(520, 640);

    let loads = Rc::new(Cell::new(0usize));
    let handle: Rc<RefCell<Option<VirtualTreeView<Node, Row>>>> = Rc::default();
    let (h, ld) = (handle.clone(), loads.clone());
    let tree = VirtualTreeView::new(
        32,
        key,
        |n: &Node| n.len() < 4,
        move |parent: Option<&Node>| {
            ld.set(ld.get() + 1);
            match parent {
                None => (0..100_000).map(|i| vec![i]).collect(),
                Some(p) => (0..6)
                    .map(|i| p.iter().copied().chain([i]).collect())
                    .collect(),
            }
        },
        move || {
            let row = Row {
                button: PushButton::new(""),
                index: Rc::default(),
            };
            row.button.set_style(ButtonStyle::Flat);
            let (h, i) = (h.clone(), row.index.clone());
            row.button.clicked().connect(move |_| {
                if let Some(t) = h.borrow().as_ref() {
                    t.toggle(i.get());
                    t.set_selected(Some(i.get()));
                }
            });
            row
        },
        |row: &Row, n: &Node, st| {
            row.index.set(st.index);
            let chevron = if !st.has_children {
                "   "
            } else if st.expanded {
                "▾ "
            } else {
                "▸ "
            };
            let name = if n.len() == 1 {
                format!("dossier {}", n[0])
            } else {
                format!(
                    "élément {}",
                    n.iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(".")
                )
            };
            row.button.set_text(format!(
                "{}{chevron}{name}{}",
                "      ".repeat(st.depth),
                if st.selected { "  ●" } else { "" }
            ));
        },
    );
    tree.set_vexpand(true);
    *handle.borrow_mut() = Some(tree.clone());

    let status = Label::new("");
    status.set_tone(Tone::Dim);
    let (s, t, ld) = (status.clone(), tree.clone(), loads.clone());
    let tick = Timer::new();
    tick.set_interval(500);
    tick.timeout().connect(move |_| {
        s.set_text(format!(
            "{} lignes visibles · {} widgets de ligne · {} chargements d'enfants",
            t.rows().len(),
            t.list().active_rows(),
            ld.get()
        ));
    });
    tick.start();

    if std::env::var_os("GRAND_ARBRE_DEPLIER").is_some() {
        let t = tree.clone();
        Timer::single_shot(800, move || {
            t.expand(0);
            t.expand(1);
            t.expand(2);
            t.set_selected(Some(3));
        });
    }

    let page = VBoxLayout::new();
    page.set_contents_margins(12, 12, 12, 12);
    page.add_widget(&status);
    page.add_widget(&tree);
    window.set_central_widget(&page);
    window.show();
    std::mem::forget(tick);
    app.exec();
}
