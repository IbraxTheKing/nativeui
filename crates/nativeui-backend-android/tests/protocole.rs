//! Le langage parlé avec la bibliothèque Java.

use nativeui_backend_android::protocol::*;
use nativeui_platform::*;

#[test]
fn mutations() {
    let e = encode(&Mutation::Create {
        id: WidgetId(3),
        kind: WidgetKind::Box(Orientation::Horizontal),
    });
    assert_eq!(e.json, r#"["create",3,"Box",true]"#);
    let e = encode(&Mutation::Set {
        id: WidgetId(3),
        prop: Prop::Text("a \"b\"\n日".into()),
    });
    let v: serde_json::Value = serde_json::from_str(&e.json).unwrap();
    assert_eq!(v, serde_json::json!(["set", 3, "Text", "a \"b\"\n日"]));
    assert!(e.blob.is_none());
}

#[test]
fn couleurs_aller_retour() {
    let c = Color::rgba(10, 200, 30, 128);
    assert_eq!(argb(color(c)), c);
    assert!(
        color(Color::rgba(0, 0, 0, 255)) < 0,
        "Java lit un entier signé"
    );
}

#[test]
fn evenements() {
    assert!(
        matches!(decode_event(r#"["TextChanged",7,"été"]"#), Some(UiEvent::TextChanged(WidgetId(7), t)) if t == "été")
    );
    assert!(matches!(
        decode_event(r#"["SelectionChanged",7,null]"#),
        Some(UiEvent::SelectionChanged(WidgetId(7), None))
    ));
    // Le curseur Java compte des caractères, celui de NativeUI des octets.
    match decode_event(r#"["TextPreedit",7,"にほん",2]"#) {
        Some(UiEvent::TextPreedit(_, p)) => assert_eq!(p.cursor, 6),
        e => panic!("{e:?}"),
    }
}

/// Une bibliothèque Java d'une autre version ne fait pas planter Rust.
#[test]
fn messages_inconnus() {
    for m in [
        "",
        "{}",
        "[]",
        r#"["Clicked"]"#,
        r#"["Inconnu",1]"#,
        r#"["Touch",1,2]"#,
        r#"["Clicked","x"]"#,
    ] {
        assert!(decode_event(m).is_none(), "{m}");
    }
}
