use std::cell::RefCell;
use std::rc::Rc;

use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::{Margins, Mutation, Prop, TextStyle, Tone, UiEvent, WidgetKind};

use super::*;
use crate::Application;

fn app() -> (Application, Rc<RecordingBackend>) {
    let b = RecordingBackend::new(presets::linux_gtk());
    (Application::with_backend("test", b.clone()), b)
}

fn props(log: &[Mutation], id: WidgetId) -> Vec<Prop> {
    log.iter()
        .filter_map(|m| match m {
            Mutation::Set { id: i, prop } if *i == id => Some(prop.clone()),
            _ => None,
        })
        .collect()
}

const VIEW: &str = r#"<?xml version="1.0"?>
<!-- Barre d'état -->
<VBox id="root" spacing="0">
  <HBox id="status" class="status-bar">
    <Icon icon="branch" size="14"/>
    <Label id="branch">main</Label>
    <Button id="run" icon="play" action="run.choose_target" tooltip="Fichier lancé par F5"/>
    <Spacer/>
    <Label id="position" text="Ln 1, Col 1" tone="dim"/>
  </HBox>
  <Splitter id="split" orientation="vertical" keep="end" position="200">
    <Slot id="editors" class="fill"/>
    <Tabs id="panel">
      <Tab title="Sortie"><Label id="out" class="mono">Prêt &amp; en attente</Label></Tab>
      <Tab title="Terminal"><Slot id="terminal"/></Tab>
    </Tabs>
  </Splitter>
  <Segmented id="switcher" selected="1"><Item>Problèmes</Item><Item>Sortie</Item></Segmented>
</VBox>
"#;

#[test]
fn builds_native_widgets_from_markup() {
    let (_app, b) = app();
    let v = View::parse(VIEW).unwrap();
    let branch: Label = v.get("branch");
    assert_eq!(branch.text(), "main");
    let out: Label = v.get("out");
    assert_eq!(out.text(), "Prêt & en attente");
    let split: Splitter = v.get("split");
    assert_eq!(ctx().children(split.widget_id()).len(), 2);
    let tabs: TabWidget = v.get("panel");
    assert_eq!(tabs.count(), 2);
    assert_eq!(tabs.tab(0).unwrap().title, "Sortie");
    let status: HBoxLayout = v.get("status");
    assert_eq!(ctx().children(status.widget_id()).len(), 5);
    assert_eq!(ctx().kind(ctx().children(status.widget_id())[3]), Some(WidgetKind::Spacer));
    let seg: SegmentedControl = v.get("switcher");
    assert_eq!(seg.current_index(), Some(1));
    assert_eq!(seg.current_text().as_deref(), Some("Sortie"));
    // Les attributs de style passent par le style en ligne.
    let pos: Label = v.get("position");
    let log = b.take_log();
    let _ = log;
    assert!(ctx().style_classes(status.widget_id()).contains(&"status-bar".to_string()));
    assert_eq!(ctx().style_name(pos.widget_id()).as_deref(), Some("position"));
    assert!(v.try_get::<PushButton>("branch").is_none());
}

#[test]
fn style_sheet_applies_to_view_and_can_be_reloaded() {
    let (_app, b) = app();
    set_style("app", ".status-bar > Label { text-style: caption; } #position { tone: accent; } .status-bar { margin: 0 8; }").unwrap();
    let v = View::parse(VIEW).unwrap();
    let pos: Label = v.get("position");
    let branch: Label = v.get("branch");
    let status: HBoxLayout = v.get("status");
    let log = b.take_log();
    let p = props(&log, branch.widget_id());
    assert!(p.contains(&Prop::TextStyle(TextStyle::Caption)), "{p:?}");
    // Le style en ligne (attribut tone="dim") passe après la feuille.
    let pp = props(&log, pos.widget_id());
    assert_eq!(pp.iter().rfind(|p| matches!(p, Prop::Tone(_))), Some(&Prop::Tone(Tone::Dim)));
    assert!(props(&log, status.widget_id()).contains(&Prop::Margins(Margins::symmetric(0, 8))));
    // Rechargement : la marge change, le reste ne bouge pas.
    set_style("app", ".status-bar > Label { text-style: caption; } .status-bar { margin: 2 8; }").unwrap();
    let log = b.take_log();
    assert_eq!(props(&log, status.widget_id()), vec![Prop::Margins(Margins::symmetric(2, 8))]);
    assert!(props(&log, branch.widget_id()).is_empty());
}

