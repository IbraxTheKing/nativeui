//! Orbit — logiciel fictif de supervision réseau construit avec NativeUI.
//!
//! La fenêtre est décrite **une seule fois** ; chaque backend applique les
//! conventions de son OS :
//! * pages + barre latérale (`add_page`) → NavigationView (Windows),
//!   NSSplitViewController (macOS), AdwOverlaySplitView (GNOME) ;
//! * bouton de bascule de la barre latérale placé là où l'OS l'attend ;
//! * actions et recherche dans la barre d'outils native ;
//! * cartes en verre seulement là où le système en propose.
//!
//! ```sh
//! cargo run -p nativeui --example orbit
//! NATIVEUI_SCREENSHOT=orbit.png ORBIT_PAGE=devices ORBIT_SIDEBAR=hidden \
//!     cargo run -p nativeui --example orbit
//! ```

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nativeui::prelude::*;

// ── Modèle ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Debug)]
enum Status {
    Online,
    Degraded,
    Offline,
}

impl Status {
    fn badge(self) -> (String, Tone) {
        match self {
            Status::Online => ("En ligne".into(), Tone::Success),
            Status::Degraded => ("Dégradé".into(), Tone::Warning),
            Status::Offline => ("Hors ligne".into(), Tone::Error),
        }
    }
    fn tone(self) -> Tone {
        match self {
            Status::Online => Tone::Accent,
            Status::Degraded => Tone::Warning,
            Status::Offline => Tone::Error,
        }
    }
}

/// Les champs dynamiques sont des `Property` : chaque vue liée se met à
/// jour seule, y compris quand plusieurs pages affichent le même modèle.
#[derive(Clone)]
struct Device {
    name: String,
    address: String,
    icon: StandardIcon,
    status: Property<Status>,
    latency_ms: Property<f64>,
    monitored: Property<bool>,
}

impl Device {
    fn new(name: &str, address: &str, icon: StandardIcon, latency: f64) -> Self {
        Self {
            name: name.into(),
            address: address.into(),
            icon,
            status: Property::new(Status::Online),
            latency_ms: Property::new(latency),
            monitored: Property::new(true),
        }
    }

    fn matches(&self, q: &str) -> bool {
        q.is_empty()
            || self.name.to_lowercase().contains(q)
            || self.address.to_lowercase().contains(q)
    }
}

#[derive(Clone)]
struct Event {
    icon: StandardIcon,
    tone: Tone,
    title: String,
    detail: String,
    time: String,
}

struct Rng(Cell<u64>);
impl Rng {
    fn next(&self) -> f64 {
        let mut x = self.0.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0.set(x);
        (x % 10_000) as f64 / 10_000.0
    }
}

fn clock() -> String {
    let s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        + 3600;
    format!("{:02}:{:02}:{:02}", (s / 3600) % 24, (s / 60) % 60, s % 60)
}

// ── Composants ──────────────────────────────────────────────────────────

fn dim(text: &str, style: TextStyle) -> Label {
    let l = Label::styled(text, style);
    l.set_tone(Tone::Dim);
    l
}

fn stat_card(
    icon: StandardIcon,
    title: &str,
    value: &Property<f64>,
    range: (f64, f64),
    fmt: impl Fn(&f64) -> String + 'static,
    caption: &str,
) -> Card {
    let card = Card::new();
    card.set_padding(18);
    let col = VBoxLayout::with_spacing(10);

    let head = HBoxLayout::with_spacing(8);
    let ic = Icon::sized(icon, 16);
    ic.set_tone(Tone::Accent);
    head.add_widget(&ic);
    head.add_widget(&dim(title, TextStyle::Body));
    col.add_widget(&head);

    let v = Label::styled("", TextStyle::Numeric);
    v.bind(value, fmt);
    col.add_widget(&v);

    let bar = ProgressBar::new();
    bar.set_range(range.0, range.1);
    bar.bind_value(value);
    let hi = range.0 + (range.1 - range.0) * 0.8;
    let mid = range.0 + (range.1 - range.0) * 0.6;
    bar.bind_tone(value, move |v| {
        if v >= hi {
            Tone::Error
        } else if v >= mid {
            Tone::Warning
        } else {
            Tone::Accent
        }
    });
    col.add_widget(&bar);
    col.add_widget(&dim(caption, TextStyle::Caption));

    card.set_layout(&col);
    card.set_hexpand(true);
    card
}

