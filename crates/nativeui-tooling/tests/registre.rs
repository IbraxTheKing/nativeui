//! Le registre et la vérification disent la même chose que `nativeui` : ce
//! qu'ils annoncent se construit, ce qu'ils refusent est refusé.

use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;

use nativeui::markup::elements;
use nativeui::{Application, View};
use nativeui_core::testing::{presets, RecordingBackend};
use nativeui_platform::Mutation;
use nativeui_tooling::check::{check_view, Severity};
use nativeui_tooling::document::Document;
use nativeui_tooling::registry::{Component, Property, Registry, ValueType};

fn app() -> (Application, Rc<RecordingBackend>) {
    let b = RecordingBackend::new(presets::linux_gtk());
    (Application::with_backend("test", b.clone()), b)
}

fn values(p: &Property) -> Vec<String> {
    let v: &[&str] = match &p.value {
        ValueType::Enum(all) => return all.clone(),
        ValueType::Bool => &["true", "false"],
        ValueType::Integer | ValueType::Number => &["1"],
        ValueType::Icon => &["play"],
        ValueType::Color => &["#336699", "accent", "none"],
        ValueType::Text => &["abc"],
        ValueType::Other(t) => match t.as_str() {
            "sides" => &["1", "1 2", "1 2 3 4"],
            "pair" => &["0.5 0.5"],
            "length" => &["100", "none"],
            "align" => &["center", "start end"],
            "border" => &["none", "1 #336699"],
            "font" => &["monospace"],
            "style" => &["margin: 4"],
            "list" => &["a;b"],
            _ => &["abc"],
        },
    };
    v.iter().map(|s| s.to_string()).collect()
}

/// Le composant de la palette, avec un attribut, dans un parent qui l'accepte.
fn sample(r: &Registry, c: &Component, attribute: &str) -> String {
    let mut body = c.template.clone();
    if !attribute.is_empty() {
        let name = attribute.split('=').next().unwrap();
        // Remplace l'attribut du modèle, sans toucher à ses enfants.
        if let Some(a) = Document::parse(&body).root.unwrap().attribute(name) {
            body.replace_range(a.span.clone(), "");
        }
        body.insert_str(1 + c.name.len(), &format!(" {attribute}"));
    }
    match c.parents.first() {
        None => body,
        Some(p) => {
            let parent = &r.get(p).unwrap().name;
            format!("<{parent}>{body}</{parent}>")
        }
    }
}

#[test]
fn the_registry_lists_what_views_accept() {
    let (_app, _) = app();
    let r = Registry::builtin();
    let known: BTreeSet<_> = r.components.iter().map(|c| c.name.clone()).collect();
    assert_eq!(known, elements().into_iter().map(|e| e.name).collect());
    for e in elements() {
        let c = r.get(&e.name).unwrap();
        let sorted = |i: &mut dyn Iterator<Item = String>| i.collect::<BTreeSet<_>>();
        assert_eq!(sorted(&mut c.properties.iter().map(|p| p.name.clone())), sorted(&mut e.attributes.iter().cloned()), "{}", e.name);
        assert_eq!(sorted(&mut c.events.iter().map(|x| x.name.clone())), sorted(&mut e.events.iter().map(|x| x.to_string())), "{}", e.name);
        let bindable = r.properties_of(&e.name, None).into_iter().filter(|p| p.bindable).map(|p| p.name.clone());
        assert_eq!(bindable.collect::<BTreeSet<_>>(), sorted(&mut e.bindings.iter().map(|b| b.0.to_string())), "{}", e.name);
    }
}

#[test]
fn everything_in_the_palette_can_be_built() {
    let (_app, _) = app();
    let r = Registry::builtin();
    let mut tried = 0;
    for c in &r.components {
        let mut sources = vec![sample(&r, c, "")];
        for p in r.properties_of(&c.name, None) {
            sources.extend(values(p).iter().map(|v| sample(&r, c, &format!("{}=\"{v}\"", p.name))));
            if p.bindable {
                sources.push(sample(&r, c, &format!("bind:{}=\"data\"", p.name)));
            }
        }
        sources.extend(c.events.iter().map(|e| sample(&r, c, &format!("on:{}=\"run\"", e.name))));
        for src in sources {
            let found = check_view(&Document::parse(&src), &r);
            assert!(found.iter().all(|d| d.severity == Severity::Warning), "{src} : {found:?}");
            if let Err(e) = View::parse(&src) {
                panic!("{e} : {src}");
            }
            tried += 1;
        }
    }
    assert!(tried > 1000, "{tried}");
}

