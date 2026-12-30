//! Coût des mécanismes de notification du Core, sans dépendance :
//!
//! ```sh
//! cargo bench -p nativeui-core
//! ```
//!
//! Donne des ordres de grandeur à comparer avant et après une modification ;
//! ce n'est pas un test, rien n'échoue.

use std::cell::Cell;
use std::hint::black_box;
use std::rc::Rc;
use std::time::Instant;

use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_core::{channel, Context, ListModel, Property, Signal};
use nativeui_platform::{Prop, WidgetKind};

/// Meilleur temps de cinq passages, par opération.
fn measure(name: &str, ops: u32, mut run: impl FnMut()) {
    let best = (0..5)
        .map(|_| {
            let t = Instant::now();
            run();
            t.elapsed()
        })
        .min()
        .unwrap();
    println!("{name:<48} {:>8} ns", best.as_nanos() / u128::from(ops));
}

fn main() {
    let backend = RecordingBackend::new(presets::linux_gtk());
    let ctx = Context::install(backend.clone());
    let hits = Rc::new(Cell::new(0u64));

    for slots in [1, 10, 100] {
        let s: Signal<u32> = Signal::new();
        for _ in 0..slots {
            let h = hits.clone();
            s.connect(move |v| h.set(h.get() + u64::from(*v)));
        }
        measure(&format!("Signal::emit, {slots} abonné(s)"), 10_000, || (0..10_000).for_each(|i| s.emit(&i)));
    }

    let p = Property::new(0u32);
    let h = hits.clone();
    p.observe(move |v| h.set(h.get() + u64::from(*v)));
    let mut n = 0;
    measure("Property::set, valeur différente", 10_000, || {
        (0..10_000).for_each(|_| {
            n += 1;
            p.set(n);
        })
    });
    measure("Property::set, même valeur", 10_000, || (0..10_000).for_each(|_| p.set(black_box(n))));

    let source = Property::new(0u32);
    let last = source.map(|v| v + 1).map(|v| v + 1).map(|v| v + 1);
    let mut n = 0;
    measure("Property::map, chaîne de trois", 10_000, || {
        (0..10_000).for_each(|_| {
            n += 1;
            source.set(n);
        })
    });
    black_box(last.get());

    let label = ctx.create(WidgetKind::Label);
    let (c, text) = (ctx.clone(), Property::new(0u32));
    ctx.own(label, text.observe(move |v| c.set(label, Prop::Text(v.to_string()))));
    let mut n = 0;
    measure("Property liée à un widget (jusqu'au backend)", 10_000, || {
        (0..10_000).for_each(|_| {
            n += 1;
            text.set(n);
        });
        backend.take_log();
    });

    let (tx, rx) = channel::<u32>();
    let h = hits.clone();
    rx.attach(move |v| h.set(h.get() + u64::from(v)));
    measure("Canal, envoi et livraison", 10_000, || {
        (0..10_000).for_each(|i| tx.send(i).unwrap());
        backend.run_pending();
    });

    measure("ListModel::push, un abonné", 10_000, || {
        let m = ListModel::new();
        let h = hits.clone();
        m.changed().connect(move |_| h.set(h.get() + 1));
        (0..10_000).for_each(|i| m.push(i));
    });
    black_box(hits.get());
}