fn device_row(d: &Device, show_badge: &Property<bool>) -> VBoxLayout {
    let wrap = VBoxLayout::new();
    let row = HBoxLayout::with_spacing(14);
    row.set_contents_margins(4, 10, 4, 10);

    let ic = Icon::sized(d.icon, 22);
    ic.bind_tone(&d.status, |s| s.tone());
    row.add_widget(&ic);

    let names = VBoxLayout::with_spacing(2);
    names.add_widget(&Label::styled(&d.name, TextStyle::Heading));
    names.add_widget(&dim(&d.address, TextStyle::Caption));
    names.set_valign(Align::Center);
    row.add_widget(&names);
    row.add_stretch();

    let latency = dim("", TextStyle::Body);
    latency.set_valign(Align::Center);
    let shown = d.latency_ms.zip(&d.status, |ms, st| match st {
        Status::Offline => "—".to_string(),
        _ => format!("{ms:.0} ms"),
    });
    latency.bind_text(&shown);
    row.add_widget(&latency);

    let badge = Badge::new("", Tone::Neutral);
    badge.bind(&d.status, |s| s.badge());
    badge.set_minimum_size(86, -1);
    // En fenêtre étroite, l'icône colorée suffit à donner l'état.
    badge.bind_visible(show_badge);
    row.add_widget(&badge);

    let sw = Switch::new(true);
    sw.bind_checked(&d.monitored);
    sw.set_tool_tip("Surveillance active");
    row.add_widget(&sw);

    wrap.add_widget(&row);
    wrap.add_widget(&Separator::new());
    wrap
}

fn event_row(e: &Event) -> HBoxLayout {
    let row = HBoxLayout::with_spacing(12);
    row.set_contents_margins(0, 6, 0, 6);
    let ic = Icon::sized(e.icon, 16);
    ic.set_tone(e.tone);
    ic.set_valign(Align::Start);
    row.add_widget(&ic);
    let col = VBoxLayout::with_spacing(2);
    col.add_widget(&Label::styled(&e.title, TextStyle::Heading));
    let d = dim(&e.detail, TextStyle::Caption);
    d.set_word_wrap(true);
    col.add_widget(&d);
    col.set_hexpand(true);
    row.add_widget(&col);
    let t = dim(&e.time, TextStyle::Caption);
    t.set_valign(Align::Start);
    row.add_widget(&t);
    row
}

/// Liste d'équipements filtrée par la recherche de la fenêtre.
fn devices_card(
    devices: &ListModel<Device>,
    query: &Property<String>,
    online: &Property<usize>,
    show_badges: &Property<bool>,
) -> Card {
    let card = Card::new();
    card.set_padding_margins(Margins::new(16, 20, 8, 20));
    card.set_hexpand(true);
    let col = VBoxLayout::with_spacing(6);
    let head = HBoxLayout::with_spacing(10);
    head.add_widget(&Label::styled("Équipements", TextStyle::Heading));
    let count = Badge::new("", Tone::Accent);
    count.bind(online, |n| (format!("{n} en ligne"), Tone::Accent));
    head.add_widget(&count);
    head.add_stretch();
    head.add_widget(&dim("Surveillance", TextStyle::Caption));
    col.add_widget(&head);

    let show = show_badges.clone();
    let list = ListView::new(devices, move |d: &Device| device_row(d, &show));
    list.set_spacing(0);
    {
        let list = list.clone();
        let apply = move |q: &String| {
            let q = q.to_lowercase();
            list.set_filter(Some(move |d: &Device| d.matches(&q)));
        };
        apply(&query.get());
        query.changed().connect(apply);
    }
    col.add_widget(&list);
    card.set_layout(&col);
    card
}

fn page(content: &impl Widget) -> ScrollArea {
    let s = ScrollArea::new();
    s.set_widget(content);
    s.set_hexpand(true);
    s.set_vexpand(true);
    s
}

fn empty_state(icon: StandardIcon, title: &str, text: &str) -> VBoxLayout {
    let v = VBoxLayout::with_spacing(12);
    v.set_alignment(Align::Center, Align::Center);
    v.set_vexpand(true);
    let i = Icon::sized(icon, 72);
    i.set_tone(Tone::Dim);
    i.set_halign(Align::Center);
    v.add_widget(&i);
    let t = Label::styled(title, TextStyle::Title);
    t.set_halign(Align::Center);
    v.add_widget(&t);
    let d = dim(text, TextStyle::Body);
    d.set_halign(Align::Center);
    v.add_widget(&d);
    v
}

