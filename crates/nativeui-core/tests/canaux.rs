//! Canaux : annulation, saturation, concurrence, fin (sans la façade).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_core::{batch_channel, bounded_channel, channel, latest_channel, Context, TrySendError};
use nativeui_platform::WidgetKind;

fn context() -> (Context, Rc<RecordingBackend>) {
    let b = RecordingBackend::new(presets::linux_gtk());
    (Context::install(b.clone()), b)
}

#[test]
fn disconnecting_stops_delivery_and_tells_the_sender() {
    let (_ctx, b) = context();
    let (tx, rx) = channel::<u32>();
    let hits = Rc::new(Cell::new(0));
    let h = hits.clone();
    let reception = rx.attach(move |_| h.set(h.get() + 1));
    tx.send(1).unwrap();
    b.run_pending();
    tx.send(2).unwrap();
    reception.disconnect();
    b.run_pending();
    assert_eq!(hits.get(), 1, "la valeur en attente est abandonnée");
    assert_eq!(tx.send(3).unwrap_err().0, 3);
    assert_eq!(tx.pending(), 0);
}

#[test]
fn destroying_the_widget_ends_the_channel() {
    let (ctx, b) = context();
    let label = ctx.create(WidgetKind::Label);
    let held = Rc::new(());
    let (tx, rx) = latest_channel::<u32>();
    let h = held.clone();
    ctx.own(label, rx.attach(move |_| assert_eq!(Rc::strong_count(&h), 2)));
    tx.send(1).unwrap();
    b.run_pending();
    ctx.destroy(label);
    assert!(tx.send(2).is_err());
    b.run_pending();
    assert_eq!(Rc::strong_count(&held), 1, "le closure est libéré avec le widget");
}

#[test]
fn a_closure_can_cancel_its_own_channel_mid_wake() {
    let (_ctx, b) = context();
    let (tx, rx) = channel::<u32>();
    let own: Rc<RefCell<Option<nativeui_core::Connection>>> = Rc::default();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (o, s) = (own.clone(), seen.clone());
    *own.borrow_mut() = Some(rx.attach(move |v| {
        s.borrow_mut().push(v);
        if v == 2 {
            o.borrow_mut().take().unwrap().disconnect();
        }
    }));
    for v in 0..10 {
        tx.send(v).unwrap();
    }
    b.run_pending();
    assert_eq!(*seen.borrow(), vec![0, 1, 2]);
    assert!(tx.send(11).is_err());
}

#[test]
fn cancelling_wakes_a_blocked_sender() {
    let (_ctx, b) = context();
    let (tx, rx) = bounded_channel::<u32>(1);
    let reception = rx.attach(|_| {});
    b.run_pending();
    let (ready, started) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        tx.send(1).unwrap();
        ready.send(()).unwrap();
        // Plein : attend, puis apprend que plus personne ne reçoit.
        tx.send(2).is_err()
    });
    started.recv().unwrap();
    std::thread::sleep(Duration::from_millis(30));
    assert!(!worker.is_finished());
    reception.disconnect();
    assert!(worker.join().unwrap());
}

#[test]
#[should_panic(expected = "try_send")]
fn blocking_send_from_the_ui_thread_panics_instead_of_freezing() {
    let (_ctx, _b) = context();
    let (tx, rx) = bounded_channel::<u32>(1);
    rx.attach(|_| {});
    tx.send(1).unwrap();
    let _ = tx.send(2);
}

#[test]
fn errors_are_standard_errors() {
    #[derive(Debug, PartialEq)]
    struct Value(u8);
    let (_ctx, _b) = context();
    let (tx, rx) = bounded_channel::<Value>(1);
    tx.try_send(Value(1)).unwrap();
    let full: Box<dyn std::error::Error> = Box::new(tx.try_send(Value(2)).unwrap_err());
    assert_eq!(full.to_string(), "canal plein");
    drop(rx);
    let e = tx.try_send(Value(3)).unwrap_err();
    assert!(matches!(e, TrySendError::Disconnected(_)));
    assert_eq!(e.into_inner(), Value(3));
}

#[test]
fn overload_from_many_threads_keeps_order_and_loses_nothing() {
    const THREADS: usize = 8;
    const EACH: usize = 5_000;
    let (_ctx, b) = context();
    let (tx, rx) = bounded_channel::<(usize, usize)>(64);
    let next = Rc::new(RefCell::new(vec![0; THREADS]));
    let n = next.clone();
    rx.attach_batch(100, move |lot| {
        assert!(lot.len() <= 64, "jamais plus que la capacité");
        for (t, i) in lot {
            assert_eq!(n.borrow()[t], i, "ordre du thread {t}");
            n.borrow_mut()[t] += 1;
        }
    });
    let workers: Vec<_> = (0..THREADS)
        .map(|t| {
            let tx = tx.clone();
            std::thread::spawn(move || (0..EACH).for_each(|i| tx.send((t, i)).unwrap()))
        })
        .collect();
    drop(tx);
    while workers.iter().any(|w| !w.is_finished()) {
        b.run_pending();
        std::thread::yield_now();
    }
    workers.into_iter().for_each(|w| w.join().unwrap());
    b.run_pending();
    assert_eq!(*next.borrow(), vec![EACH; THREADS]);
}

#[test]
fn a_channel_owned_by_another_channel_can_be_dropped() {
    let (_ctx, b) = context();
    let (tx, rx) = channel::<u32>();
    let (inner_tx, inner_rx) = batch_channel::<u32>();
    let inner = inner_rx.attach_batch(8, |_| {}).scoped();
    // Le closure du premier possède la réception du second.
    let outer = rx.attach(move |_| {
        let _ = &inner;
    });
    outer.disconnect();
    assert!(inner_tx.send(1).is_err());
    drop(tx);
    b.run_pending();
}
