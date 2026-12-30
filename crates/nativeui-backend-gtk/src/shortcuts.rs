//! Raccourcis globaux par le portail XDG (`org.freedesktop.portal.GlobalShortcuts`),
//! seule voie permise sous Wayland. L'utilisateur donne son accord, et peut
//! choisir d'autres touches.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk::gio::{self, prelude::*};
use gtk::glib::{self, variant::ObjectPath, Variant, VariantDict, VariantTy};

use nativeui_platform::{GlobalShortcutToken, Key, PlatformError, PlatformResult, Shortcut};

const BUS: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";
/// Identifiant du raccourci dans sa session : une session par raccourci.
const ID: &str = "raccourci";

type Ready = Box<dyn FnOnce(PlatformResult<()>)>;

struct Registered {
    /// Gardée ici : le bus partagé se ferme avec sa dernière référence, et les
    /// abonnements avec lui.
    bus: gio::DBusConnection,
    pressed: Rc<dyn Fn()>,
    session: RefCell<Option<String>>,
    signal: RefCell<Option<gio::SignalSubscriptionId>>,
}

#[derive(Default)]
pub(crate) struct Shortcuts {
    next: Cell<u64>,
    active: Rc<RefCell<HashMap<u64, Rc<Registered>>>>,
}

/// Nom xkb d'un caractère : « a », « eacute », « comma ».
fn char_name(c: char) -> Option<String> {
    // SAFETY : fonction pure, sans pointeur.
    let k: gtk::gdk::Key = unsafe { glib::translate::from_glib(gtk::gdk::ffi::gdk_unicode_to_keyval(c as u32)) };
    k.name().map(|n| n.to_string())
}

/// « CTRL+SHIFT+space », notation des raccourcis de freedesktop.org.
fn trigger(s: &Shortcut) -> Option<String> {
    let key = match s.key {
        Key::Char(c) => char_name(c)?,
        Key::F(n) => format!("F{n}"),
        Key::Enter => "Return".into(),
        Key::Escape => "Escape".into(),
        Key::Tab => "Tab".into(),
        Key::Delete => "Delete".into(),
        Key::Backspace => "BackSpace".into(),
        Key::Space => "space".into(),
        Key::Left => "Left".into(),
        Key::Right => "Right".into(),
        Key::Up => "Up".into(),
        Key::Down => "Down".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "Prior".into(),
        Key::PageDown => "Next".into(),
        Key::Insert => "Insert".into(),
        _ => return None,
    };
    let mods = [(s.primary, "CTRL+"), (s.alt, "ALT+"), (s.shift, "SHIFT+")];
    Some(mods.iter().filter(|m| m.0).map(|m| m.1).chain([key.as_str()]).collect())
}

fn failed(e: glib::Error) -> PlatformError {
    let absent = [gio::DBusError::ServiceUnknown, gio::DBusError::UnknownInterface, gio::DBusError::UnknownMethod];
    if absent.iter().any(|a| e.matches(*a)) {
        return "ce bureau n'a pas de portail pour les raccourcis globaux".into();
    }
    PlatformError::Failed(format!("raccourcis globaux : {}", e.message()))
}

