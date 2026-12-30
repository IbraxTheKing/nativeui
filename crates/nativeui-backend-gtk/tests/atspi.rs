//! L'arbre d'accessibilité vu de l'extérieur, comme le voit Orca : un autre
//! client du bus AT-SPI lit les rôles, noms, états et relations.
//!
//! Il faut un écran, un bus de session et `at-spi2-core` ; le test ne tourne
//! qu'avec `NATIVEUI_CONFORMANCE=1` :
//!
//! ```sh
//! NATIVEUI_CONFORMANCE=1 xvfb-run -a dbus-run-session -- cargo test -p nativeui-backend-gtk --test atspi
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gtk::gio;
use gtk::glib::Variant;
use gtk::prelude::*;
use nativeui_backend_gtk::GtkBackend;
use nativeui_platform::*;

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const ROOT: &str = "/org/a11y/atspi/accessible/root";
const APP_NAME: &str = "nativeui-atspi";

#[derive(Debug, Default, Clone)]
struct Seen {
    role: String,
    description: String,
    states: u64,
    labelled: bool,
}

/// Numéros d'`AtspiStateType`.
const CHECKED: u32 = 4;
const EXPANDED: u32 = 10;
const SELECTED: u32 = 23;
const REQUIRED: u32 = 33;
const INVALID: u32 = 36;

impl Seen {
    fn has(&self, state: u32) -> bool {
        self.states & (1 << state) != 0
    }
}

struct Reader(gio::DBusConnection);

impl Reader {
    fn call(&self, (bus, path): (&str, &str), interface: &str, method: &str, args: Option<&Variant>) -> Result<Variant, gtk::glib::Error> {
        self.0.call_sync(Some(bus), path, interface, method, args, None, gio::DBusCallFlags::NONE, 3000, gio::Cancellable::NONE)
    }

    fn text(&self, at: (&str, &str), property: &str) -> String {
        let args = (ACCESSIBLE, property).to_variant();
        let v = self.call(at, "org.freedesktop.DBus.Properties", "Get", Some(&args));
        v.ok().and_then(|v| v.child_value(0).as_variant()).and_then(|v| v.get()).unwrap_or_default()
    }

    /// Les nœuds sous `at`, un parent avant ses enfants.
    fn walk(&self, at: (&str, &str), out: &mut Vec<(String, Seen)>) {
        let role = self.call(at, ACCESSIBLE, "GetRoleName", None).map(|v| v.child_value(0).get().unwrap_or_default()).unwrap_or_default();
        let states = self.call(at, ACCESSIBLE, "GetState", None).ok().and_then(|v| v.child_value(0).get::<Vec<u32>>()).unwrap_or_default();
        let states = states.iter().take(2).enumerate().fold(0, |n, (i, s)| n | u64::from(*s) << (32 * i));
        let relations = self.call(at, ACCESSIBLE, "GetRelationSet", None).map(|v| v.child_value(0));
        // 2 : ATSPI_RELATION_LABELLED_BY.
        let labelled = relations.is_ok_and(|r| r.iter().any(|r| r.child_value(0).get::<u32>() == Some(2)));
        out.push((self.text(at, "Name"), Seen { role, description: self.text(at, "Description"), states, labelled }));
        let Ok(children) = self.call(at, ACCESSIBLE, "GetChildren", None) else { return };
        for c in children.child_value(0).iter() {
            if let (Some(bus), Some(path)) = (c.child_value(0).str(), c.child_value(1).str()) {
                self.walk((bus, path), out);
            }
        }
    }
}

/// Lit l'application entière, dès qu'elle est inscrite au registre.
fn read() -> Result<Vec<(String, Seen)>, String> {
    let session = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(|e| e.to_string())?;
    let address = Reader(session).call(("org.a11y.Bus", "/org/a11y/bus"), "org.a11y.Bus", "GetAddress", None).map_err(|e| format!("at-spi2-core manque : {e}"))?;
    let flags = gio::DBusConnectionFlags::AUTHENTICATION_CLIENT | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION;
    let bus = gio::DBusConnection::for_address_sync(address.child_value(0).str().unwrap_or_default(), flags, None, gio::Cancellable::NONE).map_err(|e| e.to_string())?;
    let reader = Reader(bus);
    let start = Instant::now();
    let mut last = Vec::new();
    while start.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
        let mut all = Vec::new();
        reader.walk(("org.a11y.atspi.Registry", ROOT), &mut all);
        if all.iter().any(|(n, _)| n == "Dernier") {
            return Ok(all);
        }
        last = all;
    }
    Err(format!("arbre incomplet : {last:#?}"))
}

