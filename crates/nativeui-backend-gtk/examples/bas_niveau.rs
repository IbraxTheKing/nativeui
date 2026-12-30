//! Les couches basses sans la façade `nativeui` : le Core et un backend.
//!
//! ```sh
//! cargo run -p nativeui-backend-gtk --example bas_niveau
//! ```
//!
//! Le même code marche avec un autre backend : seule la création du contexte
//! change. Voir `docs/architecture/couches.md`.

#[cfg(target_os = "linux")]
fn main() {
    use std::rc::Rc;

    use nativeui_core::{Context, Property};
    use nativeui_platform::{Margins, Orientation, Prop, UiEvent, WidgetKind};

    let ctx = Context::install(nativeui_backend_gtk::GtkBackend::new().expect("GTK ne démarre pas"));

    let window = ctx.create(WidgetKind::Window);
    ctx.set(window, Prop::Title("Sans la façade".into()));
    ctx.set(window, Prop::DefaultSize { width: 360, height: 160 });
    let column = ctx.create(WidgetKind::Box(Orientation::Vertical));
    ctx.set(column, Prop::Spacing(12));
    ctx.set(column, Prop::Margins(Margins { top: 24, right: 24, bottom: 24, left: 24 }));
    ctx.append(window, column);

    let count = Property::new(0);
    let label = ctx.create(WidgetKind::Label);
    ctx.append(column, label);
    let c = ctx.clone();
    // La liaison disparaît avec le widget.
    ctx.own(label, count.observe(move |n| c.set(label, Prop::Text(format!("{n} clic(s)")))));

    let button = ctx.create(WidgetKind::Button);
    ctx.set(button, Prop::Text("Cliquer".into()));
    ctx.append(column, button);
    ctx.on_event(
        button,
        Rc::new(move |e| {
            if let UiEvent::Clicked(_) = e {
                count.update(|n| *n += 1);
            }
        }),
    );

    ctx.present(window);
    ctx.run();
}

#[cfg(not(target_os = "linux"))]
fn main() {}
