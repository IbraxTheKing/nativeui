//! L'aperçu construit les mêmes widgets que `nativeui`, sait dessiner tout le
//! registre sur tous les profils, et répond aux gestes.

use std::collections::BTreeMap;

use nativeui::{Application, View, Widget as _};
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Mutation, Prop, WidgetId, WidgetKind};
use nativeui_tooling::preview::profile::profiles;
use nativeui_tooling::preview::{build_on, Fired, Frame, Input, NoteKind, Op, Options, Profile, Rect, Session};
use nativeui_tooling::registry::Registry;

mod common;
use common::{sample, values};

/// Arbre décrit par ces mutations, sans les identifiants.
fn tree(log: &[Mutation], root: WidgetId) -> String {
    type Widget = (WidgetKind, BTreeMap<String, String>, Vec<WidgetId>);
    let mut nodes: BTreeMap<WidgetId, Widget> = BTreeMap::new();
    for m in log {
        match m {
            Mutation::Create { id, kind } => {
                nodes.insert(*id, (*kind, BTreeMap::new(), Vec::new()));
            }
            Mutation::Set { id, prop } => {
                let text = format!("{prop:?}");
                let name = text.split(['(', ' ']).next().unwrap().to_string();
                if let (Some(n), false) = (nodes.get_mut(id), matches!(prop, Prop::Focus)) {
                    n.1.insert(name, text);
                }
            }
            Mutation::Insert { parent, child, index } => {
                let c = &mut nodes.get_mut(parent).unwrap().2;
                c.insert((*index).min(c.len()), *child);
            }
            _ => {}
        }
    }
    fn dump(nodes: &BTreeMap<WidgetId, Widget>, id: WidgetId, depth: usize, out: &mut String) {
        let (kind, props, children) = &nodes[&id];
        *out += &format!("{}{kind:?} {:?}\n", "  ".repeat(depth), props.values().collect::<Vec<_>>());
        children.iter().for_each(|c| dump(nodes, *c, depth + 1, out));
    }
    let mut out = String::new();
    dump(&nodes, root, 0, &mut out);
    out
}

/// Une vue par composant, attribut et valeur du registre.
fn all_views(r: &Registry) -> Vec<String> {
    let mut out = Vec::new();
    for c in &r.components {
        out.push(sample(r, c, ""));
        for p in r.properties_of(&c.name, None) {
            out.extend(values(p).iter().map(|v| sample(r, c, &format!("{}=\"{v}\"", p.name))));
        }
    }
    out
}