#[test]
fn slots_are_filled_from_rust() {
    let (_app, _b) = app();
    let v = View::parse(VIEW).unwrap();
    let split: Splitter = v.get("split");
    let editors = Label::new("éditeurs");
    v.fill("editors", &editors);
    assert_eq!(ctx().children(split.widget_id())[0], editors.widget_id());
    assert_eq!(ctx().style_name(editors.widget_id()).as_deref(), Some("editors"));
    assert!(ctx().style_classes(editors.widget_id()).contains(&"fill".to_string()));
    // Emplacement dans un onglet.
    let tabs: TabWidget = v.get("panel");
    let term = VBoxLayout::new();
    v.fill("terminal", &term);
    assert_eq!(tabs.index_of(&term), Some(1));
    assert_eq!(tabs.tab(1).unwrap().title, "Terminal");
    // Remplir à nouveau remplace.
    let other = Label::new("autre");
    v.fill("editors", &other);
    assert_eq!(ctx().children(split.widget_id())[0], other.widget_id());
    assert_eq!(ctx().parent(editors.widget_id()), None);
}

#[test]
fn button_actions_are_reported() {
    let (_app, b) = app();
    let v = View::parse(VIEW).unwrap();
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = got.clone();
    v.action_triggered().connect(move |a| g.borrow_mut().push(a.clone()));
    let run: PushButton = v.get("run");
    b.fire(UiEvent::Clicked(run.widget_id()));
    assert_eq!(*got.borrow(), vec!["run.choose_target".to_string()]);
}

#[test]
fn reload_updates_attributes_in_place() {
    let (_app, _b) = app();
    let mut v = View::parse(VIEW).unwrap();
    let branch: Label = v.get("branch");
    let changed = VIEW.replace(">main<", ">develop<").replace("class=\"status-bar\"", "class=\"status-bar dense\"");
    v.reload(&changed).unwrap();
    assert_eq!(branch.text(), "develop");
    let status: HBoxLayout = v.get("status");
    assert!(ctx().style_classes(status.widget_id()).contains(&"dense".to_string()));
    // Une structure différente demande un redémarrage.
    let e = v.reload(&VIEW.replace("<Spacer/>", "")).unwrap_err();
    assert!(e.message.contains("structure"));
}

#[test]
fn errors_point_to_the_source() {
    let (_app, _b) = app();
    let e = View::parse("<VBox>\n  <Lable/>\n</VBox>").err().unwrap();
    assert_eq!((e.line, e.col), (2, 3));
    assert!(e.message.contains("Lable"));
    let e = View::parse("<VBox>\n  <Label colour=\"red\"/>\n</VBox>").err().unwrap();
    assert!(e.message.contains("colour"), "{}", e.message);
    let e = View::parse("<VBox><Label></VBox>").err().unwrap();
    assert!(e.message.contains("</VBox>"));
    let e = View::parse("<HBox><Label id=\"a\"/><Label id=\"a\"/></HBox>").err().unwrap();
    assert!(e.message.contains("double"));
    let e = View::parse("<Splitter><Label/></Splitter>").err().unwrap();
    assert!(e.message.contains("deux"));
    assert!(View::parse("<Icon icon=\"pas-une-icone\"/>").is_err());
}

const FORM: &str = r#"<Window id="main" title="Profil" width="420" height="300" design:platform="windows">
  <VBox>
    <Label bind:text="user.name" design:note="exemple">Camille</Label>
    <LineEdit id="name" bind:text="user.name" on:change="renamed" on:submit="save"/>
    <CheckBox id="news" text="Lettre" bind:checked="user.news" on:change="news"/>
    <Slider id="age" bind:value="user.age"/>
    <Button id="ok" on:click="save" bind:enabled="user.news">Enregistrer</Button>
  </VBox>
</Window>"#;

#[test]
fn declared_events_carry_their_value() {
    let (_app, b) = app();
    let v = View::parse(FORM).unwrap();
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = got.clone();
    v.on("save", move |e| g.borrow_mut().push((e.element.clone(), e.event, e.value.clone())));
    let g = got.clone();
    v.on("news", move |e| g.borrow_mut().push((e.element.clone(), e.event, e.value.clone())));
    let (ok, name, news): (PushButton, LineEdit, CheckBox) = (v.get("ok"), v.get("name"), v.get("news"));
    b.fire(UiEvent::Clicked(ok.widget_id()));
    b.fire(UiEvent::TextChanged(name.widget_id(), "Zoé".into()));
    b.fire(UiEvent::Activated(name.widget_id()));
    b.fire(UiEvent::Toggled(news.widget_id(), true));
    assert_eq!(
        *got.borrow(),
        vec![
            ("ok".to_string(), "click", EventValue::None),
            ("name".to_string(), "submit", EventValue::Text("Zoé".into())),
            ("news".to_string(), "change", EventValue::Bool(true)),
        ]
    );
}

