//! Travail long hors du thread de l'interface : progression, annulation,
//! résultat. L'interface reste fluide.
//!
//! ```sh
//! cargo run -p nativeui --example arriere_plan
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use nativeui::prelude::*;

const LIMIT: u64 = 3_000_000;

enum Message {
    Progress(f64),
    /// `None` : annulé.
    Done(Option<u64>),
}

fn is_prime(n: u64) -> bool {
    n > 1 && (2..).take_while(|d| d * d <= n).all(|d| n % d != 0)
}

fn main() {
    let app = Application::new("org.nativeui.arriere-plan");
    let window = MainWindow::new();
    window.set_window_title("Travail en arrière-plan");
    window.resize(420, 200);

    let status = Label::new("Compter les nombres premiers jusqu'à 3 millions.");
    let bar = ProgressBar::new();
    bar.set_range(0.0, 1.0);
    let start = PushButton::new("Démarrer");
    start.set_style(ButtonStyle::Accent);
    let cancel = PushButton::new("Annuler");
    cancel.set_enabled(false);

    // Drapeau du calcul en cours, partagé avec son thread.
    let stop: Rc<RefCell<Arc<AtomicBool>>> = Rc::default();

    let (st, b, go, no, flag) = (
        status.clone(),
        bar.clone(),
        start.clone(),
        cancel.clone(),
        stop.clone(),
    );
    start.clicked().connect(move |_| {
        go.set_enabled(false);
        no.set_enabled(true);
        st.set_text("Calcul en cours…");

        let stop = Arc::new(AtomicBool::new(false));
        *flag.borrow_mut() = stop.clone();

        // Le `Sender` part dans le thread ; `attach` reçoit sur l'interface.
        // Aucun widget ne peut passer dans le thread : le compilateur le refuse.
        let (tx, rx) = channel();
        let (st, b, go, no) = (st.clone(), b.clone(), go.clone(), no.clone());
        rx.attach(move |message| match message {
            Message::Progress(p) => b.set_value(p),
            Message::Done(result) => {
                st.set_text(match result {
                    Some(n) => format!("{n} nombres premiers."),
                    None => "Annulé.".to_string(),
                });
                go.set_enabled(true);
                no.set_enabled(false);
            }
        });
        thread::spawn(move || {
            let mut count = 0;
            for n in 0..LIMIT {
                if n % (LIMIT / 100) == 0 {
                    if stop.load(Ordering::Relaxed) {
                        let _ = tx.send(Message::Done(None));
                        return;
                    }
                    let _ = tx.send(Message::Progress(n as f64 / LIMIT as f64));
                }
                count += u64::from(is_prime(n));
            }
            let _ = tx.send(Message::Progress(1.0));
            let _ = tx.send(Message::Done(Some(count)));
        });
    });
    cancel
        .clicked()
        .connect(move |_| stop.borrow().store(true, Ordering::Relaxed));

    let buttons = HBoxLayout::with_spacing(8);
    buttons.add_widget(&start);
    buttons.add_widget(&cancel);
    let page = VBoxLayout::with_spacing(12);
    page.set_padding(24);
    page.add_widget(&status);
    page.add_widget(&bar);
    page.add_widget(&buttons);
    window.set_central_widget(&page);
    window.show();
    // `NATIVEUI_DEMO=1` : démarre tout seul (captures, essais).
    if std::env::var_os("NATIVEUI_DEMO").is_some() {
        Timer::single_shot(300, move || start.click());
    }
    app.exec();
}