#[test]
fn the_preview_builds_what_the_library_builds() {
    let r = Registry::builtin();
    // L'aperçu lit lui-même la mise en forme des textes riches.
    let apart = ["<Markdown", "<RichText"];
    let views: Vec<String> = all_views(&r).into_iter().filter(|v| !apart.iter().any(|a| v.starts_with(a))).collect();
    let real: Vec<String> = {
        let b = RecordingBackend::new(presets::linux_gtk());
        let _app = Application::with_backend("test", b.clone());
        views
            .iter()
            .map(|v| {
                b.take_log();
                let root = View::parse(v).unwrap().widget_id();
                tree(&b.take_log(), root)
            })
            .collect()
    };
    let mut different = Vec::new();
    for (v, real) in views.iter().zip(real) {
        let b = RecordingBackend::new(presets::linux_gtk());
        let root = build_on(v, &r, b.clone()).unwrap();
        let ours = tree(&b.take_log(), root);
        if ours != real {
            different.push(format!("{v}\naperçu :\n{ours}nativeui :\n{real}"));
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
    assert!(views.len() > 1000, "{}", views.len());
}

fn render(view: &str, options: &Options) -> Frame {
    Session::default().render(view, &[], &Registry::builtin(), options).unwrap()
}

fn on(profile: &str) -> Options {
    Options::new(Profile::find(profile).unwrap())
}

#[test]
fn every_component_is_drawn_on_every_profile() {
    let r = Registry::builtin();
    for p in profiles() {
        for (dark, landscape) in [(false, false), (true, true)] {
            let options = Options { dark, landscape, ..Options::new(p) };
            for c in &r.components {
                let frame = render(&sample(&r, c, ""), &options);
                let depth = frame.scene.ops.iter().fold(0i32, |d, op| match op {
                    Op::Clip(_) => d + 1,
                    Op::Unclip => d - 1,
                    _ => d,
                });
                assert_eq!(depth, 0, "{} sur {}", c.name, p.id);
                assert!(frame.scene.to_svg().ends_with("</svg>\n"));
            }
        }
    }
}

fn texts(f: &Frame) -> Vec<&str> {
    f.scene.ops.iter().filter_map(|o| if let Op::Text { text, .. } = o { Some(text.as_str()) } else { None }).collect()
}

/// Milieu d'un texte affiché.
fn at(f: &Frame, wanted: &str) -> (f64, f64) {
    let found = f.scene.ops.iter().find_map(|o| match o {
        Op::Text { x, y, text, align, font, .. } if text == wanted => Some((x + (0.5 - align) * font.width(text), *y)),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("« {wanted} » absent de {:?}", texts(f)))
}

fn notes(f: &Frame, kind: NoteKind) -> Vec<&str> {
    f.notes.iter().filter(|n| n.kind == kind).map(|n| n.message.as_str()).collect()
}

/// Session, vue et options d'un essai de gestes.
struct Hand {
    s: Session,
    view: String,
    options: Options,
}

impl Hand {
    fn new(view: &str, options: Options) -> (Self, Frame) {
        let mut h = Self { s: Session::default(), view: view.into(), options };
        let f = h.frame();
        (h, f)
    }
    fn frame(&mut self) -> Frame {
        self.s.render(&self.view, &[], &Registry::builtin(), &self.options).unwrap()
    }
    fn click(&mut self, (x, y): (f64, f64)) -> (Vec<Fired>, Frame) {
        let mut fired = self.s.input(&Input::Down(x, y));
        fired.extend(self.s.input(&Input::Up(x, y)));
        (fired, self.frame())
    }
}

fn values_of(fired: &[Fired]) -> Vec<(&str, Option<&str>, Option<&str>)> {
    fired.iter().map(|f| (f.event.as_str(), f.handler.as_deref(), f.value.as_deref())).collect()
}

#[test]
fn buttons_and_choices_answer_to_clicks() {
    let (mut h, f) = Hand::new(
        r#"<VBox spacing="8"><Button on:click="save">Enregistrer</Button><CheckBox on:change="keep">Garder</CheckBox>
           <ComboBox items="Un; Deux; Trois" selected="0" on:change="pick"/><Button enabled="false">Rien</Button></VBox>"#,
        on("linux"),
    );
    assert_eq!(values_of(&h.click(at(&f, "Enregistrer")).0), [("click", Some("save"), None)]);
    assert_eq!(values_of(&h.click(at(&f, "Garder")).0), [("change", Some("keep"), Some("true"))]);
    assert_eq!(values_of(&h.click(at(&f, "Garder")).0), [("change", Some("keep"), Some("false"))]);
    assert_eq!(h.click(at(&f, "Rien")).0, []);

    let (fired, open) = h.click(at(&f, "Un"));
    assert_eq!(fired, []);
    let (fired, closed) = h.click(at(&open, "Trois"));
    assert_eq!(values_of(&fired), [("change", Some("pick"), Some("2"))]);
    assert!(texts(&closed).contains(&"Trois") && !texts(&closed).contains(&"Un"));

    // Un clic à côté ferme la liste sans rien toucher d'autre.
    let (_, open) = h.click(at(&closed, "Trois"));
    let (fired, _) = h.click(at(&open, "Enregistrer"));
    assert_eq!(fired, []);

    // Relâché ailleurs : pas de clic.
    let (x, y) = at(&f, "Enregistrer");
    h.s.input(&Input::Down(x, y));
    assert_eq!(h.s.input(&Input::Up(x + 400.0, y + 300.0)), []);
}

#[test]
fn tabs_and_expanders_show_their_content() {
    let (mut h, f) = Hand::new(
        r#"<VBox><Tabs><Tab title="A"><Label>Page A</Label></Tab><Tab title="B"><Label>Page B</Label></Tab></Tabs>
           <Expander title="Plus"><Label>Détail</Label></Expander></VBox>"#,
        on("windows"),
    );
    assert!(texts(&f).contains(&"Page A") && !texts(&f).contains(&"Page B"));
    let (_, f) = h.click(at(&f, "B"));
    assert!(texts(&f).contains(&"Page B") && !texts(&f).contains(&"Page A"));
    let (fired, f) = h.click(at(&f, "Plus"));
    assert_eq!(values_of(&fired), [("change", None, Some("false"))]);
    assert!(!texts(&f).contains(&"Détail"));
}

#[test]
fn typing_goes_to_the_focused_field_and_to_what_is_bound_to_it() {
    let (mut h, f) = Hand::new(
        r#"<VBox><LineEdit placeholder="Nom" bind:text="name" on:submit="go"/><Label bind:text="name">personne</Label></VBox>"#,
        on("iphone"),
    );
    // Sans champ choisi, rien ne se tape.
    assert_eq!(h.s.input(&Input::Text("x".into())), []);
    h.click(at(&f, "Nom"));
    h.s.input(&Input::Text("Zoéx".into()));
    let fired = h.s.input(&Input::Key("Backspace".into()));
    assert_eq!(values_of(&fired), [("change", None, Some("Zoé"))]);
    let f = h.frame();
    assert_eq!(texts(&f).iter().filter(|t| **t == "Zoé").count(), 2, "{:?}", texts(&f));
    assert_eq!(values_of(&h.s.input(&Input::Key("Enter".into()))), [("submit", Some("go"), Some("Zoé"))]);
}

#[test]
fn sliders_and_splitters_follow_the_pointer() {
    let (mut h, f) = Hand::new(r#"<VBox><Slider min="0" max="10" step="0.1" value="0"/><Label>Bas</Label></VBox>"#, on("macos"));
    let track = f.scene.ops.iter().find_map(|o| match o {
        Op::Rect { rect, .. } if rect.h == 4.0 => Some(*rect),
        _ => None,
    });
    let Rect { x, y, w, .. } = track.unwrap();
    h.s.input(&Input::Down(x, y));
    let fired = h.s.input(&Input::Move(x + w * 0.301, y));
    assert_eq!(values_of(&fired), [("change", None, Some("3"))]);
    // Au-delà du bout, la valeur reste dans les bornes.
    assert_eq!(values_of(&h.s.input(&Input::Move(x + w * 4.0, y))), [("change", None, Some("10"))]);

    let (mut h, f) = Hand::new(r#"<HSplitter position="200"><Label>Gauche</Label><Label>Droite</Label></HSplitter>"#, on("linux"));
    let before = at(&f, "Droite").0;
    h.s.input(&Input::Down(208.0, 300.0));
    h.s.input(&Input::Move(308.0, 300.0));
    assert!((at(&h.frame(), "Droite").0 - before - 100.0).abs() < 1.0);
}

#[test]
fn long_content_scrolls_within_its_bounds() {
    let rows: String = (0..60).map(|i| format!("<Label>ligne {i}</Label>")).collect();
    let (mut h, f) = Hand::new(&format!("<Window title=\"T\"><ScrollArea><VBox>{rows}</VBox></ScrollArea></Window>"), on("android-small"));
    let top = at(&f, "ligne 0").1;
    h.s.input(&Input::Scroll(100.0, 300.0, 50.0));
    assert_eq!(at(&h.frame(), "ligne 0").1, top - 50.0);
    h.s.input(&Input::Scroll(100.0, 300.0, 1e9));
    let bottom = at(&h.frame(), "ligne 59").1;
    assert!(bottom > 600.0 && bottom < 640.0, "{bottom}");
    assert_eq!(notes(&f, NoteKind::Layout), [""; 0]);
}

#[test]
fn the_code_wins_over_past_gestures() {
    let (mut h, f) = Hand::new(r#"<VBox><CheckBox>Un</CheckBox><LineEdit text="a"/></VBox>"#, on("linux"));
    h.click(at(&f, "Un"));
    h.click(at(&f, "a"));
    h.s.input(&Input::Text("b".into()));
    // Une retouche ailleurs garde les gestes…
    h.view = r#"<VBox spacing="4"><CheckBox>Un</CheckBox><LineEdit text="a"/></VBox>"#.into();
    let f = h.frame();
    assert!(texts(&f).contains(&"ab"));
    assert!(f.scene.ops.iter().any(|o| matches!(o, Op::Icon { .. })));
    // … une nouvelle valeur les remplace, un élément remplacé aussi.
    h.view = r#"<VBox><Switch/><LineEdit text="c"/></VBox>"#.into();
    assert!(texts(&h.frame()).contains(&"c"));
    h.view = r#"<VBox><CheckBox>Un</CheckBox><LineEdit text="a"/></VBox>"#.into();
    assert!(texts(&h.frame()).contains(&"a"));
}

#[test]
fn styles_follow_the_platform_and_the_scheme() {
    let styles = ["Label { color: #112233; } @platform ios { Label { color: #445566; } } @scheme dark { Label { color: #778899; } }".to_string()];
    let color = |o: Options| {
        let f = Session::default().render("<Label>x</Label>", &styles, &Registry::builtin(), &o).unwrap();
        f.scene.ops.iter().find_map(|o| if let Op::Text { text, color, .. } = o { (text == "x").then(|| color.to_hex()) } else { None }).unwrap()
    };
    assert_eq!(color(on("linux")), "#112233");
    assert_eq!(color(on("ipad")), "#445566");
    assert_eq!(color(Options { dark: true, ..on("windows") }), "#778899");

    // Une feuille fausse est signalée, les autres s'appliquent.
    let two = ["Label { color: ; }".to_string(), styles[0].clone()];
    let f = Session::default().render("<Label>x</Label>", &two, &Registry::builtin(), &on("linux")).unwrap();
    assert!(notes(&f, NoteKind::Preview).iter().any(|n| n.starts_with("un style n'est pas appliqué")));
}

#[test]
fn what_the_preview_cannot_show_is_said() {
    let view = r#"<Window title="T"><VBox><Canvas id="c"/><Card material="sidebar"/><Button compact="true" tooltip="t">OK</Button></VBox></Window>"#;
    let has = |f: &Frame, kind, text: &str| assert!(notes(f, kind).iter().any(|n| n.contains(text)), "{text} : {:?}", f.notes);
    let phone = render(view, &on("android-phone"));
    has(&phone, NoteKind::Preview, "contenu fourni par le code");
    has(&phone, NoteKind::Preview, "Roboto");
    has(&phone, NoteKind::Platform, "opaque sous Android");
    has(&phone, NoteKind::Platform, "bulle d'aide");
    has(&phone, NoteKind::Layout, "au doigt");
    let desktop = render(view, &on("macos"));
    assert_eq!(notes(&desktop, NoteKind::Platform), [""; 0]);
    assert_eq!(notes(&desktop, NoteKind::Layout), [""; 0]);
    assert_eq!(desktop.to_json()["fidelity"], "simulated");

    let rows = "<Button>Bouton</Button>".repeat(40);
    has(&render(&format!("<VBox>{rows}</VBox>"), &on("iphone-se")), NoteKind::Layout, "ScrollArea");
}

#[test]
fn sizes_follow_the_window_or_the_device() {
    let view = r#"<Window title="T" width="480" height="320"/>"#;
    let size = |o: Options| {
        let s = render(view, &o).scene;
        (s.width, s.height)
    };
    assert_eq!(size(on("windows")), (480.0, 320.0));
    assert_eq!(size(Options { size: Some((700.0, 1e9)), ..on("linux") }), (700.0, 4000.0));
    assert_eq!(size(Options { landscape: true, ..on("iphone") }), (874.0, 402.0));
}

#[test]
fn a_broken_view_is_refused_and_leaves_no_trace() {
    let mut s = Session::default();
    let r = Registry::builtin();
    assert!(s.render("<VBox>\n<Label></VBox>", &[], &r, &on("linux")).unwrap_err().starts_with("ligne 2"));
    // Inconnu, mal rempli ou démesuré : signalé ailleurs, dessiné quand même.
    for odd in ["<Lable/>", "<Grid><Label row=\"2000000000\">a</Label></Grid>", "<Label margin=\"a\">b</Label>", "<Slider min=\"5\" max=\"1\"/>", "<Icon icon=\"info\" size=\"-3\"/>", "<Tabs/>", "<ComboBox/>", "<Segmented/>"] {
        s.render(odd, &[], &r, &on("linux")).unwrap_or_else(|e| panic!("{odd} : {e}"));
    }
    assert!(nativeui_core::Context::try_current().is_none());
}