/// Appelle une méthode du portail qui répond par un objet `Request` : `done`
/// reçoit ses résultats, ou l'erreur.
fn request(bus: &gio::DBusConnection, method: &str, args: impl FnOnce(VariantDict) -> Variant, done: impl FnOnce(PlatformResult<VariantDict>) + 'static) {
    thread_local!(static COUNT: Cell<u32> = const { Cell::new(0) });
    let token = COUNT.with(|c| {
        c.set(c.get() + 1);
        format!("nativeui{}_{}", std::process::id(), c.get())
    });
    let sender = bus.unique_name().unwrap_or_default().trim_start_matches(':').replace('.', "_");
    let path = format!("{PATH}/request/{sender}/{token}");
    let options = VariantDict::new(None);
    options.insert("handle_token", &token);

    // S'abonner avant d'appeler : la réponse peut arriver tout de suite.
    type Done = Box<dyn FnOnce(PlatformResult<VariantDict>)>;
    let done: Rc<RefCell<Option<Done>>> = Rc::new(RefCell::new(Some(Box::new(done))));
    let signal = Rc::new(RefCell::new(None::<gio::SignalSubscriptionId>));
    let (d, s) = (done.clone(), signal.clone());
    let id = bus.signal_subscribe(Some(BUS), Some("org.freedesktop.portal.Request"), Some("Response"), Some(&path), None, gio::DBusSignalFlags::NONE, move |bus, _, _, _, _, v| {
        if let Some(s) = s.borrow_mut().take() {
            bus.signal_unsubscribe(s);
        }
        let Some(done) = d.borrow_mut().take() else { return };
        done(match v.child_value(0).get::<u32>() {
            Some(0) => Ok(VariantDict::new(Some(&v.child_value(1)))),
            Some(1) => Err("raccourci refusé par l'utilisateur".into()),
            _ => Err("le bureau n'a pas accepté le raccourci".into()),
        });
    });
    *signal.borrow_mut() = Some(id);
    let b = bus.clone();
    bus.call(Some(BUS), PATH, SHORTCUTS, method, Some(&args(options)), None, gio::DBusCallFlags::NONE, -1, None::<&gio::Cancellable>, move |r| {
        if let Err(e) = r {
            if let Some(s) = signal.borrow_mut().take() {
                b.signal_unsubscribe(s);
            }
            if let Some(done) = done.borrow_mut().take() {
                done(Err(failed(e)));
            }
        }
    });
}

impl Shortcuts {
    pub(crate) fn register(&self, shortcut: &Shortcut, description: &str, pressed: Rc<dyn Fn()>, ready: Ready) -> PlatformResult<GlobalShortcutToken> {
        let trigger = trigger(shortcut).ok_or("touche inconnue du bureau")?;
        let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).map_err(failed)?;
        let token = self.next.get() + 1;
        self.next.set(token);
        let entry = Rc::new(Registered { bus: bus.clone(), pressed, session: RefCell::default(), signal: RefCell::default() });
        self.active.borrow_mut().insert(token, entry.clone());

        // Hors Flatpak, le portail doit savoir quelle application demande.
        // L'interface est récente : une erreur ici n'empêche rien.
        if let Some(app) = glib::prgname() {
            let args = Variant::tuple_from_iter([app.as_str().to_variant(), VariantDict::new(None).end()]);
            bus.call(Some(BUS), PATH, "org.freedesktop.host.portal.Registry", "Register", Some(&args), None, gio::DBusCallFlags::NONE, -1, None::<&gio::Cancellable>, |_| {});
        }