#[test]
fn bindings_go_both_ways_and_survive_a_reload() {
    let (_app, b) = app();
    let mut v = View::parse(FORM).unwrap();
    let paths: Vec<_> = v.bindings().iter().map(|b| format!("{}.{}", b.path, b.attribute)).collect();
    assert_eq!(paths, ["user.name.text", "user.name.text", "user.news.checked", "user.age.value", "user.news.enabled"]);
    let (name, age) = (Property::new("Ada".to_string()), Property::new(36.0));
    v.bind("user.name", &name).unwrap();
    v.bind("user.age", &age).unwrap();
    let (edit, slider): (LineEdit, Slider) = (v.get("name"), v.get("age"));
    assert_eq!((edit.text(), slider.value()), ("Ada".to_string(), 36.0));
    b.take_log();
    b.fire(UiEvent::TextChanged(edit.widget_id(), "Grace".into()));
    assert_eq!(name.get(), "Grace");
    // Rien n'est renvoyé au champ où l'utilisateur écrit.
    assert!(!props(&b.take_log(), edit.widget_id()).iter().any(|p| matches!(p, Prop::Text(_))));
    // L'exemple écrit dans la vue ne remplace pas la donnée.
    v.reload(&FORM.replace("Camille", "Dominique")).unwrap();
    let texts: Vec<_> = b.take_log().into_iter().filter_map(|m| match m {
        Mutation::Set { prop: Prop::Text(t), .. } => Some(t),
        _ => None,
    }).collect();
    assert_eq!(texts.iter().rfind(|t| *t == "Dominique" || *t == "Grace").unwrap(), "Grace");
    assert!(v.reload(&FORM.replace("user.age", "user.size")).is_err());
}

#[test]
fn wrong_bindings_are_refused() {
    let (_app, _b) = app();
    let v = View::parse(FORM).unwrap();
    assert_eq!(v.bind("user.nom", &Property::new(true)), Err(BindError::UnknownPath("user.nom".into())));
    let e = v.bind("user.age", &Property::new(true)).unwrap_err();
    assert!(e.to_string().contains("Number"), "{e}");
    for bad in ["<Label on:click=\"a\"/>", "<Label bind:checked=\"a\"/>", "<Button on:click=\"\"/>", "<Label x:y=\"a\"/>"] {
        assert!(View::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn window_root_creates_its_window_once() {
    let (_app, b) = app();
    let v = View::parse(FORM.replace("title=\"Profil\"", "title=\"Profil\" bind:title=\"title\"").as_str()).unwrap();
    let title = Property::new("Profil de Zoé".to_string());
    v.bind("title", &title).unwrap();
    let w = v.create_window().unwrap();
    assert_eq!(v.create_window().unwrap().widget_id(), w.widget_id());
    let p = props(&b.take_log(), w.widget_id());
    assert!(p.contains(&Prop::DefaultSize { width: 420, height: 300 }));
    assert_eq!(p.iter().rfind(|p| matches!(p, Prop::Title(_))), Some(&Prop::Title("Profil de Zoé".into())));
    assert_eq!(ctx().parent(v.widget_id()), Some(w.widget_id()));
    assert!(View::parse("<VBox/>").unwrap().create_window().is_none());
    assert!(View::parse("<VBox><Window/></VBox>").is_err());
    assert!(View::parse("<Window/>").is_err());
}

#[test]
fn modules_add_their_elements() {
    let (_app, _b) = app();
    register_element("Rating", &["max"], |el| {
        let max: usize = el.attr("max").unwrap_or("5").parse().map_err(|_| "max : nombre attendu")?;
        Ok(Label::new(&"*".repeat(max)))
    });
    let src = "<VBox><Rating id=\"r\" max=\"3\" class=\"big\" tone=\"accent\"/></VBox>";
    let mut v = View::parse(src).unwrap();
    assert_eq!(v.custom::<Label>("r").unwrap().text(), "***");
    assert!(v.custom::<PushButton>("r").is_none());
    assert!(v.reload(&src.replace("big", "small")).is_ok());
    assert!(v.reload(&src.replace("\"3\"", "\"4\"")).is_err());
    assert!(View::parse("<Rating max=\"x\"/>").err().unwrap().message.contains("max"));
    assert!(View::parse("<Rating min=\"1\"/>").is_err());
    assert!(elements().iter().any(|e| e.name == "Rating" && e.custom));
}
