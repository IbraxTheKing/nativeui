//! Contrat stable de `ListModel` : les changements suffisent à tenir une
//! copie à jour. Toutes les vues reposent dessus.

use std::cell::RefCell;
use std::rc::Rc;

use nativeui_core::{ListChange, ListModel};

#[test]
fn replaying_changes_rebuilds_the_model() {
    let model = ListModel::from_vec(vec![1u32, 2, 3]);
    let copy = Rc::new(RefCell::new(model.to_vec()));
    let (m, c) = (model.clone(), copy.clone());
    model.changed().connect(move |change| {
        let mut c = c.borrow_mut();
        match *change {
            ListChange::Inserted { index, count } => {
                let new: Vec<_> = (index..index + count).filter_map(|i| m.get(i)).collect();
                assert_eq!(new.len(), count, "le modèle doit déjà contenir les ajouts");
                c.splice(index..index, new);
            }
            ListChange::Removed { index, count } => {
                c.drain(index..index + count);
            }
            ListChange::Changed { index } => {
                c[index] = m.get(index).expect("élément changé présent")
            }
            _ => *c = m.to_vec(),
        }
    });

    let mut seed = 11u64;
    let mut rnd = |n: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n.max(1)
    };
    for i in 0..2000u32 {
        let at = rnd(model.len() + 1);
        match rnd(10) {
            0 => model.push(i),
            1 => model.insert(at, i),
            2 => model.insert_many(at, vec![i; rnd(5)]),
            3 => model.extend(vec![i; rnd(4)]),
            4 => drop(model.remove(at)),
            5 => {
                let end = (at + rnd(4)).min(model.len());
                model.remove_range(at..end);
            }
            6 if at < model.len() => model.set(at, i),
            7 => model.update(at, |v| *v += 1),
            8 => {
                let k = rnd(5) as u32 + 2;
                model.retain(|v| v % k != 0);
            }
            9 if rnd(20) == 0 => model.replace_all(vec![i; 6]),
            _ => {}
        }
        assert_eq!(*copy.borrow(), model.to_vec(), "étape {i}");
    }
}