        let active = self.active.clone();
        let give_up = move |ready: Ready, e: PlatformError| {
            active.borrow_mut().remove(&token);
            ready(Err(e));
        };
        let description = description.to_string();
        let (b, active) = (bus.clone(), self.active.clone());
        request(
            &bus,
            "CreateSession",
            move |o| {
                o.insert("session_handle_token", format!("nativeui{}_s{token}", std::process::id()));
                Variant::tuple_from_iter([o.end()])
            },
            move |r| {
                let session = match r.map(|d| d.lookup_value("session_handle", None).and_then(|v| v.str().map(str::to_string))) {
                    Ok(Some(s)) => s,
                    Ok(None) => return give_up(ready, "le bureau n'a pas ouvert de session".into()),
                    Err(e) => return give_up(ready, e),
                };
                // Rendu entre-temps : fermer la session sans déranger l'utilisateur.
                if !active.borrow().contains_key(&token) {
                    return close(&b, &session);
                }
                *entry.session.borrow_mut() = Some(session.clone());
                let (pressed, s) = (entry.pressed.clone(), session.clone());
                *entry.signal.borrow_mut() = Some(b.signal_subscribe(Some(BUS), Some(SHORTCUTS), Some("Activated"), Some(PATH), None, gio::DBusSignalFlags::NONE, move |_, _, _, _, _, v| {
                    if v.child_value(0).str() == Some(&s) && v.child_value(1).str() == Some(ID) {
                        pressed();
                    }
                }));
                let session = ObjectPath::try_from(session).expect("chemin rendu par le portail");
                request(
                    &b,
                    "BindShortcuts",
                    move |o| {
                        let about = VariantDict::new(None);
                        about.insert("description", &description);
                        about.insert("preferred_trigger", &trigger);
                        let one = Variant::tuple_from_iter([ID.to_variant(), about.end()]);
                        let list = Variant::array_from_iter_with_type(VariantTy::new("(sa{sv})").expect("type D-Bus"), [one]);
                        Variant::tuple_from_iter([session.to_variant(), list, "".to_variant(), o.end()])
                    },
                    move |r| match r {
                        Ok(_) => ready(Ok(())),
                        Err(e) => give_up(ready, e),
                    },
                );
            },
        );
        Ok(GlobalShortcutToken(token))
    }

    pub(crate) fn unregister(&self, token: GlobalShortcutToken) {
        let Some(e) = self.active.borrow_mut().remove(&token.0) else { return };
        let bus = &e.bus;
        if let Some(s) = e.signal.borrow_mut().take() {
            bus.signal_unsubscribe(s);
        }
        let session = e.session.borrow_mut().take();
        if let Some(s) = session {
            close(bus, &s);
        }
    }
}