fn main() {
    if !std::env::var("NATIVEUI_CONFORMANCE").is_ok_and(|v| v == "1") {
        eprintln!("lecture AT-SPI ignorée (NATIVEUI_CONFORMANCE=1 pour la lancer)");
        return;
    }
    gtk::glib::set_prgname(Some(APP_NAME));
    let b = GtkBackend::new().expect("GTK ne démarre pas");
    b.set_event_sink(Rc::new(|_| {}));
    let next = RefCell::new(0u64);
    let make = |kind: WidgetKind, props: Vec<Prop>| {
        *next.borrow_mut() += 1;
        let id = WidgetId(*next.borrow());
        b.apply(Mutation::Create { id, kind });
        props.into_iter().for_each(|prop| b.apply(Mutation::Set { id, prop }));
        id
    };
    let name = |s: &str| Prop::AccessibleName(s.into());
    let state = |s: AccessibleState| Prop::AccessibleState(s);
    let window = make(WidgetKind::Window, vec![Prop::Title("AT-SPI".into())]);
    let root = make(WidgetKind::Box(Orientation::Vertical), vec![]);
    let label = make(WidgetKind::Label, vec![Prop::Text("Courriel".into())]);
    let on = Some(true);
    let widgets = [
        make(WidgetKind::Button, vec![Prop::Text("Natif".into())]),
        label,
        make(WidgetKind::LineEdit, vec![Prop::AccessibleLabelledBy(Some(label)), state(AccessibleState { required: true, invalid: true, ..Default::default() }), Prop::AccessibleDescription("Champ".into())]),
        make(WidgetKind::Canvas, vec![Prop::AccessibleRole(AccessibleRole::CheckBox), name("Case dessinée"), Prop::AccessibleDescription("Aide".into()), state(AccessibleState { checked: on, ..Default::default() })]),
        make(WidgetKind::Canvas, vec![Prop::AccessibleRole(AccessibleRole::TreeItem), name("Nœud"), state(AccessibleState { expanded: on, selected: on, ..Default::default() })]),
        make(WidgetKind::Canvas, vec![Prop::AccessibleRole(AccessibleRole::Presentation), name("Décor")]),
        make(WidgetKind::Label, vec![Prop::Text("Secret".into()), Prop::AccessibleHidden(true)]),
        make(WidgetKind::Label, vec![Prop::Text("Dernier".into())]),
    ];
    for (index, child) in widgets.into_iter().enumerate() {
        b.apply(Mutation::Insert { parent: root, child, index });
    }
    b.apply(Mutation::Insert { parent: window, child: root, index: 0 });
    b.apply(Mutation::Set { id: window, prop: Prop::Visible(true) });

    // Le lecteur est sur un autre thread : l'application doit lui répondre.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || tx.send(read()));
    let seen = Rc::new(RefCell::new(None));
    let (slot, backend) = (seen.clone(), b.clone());
    b.start_timer(20, Box::new(move || match rx.try_recv() {
        Ok(r) => {
            *slot.borrow_mut() = Some(r);
            backend.quit();
            false
        }
        Err(_) => true,
    }));
    b.run();
    let tree = seen.borrow_mut().take().expect("pas de lecture").unwrap_or_else(|e| panic!("{e}"));
    let get = |n: &str| tree.iter().find(|(name, _)| name == n).unwrap_or_else(|| panic!("« {n} » absent : {tree:#?}")).1.clone();

    assert!(get("Natif").role.contains("button"), "{:?}", get("Natif"));
    let case = get("Case dessinée");
    assert_eq!((case.role.replace(' ', ""), case.description.as_str(), case.has(CHECKED)), ("checkbox".to_string(), "Aide", true), "{case:?}");
    let node = get("Nœud");
    assert!(node.role.replace(' ', "") == "treeitem" && node.has(EXPANDED) && node.has(SELECTED), "{node:?}");
    let field = tree.iter().map(|(_, s)| s).find(|s| s.description == "Champ").expect("champ absent");
    assert!(field.labelled && field.has(REQUIRED) && field.has(INVALID), "{field:?}");
    assert!(!tree.iter().any(|(n, _)| n == "Secret"), "un widget caché est lu : {tree:#?}");
    println!("arbre AT-SPI conforme : {} nœuds", tree.len());
}