fn settings_row(title: &str, subtitle: &str, on: bool) -> VBoxLayout {
    let wrap = VBoxLayout::new();
    let row = HBoxLayout::with_spacing(12);
    row.set_contents_margins(4, 10, 4, 10);
    let col = VBoxLayout::with_spacing(2);
    col.add_widget(&Label::new(title));
    col.add_widget(&dim(subtitle, TextStyle::Caption));
    col.set_hexpand(true);
    row.add_widget(&col);
    row.add_widget(&Switch::new(on));
    wrap.add_widget(&row);
    wrap.add_widget(&Separator::new());
    wrap
}

// ── Application ─────────────────────────────────────────────────────────

fn main() {
    let app = Application::new("fr.exemple.orbit");
    app.set_color_scheme(ColorScheme::Dark);
    app.set_accent_color(Some(Color::hex("#3584e4")));
    let caps = app.capabilities();
    eprintln!(
        "[orbit] {} — repli barre latérale : {:?}",
        caps.toolkit, caps.sidebar_collapse
    );

    let window = MainWindow::new();
    window.set_window_title("Orbit");
    window.resize(1280, 800);
    window.set_minimum_window_size(420, 480);
    eprintln!(
        "[orbit] Material::Surface → {:?}",
        window.set_material(Material::Surface)
    );

    // ── Données ──
    let rng = Rc::new(Rng(Cell::new(0x9E37_79B9_7F4A_7C15)));
    let devices = ListModel::from_vec(vec![
        Device::new(
            "srv-core-01",
            "10.0.0.10 · Proxmox VE",
            StandardIcon::Server,
            2.0,
        ),
        Device::new(
            "srv-backup",
            "10.0.0.12 · TrueNAS",
            StandardIcon::Storage,
            3.0,
        ),
        Device::new("fw-edge", "10.0.0.1 · pfSense", StandardIcon::Shield, 1.0),
        Device::new(
            "sw-etage-2",
            "10.0.2.2 · Cisco C9200",
            StandardIcon::Network,
            1.0,
        ),
        Device::new("ap-cdi", "10.0.3.21 · UniFi U6", StandardIcon::Wifi, 6.0),
        Device::new(
            "poste-accueil",
            "10.0.5.40 · Windows 11",
            StandardIcon::Computer,
            4.0,
        ),
    ]);
    let events: ListModel<Event> = ListModel::new();
    let alerts: ListModel<Event> = ListModel::new();
    let cpu = Property::new(38.0);
    let mem = Property::new(41.5);
    let wan = Property::new(420.0);
    let alert_count = Property::new(0.0);
    let online = Property::new(0usize);
    let ticks = Property::new(0u64);
    let query = Property::new(String::new());
    let show_badges = Property::new(true);

    window.bind_subtitle(&ticks.map(|n| format!("En direct · {n} mesures")));

    // ── Page « Vue d'ensemble » ──
    let overview = VBoxLayout::with_spacing(18);
    overview.set_contents_margins(24, 20, 24, 24);
    let stats = GridLayout::new();
    stats.set_spacing(16);
    stats.set_homogeneous(true);
    let stat_cards = [
        stat_card(
            StandardIcon::Performance,
            "Processeur",
            &cpu,
            (0.0, 100.0),
            |v| format!("{v:.0} %"),
            "6 hôtes · 48 cœurs",
        ),
        stat_card(
            StandardIcon::Memory,
            "Mémoire",
            &mem,
            (0.0, 64.0),
            |v| format!("{v:.1} Go"),
            "sur 64 Go",
        ),
        stat_card(
            StandardIcon::Network,
            "Débit WAN",
            &wan,
            (0.0, 1000.0),
            |v| format!("{v:.0} Mb/s"),
            "Fibre 1 Gb/s",
        ),
        stat_card(
            StandardIcon::Warning,
            "Alertes",
            &alert_count,
            (0.0, 6.0),
            |v| format!("{v:.0}"),
            "dernières 24 h",
        ),
    ];
    for (i, c) in stat_cards.iter().enumerate() {
        stats.add_widget(c, 0, i as i32);
    }
    overview.add_widget(&stats);

    let row = GridLayout::new();
    row.set_spacing(16);
    let dev_card = devices_card(&devices, &query, &online, &show_badges);
    row.add_widget(&dev_card, 0, 0);
    let act = Card::new();
    act.set_fixed_width(330);
    act.set_padding_margins(Margins::new(16, 18, 16, 18));
    let act_col = VBoxLayout::with_spacing(8);
    act_col.add_widget(&Label::styled("Activité récente", TextStyle::Heading));
    let feed = ListView::new(&events, event_row);
    feed.set_spacing(2);
    act_col.add_widget(&feed);
    act.set_layout(&act_col);
    row.add_widget(&act, 0, 1);
    overview.add_widget(&row);

    // ── Mise en page adaptative (largeur de la fenêtre, barre latérale comprise) ──
    // Les points de rupture s'appliquent en cascade, comme des media queries.
    let place_stats = {
        let (stats, cards) = (stats.clone(), stat_cards.clone());
        move |columns: i32| {
            for (i, c) in cards.iter().enumerate() {
                stats.set_cell(c, i as i32 / columns, i as i32 % columns, 1, 1);
            }
        }
    };
    let (row2, act2, p) = (row.clone(), act.clone(), place_stats.clone());
    window.add_breakpoint(1120, move |narrow| {
        // Cartes de mesure sur deux colonnes, activité sous les équipements.
        p(if narrow { 2 } else { 4 });
        if narrow {
            row2.set_cell(&act2, 1, 0, 1, 1);
            act2.set_fixed_width(-1);
        } else {
            row2.set_cell(&act2, 0, 1, 1, 1);
            act2.set_fixed_width(330);
        }
    });
    let b = show_badges.clone();
    window.add_breakpoint(700, move |narrow| {
        // Une colonne ; l'icône colorée suffit alors à donner l'état.
        place_stats(if narrow { 1 } else { 2 });
        b.set(!narrow);
    });

    // ── Page « Équipements » (même modèle, autre vue) ──
    let dev_page = VBoxLayout::with_spacing(16);
    dev_page.set_contents_margins(24, 20, 24, 24);
    dev_page.add_widget(&devices_card(&devices, &query, &online, &show_badges));

    // ── Page « Alertes » ──
    let alert_page = VBoxLayout::with_spacing(16);
    alert_page.set_contents_margins(24, 20, 24, 24);
    let alert_card = Card::new();
    let alert_list = ListView::new(&alerts, event_row);
    alert_card.set_layout(&alert_list);
    alert_page.add_widget(&alert_card);

    // ── Pied : Paramètres ──
    let settings = VBoxLayout::with_spacing(16);
    settings.set_contents_margins(24, 20, 24, 24);
    let sc = Card::new();
    let sl = VBoxLayout::new();
    sl.add_widget(&settings_row(
        "Notifications",
        "Prévenir lors d'un incident",
        true,
    ));
    sl.add_widget(&settings_row("Sondes ICMP", "Toutes les 5 secondes", true));
    sl.add_widget(&settings_row(
        "Rapport hebdomadaire",
        "Envoyé le lundi à 8 h",
        false,
    ));
    sc.set_layout(&sl);
    settings.add_widget(&sc);

    window.add_page(
        NavItem::new("overview", "Vue d'ensemble", StandardIcon::Dashboard),
        &page(&overview),
    );
    window.add_page(
        NavItem::new("devices", "Équipements", StandardIcon::Server),
        &page(&dev_page),
    );
    window.add_page(
        NavItem::new("alerts", "Alertes", StandardIcon::Bell),
        &page(&alert_page),
    );
    window.add_page(
        NavItem::new("topology", "Topologie", StandardIcon::Network),
        &empty_state(
            StandardIcon::Network,
            "Topologie indisponible",
            "La découverte LLDP est en cours…",
        ),
    );
    window.add_footer_page(
        NavItem::new("settings", "Paramètres", StandardIcon::Settings),
        &page(&settings),
    );

    // ── Barre d'outils native ──
    let add = Action::new("add", "Ajouter un équipement").with_icon(StandardIcon::Add);
    let refresh = Action::new("refresh", "Actualiser")
        .with_icon(StandardIcon::Refresh)
        .secondary();
    window.add_action(&add);
    window.add_action(&refresh);
    window.enable_search("Rechercher un équipement…");
    {
        let q = query.clone();
        window.search_changed().connect(move |t| q.set(t.clone()));
    }
    {
        let devices = devices.clone();
        let n = Cell::new(1);
        add.triggered().connect(move |_| {
            let i = n.get();
            n.set(i + 1);
            devices.push(Device::new(
                &format!("nouveau-{i:02}"),
                &format!("10.0.9.{} · découverte", 10 + i),
                StandardIcon::Computer,
                5.0,
            ));
        });
    }

    // ── Thread de mesure → UI ──
    let (tx, rx) = channel::<f64>();
    {
        let (wan, ticks) = (wan.clone(), ticks.clone());
        rx.attach(move |mbps| {
            wan.set(mbps);
            ticks.update(|t| *t += 1);
        });
    }
    std::thread::spawn(move || {
        let (mut x, mut seed) = (420.0_f64, 7_u64);
        loop {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            x = (x + (((seed >> 33) % 1000) as f64 / 1000.0 - 0.45) * 120.0).clamp(80.0, 940.0);
            if tx.send(x).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(400));
        }
    });

    // ── Simulation ──
    let push_event = {
        let (events, alerts) = (events.clone(), alerts.clone());
        move |icon, tone: Tone, title: &str, detail: String| {
            let e = Event {
                icon,
                tone,
                title: title.into(),
                detail,
                time: clock(),
            };
            if matches!(tone, Tone::Warning | Tone::Error) {
                alerts.insert(0, e.clone());
            }
            events.insert(0, e);
            events.truncate(6);
        }
    };
    push_event(
        StandardIcon::Success,
        Tone::Success,
        "Sauvegarde terminée",
        "srv-backup · 1,8 To vérifiés".into(),
    );
    push_event(
        StandardIcon::Shield,
        Tone::Accent,
        "Règle pare-feu appliquée",
        "fw-edge · VLAN 30 isolé".into(),
    );

    let refresh_counts = {
        let (devices, online, alert_count, w) = (
            devices.clone(),
            online.clone(),
            alert_count.clone(),
            window.clone(),
        );
        move || {
            let all = devices.to_vec();
            let bad = all
                .iter()
                .filter(|d| d.status.get() != Status::Online)
                .count();
            online.set(all.len() - bad);
            alert_count.set(bad as f64);
            let badge = (bad > 0).then(|| bad.to_string());
            w.set_page_badge("alerts", badge.as_deref());
        }
    };
    refresh_counts();
    {
        let (devices, rc) = (devices.clone(), refresh_counts.clone());
        refresh.triggered().connect(move |_| {
            for d in devices.to_vec() {
                d.status.set(Status::Online);
            }
            rc();
        });
    }

    let timer = Timer::with_interval(700);
    {
        let (rng, devices) = (rng.clone(), devices.clone());
        let step = Cell::new(0u32);
        timer.timeout().connect(move |_| {
            let s = step.get();
            step.set(s + 1);
            cpu.update(|v| *v = (*v + (rng.next() - 0.48) * 9.0).clamp(12.0, 92.0));
            mem.update(|v| *v = (*v + (rng.next() - 0.5) * 1.6).clamp(28.0, 58.0));
            for d in devices.to_vec() {
                if d.status.get() != Status::Degraded {
                    let base = if d.icon == StandardIcon::Wifi {
                        6.0
                    } else {
                        2.0
                    };
                    d.latency_ms.set((base + rng.next() * 6.0).round());
                }
            }
            match s {
                2 => {
                    if let Some(d) = devices.get(4) {
                        d.status.set(Status::Degraded);
                        d.latency_ms.set(86.0);
                        push_event(
                            StandardIcon::Warning,
                            Tone::Warning,
                            "Latence élevée",
                            format!("{} · 86 ms (seuil 50 ms)", d.name),
                        );
                    }
                }
                4 => {
                    if let Some(d) = devices.get(5) {
                        d.status.set(Status::Offline);
                        push_event(
                            StandardIcon::Error,
                            Tone::Error,
                            "Équipement injoignable",
                            format!("{} · 3 sondes ICMP perdues", d.name),
                        );
                    }
                }
                6 => push_event(
                    StandardIcon::Info,
                    Tone::Accent,
                    "Mise à jour disponible",
                    "sw-etage-2 · IOS-XE 17.12.4".into(),
                ),
                _ => {}
            }
            refresh_counts();
        });
    }
    timer.start();

    // ── Mode démo / capture ──
    if let Ok(p) = std::env::var("ORBIT_PAGE") {
        window.set_current_page(&p);
    }
    if std::env::var("ORBIT_SIDEBAR").as_deref() == Ok("hidden") {
        window.set_sidebar_visible(false);
    }
    if let Ok(path) = std::env::var("NATIVEUI_SCREENSHOT") {
        let delay = std::env::var("NATIVEUI_SCREENSHOT_DELAY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(5000);
        let (w, a) = (window.clone(), app.clone());
        Timer::single_shot(delay, move || {
            match w.grab(&path) {
                Ok(()) => eprintln!("[orbit] capture → {path}"),
                Err(e) => eprintln!("[orbit] capture impossible : {e}"),
            }
            a.quit();
        });
    }

    window.show();
    app.exec();
}
