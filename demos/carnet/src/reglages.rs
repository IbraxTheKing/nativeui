//! Thème, clavier et autorisations.

use nativeui::prelude::*;
use nativeui_mobile::{request_permission, KeyboardInput, Permission, ReturnKey, ScreenInfo};

pub fn page(info: &ScreenInfo) -> ScrollArea {
    let (scroll, body) = crate::page("Réglages");

    let theme = SegmentedControl::new(&["Système", "Clair", "Sombre"]);
    theme.current_index_changed().connect(|i| {
        nativeui::set_color_scheme(match i {
            Some(1) => ColorScheme::Light,
            Some(2) => ColorScheme::Dark,
            _ => ColorScheme::System,
        })
    });
    crate::labelled(&body, "Thème", &theme);

    for (label, input) in [
        ("Âge", KeyboardInput::Number),
        ("Téléphone", KeyboardInput::Phone),
        ("Site web", KeyboardInput::Url),
    ] {
        let field = LineEdit::new();
        field.set_keyboard(input, ReturnKey::Done);
        crate::labelled(&body, label, &field);
    }

    let result = Label::new("");
    result.set_word_wrap(true);
    result.set_accessible_live(Some(Politeness::Polite));
    let ask = PushButton::new("Autoriser les notifications");
    let r = result.clone();
    ask.clicked().connect(move |_| {
        let answer = r.clone();
        if let Err(e) = request_permission(Permission::Notifications, move |s| {
            answer.set_text(format!("Réponse : {s:?}"))
        }) {
            r.set_text(e.to_string());
        }
    });
    body.add_widget(&ask);
    body.add_widget(&result);

    let metrics = Label::new("");
    metrics.set_tone(Tone::Dim);
    metrics.set_word_wrap(true);
    let show = {
        let metrics = metrics.clone();
        move |m: &nativeui_mobile::ScreenMetrics| {
            let i = m.insets();
            metrics.set_text(format!(
                "Écran {:.0} × {:.0}, bords {:.0} · {:.0} · {:.0} · {:.0}",
                m.width, m.height, i.top, i.right, i.bottom, i.left
            ));
        }
    };
    show(&info.metrics());
    info.changed().connect(show);
    body.add_widget(&metrics);
    scroll
}