fn close(bus: &gio::DBusConnection, session: &str) {
    bus.call(Some(BUS), session, "org.freedesktop.portal.Session", "Close", None, None, gio::DBusCallFlags::NONE, -1, None::<&gio::Cancellable>, |_| {});
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<node><interface name="org.freedesktop.portal.GlobalShortcuts">
        <method name="CreateSession"><arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
        <method name="BindShortcuts"><arg type="o" direction="in"/><arg type="a(sa{sv})" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
    </interface></node>"#;
    const SESSION_XML: &str = r#"<node><interface name="org.freedesktop.portal.Session"><method name="Close"/></interface></node>"#;
    const SESSION: &str = "/org/freedesktop/portal/desktop/session/essai/s1";

    #[derive(Default)]
    struct Seen {
        trigger: RefCell<String>,
        closed: Cell<bool>,
        refuse: Cell<bool>,
    }

    /// Portail d'essai, sur sa propre connexion au bus. `None` : un vrai portail
    /// tient déjà le nom.
    fn portal(address: &str, seen: &Rc<Seen>) -> Option<gio::DBusConnection> {
        let flags = gio::DBusConnectionFlags::AUTHENTICATION_CLIENT | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION;
        let bus = gio::DBusConnection::for_address_sync(address, flags, None, None::<&gio::Cancellable>).unwrap();
        let node = gio::DBusNodeInfo::for_xml(XML).unwrap();
        let s = seen.clone();
        bus.register_object(PATH, &node.lookup_interface(SHORTCUTS).unwrap())
            .method_call(move |bus, sender, _, _, method, args, reply| {
                let bind = method == "BindShortcuts";
                let options = VariantDict::new(Some(&args.child_value(args.n_children() - 1)));
                let handle: String = options.lookup("handle_token").unwrap().unwrap();
                let sender = sender.unwrap();
                let path = format!("{PATH}/request/{}/{handle}", sender[1..].replace('.', "_"));
                let results = VariantDict::new(None);
                if bind {
                    assert_eq!(args.child_value(0).str(), Some(SESSION));
                    let about = VariantDict::new(Some(&args.child_value(1).child_value(0).child_value(1)));
                    *s.trigger.borrow_mut() = about.lookup("preferred_trigger").unwrap().unwrap();
                } else {
                    results.insert("session_handle", SESSION);
                }
                let code = u32::from(bind && s.refuse.get());
                // La réponse avant le retour de l'appel : le cas le plus dur.
                let v = Variant::tuple_from_iter([code.to_variant(), results.end()]);
                bus.emit_signal(Some(sender), &path, "org.freedesktop.portal.Request", "Response", Some(&v)).unwrap();
                reply.return_value(Some(&(ObjectPath::try_from(path).unwrap(),).to_variant()));
            })
            .build()
            .unwrap();
        let node = gio::DBusNodeInfo::for_xml(SESSION_XML).unwrap();
        let s = seen.clone();
        bus.register_object(SESSION, &node.lookup_interface("org.freedesktop.portal.Session").unwrap())
            .method_call(move |_, _, _, _, _, _, reply| {
                s.closed.set(true);
                reply.return_value(None);
            })
            .build()
            .unwrap();
        // 4 : ne pas attendre son tour ; réponse 1 : le nom est à nous.
        let name = (BUS, 4u32).to_variant();
        let owned = bus.call_sync(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName", Some(&name), None, gio::DBusCallFlags::NONE, -1, None::<&gio::Cancellable>).unwrap();
        (owned.child_value(0).get::<u32>() == Some(1)).then_some(bus)
    }

    fn until(done: impl Fn() -> bool) {
        let start = std::time::Instant::now();
        while !done() {
            assert!(start.elapsed().as_secs() < 10, "sans réponse du portail");
            if !glib::MainContext::ref_thread_default().iteration(false) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
    }

    /// Dans une boucle à lui : celle du processus sert aux tests des widgets,
    /// qui tournent en même temps sur un autre thread.
    #[test]
    fn a_shortcut_goes_through_the_portal() {
        glib::MainContext::new().with_thread_default(through_the_portal).unwrap();
    }

    fn through_the_portal() {
        // Pas `gio::TestDBus` : il efface `DISPLAY` pour tout le processus.
        let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default();
        let seen = Rc::new(Seen::default());
        let bus = if address.is_empty() { None } else { portal(&address, &seen) };
        let Some(bus) = bus else {
            eprintln!("pas de bus de session à soi : test ignoré (dbus-run-session)");
            return;
        };
        let shortcuts = Shortcuts::default();
        let ask = |ready: Rc<RefCell<Option<PlatformResult<()>>>>, hits: Rc<Cell<u32>>| {
            let s = Shortcut::parse("Primary+Shift+K").unwrap();
            shortcuts.register(&s, "Capturer", Rc::new(move || hits.set(hits.get() + 1)), Box::new(move |r| *ready.borrow_mut() = Some(r))).unwrap()
        };

        let (ready, hits) = (Rc::new(RefCell::new(None)), Rc::new(Cell::new(0)));
        let token = ask(ready.clone(), hits.clone());
        assert!(ready.borrow().is_none(), "jamais pendant l'appel");
        until(|| ready.borrow().is_some());
        assert_eq!(ready.borrow_mut().take(), Some(Ok(())));
        assert_eq!(*seen.trigger.borrow(), "CTRL+SHIFT+k");

        let press = |id: &str| {
            let v = Variant::tuple_from_iter([ObjectPath::try_from(SESSION).unwrap().to_variant(), id.to_variant(), 0u64.to_variant(), VariantDict::new(None).end()]);
            bus.emit_signal(None, PATH, SHORTCUTS, "Activated", Some(&v)).unwrap();
        };
        press("autre");
        press(ID);
        until(|| hits.get() > 0);
        assert_eq!(hits.get(), 1);

        shortcuts.unregister(token);
        until(|| seen.closed.get());
        press(ID);

        seen.refuse.set(true);
        ask(ready.clone(), hits.clone());
        until(|| ready.borrow().is_some());
        assert!(ready.borrow_mut().take().unwrap().is_err());
        assert_eq!(hits.get(), 1, "rien après l'abandon du premier");
        assert!(shortcuts.active.borrow().is_empty());
        drop(bus);
    }
}
