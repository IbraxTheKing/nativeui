//! La vue doit toujours être celle qu'un calcul complet donnerait.

use std::cell::Cell;
use std::rc::Rc;

use nativeui::{ListChange, ListModel};
use nativeui_data::SortFilter;

/// Générateur simple, reproductible.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

type Item = (u32, usize);

fn check(source: &ListModel<Item>, v: &SortFilter<Item>, sorted: bool, filtered: bool) {
    let all = source.to_vec();
    let mut want: Vec<usize> = (0..all.len()).filter(|i| !filtered || all[*i].0 % 3 != 0).collect();
    if sorted {
        want.sort_by_key(|i| all[*i].0);
    }
    let rows: Vec<usize> = (0..v.view().len()).map(|r| v.source_index(r).unwrap()).collect();
    assert_eq!(rows, want);
    assert_eq!(v.view().to_vec(), want.iter().map(|i| all[*i]).collect::<Vec<_>>());
}

#[test]
fn random_changes_match_a_full_computation() {
    for (sorted, filtered) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut r = Random(0x9e37_79b9_7f4a_7c15);
        let source: ListModel<Item> = ListModel::new();
        let v = SortFilter::new(&source);
        if sorted {
            v.set_sort(|a, b| a.0.cmp(&b.0));
        }
        if filtered {
            v.set_filter(|x| x.0 % 3 != 0);
        }
        for step in 0..3000 {
            let n = source.len();
            // Peu de valeurs différentes : beaucoup d'égalités.
            let item = |r: &mut Random| (r.below(20) as u32, step);
            match r.below(7) {
                0 | 1 => source.insert(r.below(n + 1), item(&mut r)),
                2 => {
                    let count = r.below(90);
                    let items = (0..count).map(|_| item(&mut r)).collect();
                    source.insert_many(r.below(n + 1), items);
                }
                3 | 4 if n > 0 => source.set(r.below(n), item(&mut r)),
                5 if n > 0 => {
                    let at = r.below(n);
                    source.remove_range(at..at + r.below(100));
                }
                6 => source.retain(|x| x.0 != 7),
                _ => {}
            }
            check(&source, &v, sorted, filtered);
        }
    }
}

#[test]
fn one_change_moves_one_row() {
    let source = ListModel::from_vec((0..10_000).collect::<Vec<i32>>());
    let v = SortFilter::new(&source);
    v.set_sort(|a, b| b.cmp(a));
    let resets = Rc::new(Cell::new(0));
    let (r, total) = (resets.clone(), Rc::new(Cell::new(0)));
    let t = total.clone();
    v.view().changed().connect(move |c| {
        t.set(t.get() + 1);
        r.set(r.get() + matches!(c, ListChange::Reset) as i32);
    });
    source.push(5);
    source.set(0, 1);
    source.remove(9);
    assert_eq!(resets.get(), 0);
    assert!(total.get() <= 4, "{} changements", total.get());
}

/// Un abonné servi avant la vue modifie la source pendant son émission.
#[test]
fn a_source_changed_while_it_notifies_stays_consistent() {
    let source = ListModel::from_vec(vec![(4, 0), (1, 1)]);
    let s = source.clone();
    let once = Cell::new(true);
    source.changed().connect(move |_| {
        if once.replace(false) {
            s.push((2, 9));
        }
    });
    let v = SortFilter::new(&source);
    v.set_sort(|a, b| a.0.cmp(&b.0));
    source.insert(0, (3, 3));
    check(&source, &v, true, false);
}

#[test]
fn the_view_stops_following_when_dropped() {
    let source = ListModel::from_vec(vec![1]);
    let view = SortFilter::new(&source).view().clone();
    source.push(2);
    assert_eq!(view.len(), 1);
    assert_eq!(source.changed().slot_count(), 0);
}