/// Un mot-clé de style que le moteur ne connaît pas ne règle rien.
#[test]
fn every_style_value_has_an_effect() {
    let (_app, b) = app();
    let r = Registry::builtin();
    let count = |src: &str| {
        b.take_log();
        View::parse(src).unwrap();
        b.take_log().iter().filter(|m| matches!(m, Mutation::Set { .. })).count()
    };
    for p in &r.style {
        let on = p.applies_to.first().and_then(|n| r.get(n)).unwrap_or(r.get("Label").unwrap());
        let without = count(&sample(&r, on, ""));
        for v in values(p) {
            let src = sample(&r, on, &format!("{}=\"{v}\"", p.name));
            assert!(count(&src) > without, "sans effet : {src}");
        }
    }
}

#[test]
fn both_readers_refuse_the_same_views() {
    let (_app, _) = app();
    let r = Registry::builtin();
    for bad in [
        "",
        "<VBox>",
        "<VBox/><VBox/>",
        "<VBox><Label></VBox>",
        "<Label text=a/>",
        "<Label text=\"a\" text=\"b\"/>",
        "<Label text=\"&x;\"/>",
        "<Label>&</Label>",
        "<Lable/>",
        "<Label colour=\"red\"/>",
        "<Label row=\"1\"/>",
        "<Icon icon=\"x\"/>",
        "<Switch checked=\"1\"/>",
        "<Slider min=\"a\"/>",
        "<Splitter orientation=\"x\"><VBox/><VBox/></Splitter>",
        "<Splitter keep=\"x\"><VBox/><VBox/></Splitter>",
        "<Splitter><VBox/></Splitter>",
        "<Card><VBox/><VBox/></Card>",
        "<Label><VBox/></Label>",
        "<Tabs><VBox/></Tabs>",
        "<Tabs><Tab/></Tabs>",
        "<ComboBox><Label/></ComboBox>",
        "<Tab><VBox/></Tab>",
        "<Slot/>",
        "<Window/>",
        "<Window title=\"a\" margin=\"4\"><VBox/></Window>",
        "<VBox><Window><VBox/></Window></VBox>",
        "<VBox><Label id=\"a\"/><Label id=\"a\"/></VBox>",
        "<Label on:click=\"a\"/>",
        "<Label bind:value=\"a\"/>",
        "<Label x:y=\"a\"/>",
        "<Label style=\"colour: red\"/>",
    ] {
        assert!(View::parse(bad).is_err(), "NativeUI accepte {bad}");
        assert!(check_view(&Document::parse(bad), &r).iter().any(|d| d.severity == Severity::Error), "les outils acceptent {bad}");
    }
}

/// Le fichier de composants donné en exemple dans la documentation.
#[test]
fn the_documented_module_is_valid() {
    let doc = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/architecture/outils.md")).unwrap().replace("\r\n", "\n");
    let json = doc.split("```json\n").nth(1).unwrap().split("```").next().unwrap();
    assert_eq!(Registry::builtin().add_module("m", json), Ok(1));
}

/// Le projet créé se compile avec cette version de NativeUI.
#[test]
#[ignore = "compile un projet entier ; lancé à part en CI"]
fn a_new_project_compiles() {
    use nativeui_tooling::project::{create, Dependency, Project};
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("nativeui-modele-{}", std::process::id())).join("mon-appli");
    let _ = std::fs::remove_dir_all(&dir);
    create(&dir, &Dependency::Path(here.join("../nativeui").canonicalize().unwrap())).unwrap();
    let status = std::process::Command::new(env!("CARGO"))
        .args(["check", "--quiet"])
        .env("CARGO_TARGET_DIR", here.join("../../target/modele"))
        .env("RUSTFLAGS", "-D warnings")
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success());
    let p = Project::open(&dir).unwrap().unwrap();
    assert_eq!((p.applications[0].binaries.len(), p.applications[0].views.len()), (1, 1));
    assert!(p.nativeui.is_some() && p.warning.is_none(), "{:?}", p.warning);
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}
