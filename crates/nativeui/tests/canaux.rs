//! Canaux vers le thread UI (fiche d'évolution, phase 2, § 5).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use nativeui::prelude::*;
use nativeui_core::testing::{presets, RecordingBackend};

fn app() -> (Application, Rc<RecordingBackend>) {
    let b = RecordingBackend::new(presets::linux_gtk());
    (Application::with_backend("test.canaux", b.clone()), b)
}

#[test]
fn unbounded_delivers_in_order_with_a_single_wake() {
    let (_app, b) = app();
    let (tx, rx) = channel::<u32>();
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = got.clone();
    rx.attach(move |v| g.borrow_mut().push(v));
    b.run_pending();
    for i in 0..100 {
        tx.send(i).unwrap();
    }
    // Cent envois, un seul réveil en attente.
    assert_eq!(b.pending_posts(), 1);
    b.run_pending();
    assert_eq!(*got.borrow(), (0..100).collect::<Vec<_>>());
}

#[test]
fn values_sent_before_attach_are_kept() {
    let (_app, b) = app();
    let (tx, rx) = channel::<&'static str>();
    tx.send("a").unwrap();
    tx.send("b").unwrap();
    assert_eq!(b.pending_posts(), 0);
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = got.clone();
    rx.attach(move |v| g.borrow_mut().push(v));
    b.run_pending();
    assert_eq!(*got.borrow(), vec!["a", "b"]);
}

#[test]
fn ui_thread_is_never_flooded() {
    let (_app, b) = app();
    let (tx, rx) = channel::<usize>();
    let seen = Rc::new(RefCell::new(0usize));
    let s = seen.clone();
    rx.attach(move |_| *s.borrow_mut() += 1);
    b.run_pending();
    let total = MAX_PER_WAKE * 3 + 10;
    for i in 0..total {
        tx.send(i).unwrap();
    }
    // Chaque tour de boucle traite au plus MAX_PER_WAKE valeurs puis rend la main.
    let mut turns = 0;
    while b.run_posted_once() > 0 {
        turns += 1;
        assert!(*seen.borrow() <= turns * MAX_PER_WAKE);
    }
    assert_eq!(turns, 4);
    assert_eq!(*seen.borrow(), total);
}

#[test]
fn latest_keeps_only_the_last_value() {
    let (_app, b) = app();
    let (tx, rx) = latest_channel::<u32>();
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = got.clone();
    rx.attach(move |v| g.borrow_mut().push(v));
    b.run_pending();
    for i in 0..50 {
        tx.send(i).unwrap();
    }
    assert_eq!(tx.pending(), 1);
    b.run_pending();
    assert_eq!(*got.borrow(), vec![49]);
}

#[test]
fn batch_groups_values() {
    let (_app, b) = app();
    let (tx, rx) = batch_channel::<u32>();
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = got.clone();
    rx.attach_batch(4, move |lot| g.borrow_mut().push(lot));
    b.run_pending();
    for i in 0..10 {
        tx.send(i).unwrap();
    }
    b.run_pending();
    assert_eq!(
        *got.borrow(),
        vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![8, 9]]
    );
}

#[test]
fn bounded_applies_backpressure() {
    let (_app, b) = app();
    let (tx, rx) = bounded_channel::<u32>(2);
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = got.clone();
    rx.attach(move |v| g.borrow_mut().push(v));
    b.run_pending();
    tx.try_send(1).unwrap();
    tx.try_send(2).unwrap();
    assert!(matches!(tx.try_send(3), Err(TrySendError::Full(3))));
    assert_eq!(tx.capacity(), Some(2));

    // Un producteur bloqué reprend dès que le thread UI a vidé le canal.
    let worker = std::thread::spawn(move || {
        tx.send(3).unwrap();
        tx.send(4).unwrap();
    });
    std::thread::sleep(Duration::from_millis(50));
    assert!(!worker.is_finished(), "le producteur doit attendre");
    while !worker.is_finished() {
        b.run_pending();
        std::thread::sleep(Duration::from_millis(5));
    }
    worker.join().unwrap();
    b.run_pending();
    assert_eq!(*got.borrow(), vec![1, 2, 3, 4]);
}

#[test]
fn send_fails_once_receiver_is_gone() {
    let (_app, _b) = app();
    let (tx, rx) = bounded_channel::<u32>(1);
    drop(rx);
    assert!(tx.send(1).is_err());
    assert!(matches!(tx.try_send(2), Err(TrySendError::Disconnected(2))));
}

#[test]
fn receiver_detaches_when_senders_are_gone() {
    let (_app, b) = app();
    let (tx, rx) = channel::<u32>();
    let probe = Rc::new(());
    let p = probe.clone();
    rx.attach(move |_| {
        let _ = &p;
    });
    let tx2 = tx.clone();
    std::thread::spawn(move || tx2.send(1).unwrap())
        .join()
        .unwrap();
    drop(tx);
    b.run_pending();
    // Le closure (et ce qu'il capture) est libéré.
    assert_eq!(Rc::strong_count(&probe), 1);
}
