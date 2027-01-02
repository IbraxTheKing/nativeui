//! L'en-tête, la bibliothèque et le nom sous lequel on la charge disent la même
//! chose. (Que l'en-tête soit à jour : `tools/entete_c.py --verifier`, en CI.)

use std::collections::BTreeSet;

const HEADER: &str = include_str!("../include/nativeui.h");

fn constant(name: &str) -> &str {
    HEADER.lines().find_map(|l| l.strip_prefix("#define ")?.strip_prefix(name)?.strip_prefix(' ')).unwrap_or_else(|| panic!("{name} absent"))
}

#[test]
fn versions() {
    let major = nativeui_c::NUI_ABI_VERSION_MAJOR;
    assert_eq!(constant("NUI_ABI_VERSION_MAJOR"), major.to_string());
    assert_eq!(constant("NUI_ABI_VERSION_MINOR"), nativeui_c::NUI_ABI_VERSION_MINOR.to_string());
    assert!(include_str!("../build.rs").contains(&format!("const ABI: u32 = {major};")), "le nom de la bibliothèque suit la version majeure");
}

/// Le lancement d'une application mobile s'écrit en C ou en C++ : les autres langages passent par
/// `NativeUiActivity` (docs/ffi/mobile.md). Le reste sert à la macro `NUI_MAIN` elle-même.
const LAUNCH: [&str; 5] = ["nui_launch", "nui_android_start", "nui_main_needs_a_semicolon", "NUI_ENTRY", "NUI_ANDROID"];

/// Ce que l'en-tête déclare et que chaque liaison doit offrir.
fn header() -> BTreeSet<String> {
    words(HEADER).into_iter().filter(|w| !LAUNCH.contains(&w.as_str())).collect()
}

fn words(s: &str) -> BTreeSet<String> {
    s.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .flat_map(|l| l.split(|c: char| !c.is_alphanumeric() && c != '_'))
        .filter(|w| w.starts_with("nui_") || w.starts_with("NUI_"))
        .map(String::from)
        .collect()
}

/// Reçus par des rappels qui n'ont pas à les distinguer, ou rendus par `Error::code`.
const UNNAMED: [&str; 5] = ["NUI_EVENT_POSTED", "NUI_EVENT_RESPONSE", "NUI_EVENT_FILES_CHOSEN", "NUI_EVENT_CLIPBOARD_TEXT", "NUI_WIDGET"];

/// Chaque fonction, événement et valeur de l'en-tête C est utilisée par la
/// liaison C++ : une nouveauté ne s'y oublie pas.
#[test]
fn cpp_covers_everything() {
    let cpp = include_str!("../../../bindings/cpp/include/nativeui.hpp");
    let known = |w: &String| UNNAMED.contains(&w.as_str()) || w.starts_with("NUI_ERROR_");
    let missing: Vec<_> = header().difference(&words(cpp)).filter(|w| !known(w)).cloned().collect();
    assert!(missing.is_empty(), "absents de nativeui.hpp : {missing:?}");
}

/// Même chose en Python, où `tools/liaisons.py` écrit déjà les énumérations.
#[test]
fn python_covers_everything() {
    let sources = concat!(env!("CARGO_MANIFEST_DIR"), "/../../bindings/python/src/nativeui");
    let mut python = String::new();
    for f in ["_native.py", "_objects.py", "_application.py", "testing.py", "aio.py"] {
        python += &std::fs::read_to_string(format!("{sources}/{f}")).unwrap();
    }
    let events = |w: &String| w.starts_with("NUI_EVENT_") && !UNNAMED.contains(&w.as_str());
    let used: BTreeSet<String> = words(&python.replace("_abi.EVENT_", "NUI_EVENT_"));
    let missing: Vec<_> = header().into_iter().filter(|w| (w.starts_with("nui_") || events(w)) && !used.contains(w)).collect();
    assert!(missing.is_empty(), "absents de la liaison Python : {missing:?}");
}

/// Même chose en Java, où `Abi.java` est écrit par `tools/liaisons.py`.
#[test]
fn java_covers_everything() {
    let mut java = String::new();
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../bindings/jvm/java/src/main/java/ax/ibr/nativeui")).unwrap() {
        let f = f.unwrap().path();
        if !f.ends_with("Abi.java") {
            java += &std::fs::read_to_string(f).unwrap();
        }
    }
    let camel = |name: &str| -> String {
        let mut words = name.split('_');
        let first = words.next().unwrap().to_string();
        words.fold(first, |r, w| r + &w[..1].to_uppercase() + &w[1..])
    };
    // L'erreur et les chaînes à libérer s'arrêtent dans `nativeui-jni`.
    let inside = ["nui_last_error", "nui_last_error_message", "nui_string_free"];
    let missing: Vec<_> = header()
        .into_iter()
        .filter(|w| match w.strip_prefix("nui_") {
            Some(name) => !inside.contains(&w.as_str()) && ![format!("Abi.{}(", camel(name)), format!("Abi::{}", camel(name))].iter().any(|c| java.contains(c)),
            None => w.starts_with("NUI_EVENT_") && !UNNAMED.contains(&w.as_str()) && !java.contains(&format!("Abi.{}", &w[4..])),
        })
        .collect();
    assert!(missing.is_empty(), "absents de la liaison Java : {missing:?}");
}

/// Même chose en C#, où `Abi.g.cs` est écrit par `tools/liaisons.py`.
#[test]
fn csharp_covers_everything() {
    let mut csharp = String::new();
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../bindings/csharp/NativeUI")).unwrap() {
        let f = f.unwrap().path();
        if f.extension().is_some_and(|e| e == "cs") && !f.ends_with("Abi.g.cs") {
            csharp += &std::fs::read_to_string(f).unwrap();
        }
    }
    let pascal = |name: &str| name.split('_').map(|w| w[..1].to_uppercase() + &w[1..].to_lowercase()).collect::<String>();
    let missing: Vec<_> = header()
        .into_iter()
        .filter(|w| match w.strip_prefix("nui_") {
            // Appelée par son nom C, ou par la méthode générée.
            Some(name) => !csharp.contains(w.as_str()) && !csharp.contains(&format!("Abi.{}(", pascal(name))),
            None => w.starts_with("NUI_EVENT_") && !UNNAMED.contains(&w.as_str()) && !csharp.contains(&format!("Abi.{},", pascal(&w[4..]))),
        })
        .collect();
    assert!(missing.is_empty(), "absents de la liaison C# : {missing:?}");
}

/// Même chose en Swift, qui lit l'en-tête lui-même ; `tools/liaisons.py` écrit les énumérations.
#[test]
fn swift_covers_everything() {
    let mut swift = String::new();
    for module in ["NativeUI", "NativeUITesting"] {
        for f in std::fs::read_dir(format!("{}/../../bindings/swift/NativeUI/Sources/{module}", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            swift += &std::fs::read_to_string(f.unwrap().path()).unwrap();
        }
    }
    let used = words(&swift);
    let events = |w: &String| w.starts_with("NUI_EVENT_") && !UNNAMED.contains(&w.as_str());
    let missing: Vec<_> = header().into_iter().filter(|w| (w.starts_with("nui_") || events(w)) && !used.contains(w)).collect();
    assert!(missing.is_empty(), "absents de la liaison Swift : {missing:?}");
}

/// Chaque réglage que Java n'écrit qu'en `setX(…)` est une propriété en Kotlin. Ceux qui se
/// relisent en sont déjà une.
#[test]
fn kotlin_covers_every_setter() {
    let jvm = concat!(env!("CARGO_MANIFEST_DIR"), "/../../bindings/jvm");
    let kotlin = std::fs::read_to_string(format!("{jvm}/kotlin/src/main/kotlin/Properties.kt")).unwrap();
    let mut missing = Vec::new();
    for f in std::fs::read_dir(format!("{jvm}/java/src/main/java/ax/ibr/nativeui")).unwrap() {
        let f = f.unwrap().path();
        let class = f.file_stem().unwrap().to_str().unwrap().to_string();
        let java = std::fs::read_to_string(&f).unwrap();
        for line in java.lines() {
            let Some((name, rest)) = line.trim().strip_prefix("public void set").and_then(|l| l.split_once('(')) else { continue };
            if name.is_empty() {
                continue;
            }
            let one = rest.split(')').next().is_some_and(|p| !p.contains(','));
            let read = java.contains(&format!(" get{name}()")) || java.contains(&format!(" is{name}()"));
            let property = format!("public var {class}.{}{}:", name[..1].to_lowercase(), &name[1..]);
            // `setOnError` reçoit une fonction, comme les `on…`.
            if one && !read && name != "OnError" && !kotlin.contains(&property) {
                missing.push(property);
            }
        }
    }
    assert!(missing.is_empty(), "absentes de Properties.kt : {missing:?}");
}

/// Chaque fonction exportée par les sources est déclarée, et inversement.
#[test]
fn functions() {
    let mut exported = BTreeSet::new();
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let source = std::fs::read_to_string(f.unwrap().path()).unwrap();
        for (i, _) in source.match_indices("extern \"C\" fn nui_") {
            let name = &source[i + 14..];
            exported.insert(name[..name.find('(').unwrap()].to_string());
        }
    }
    let declared: BTreeSet<String> = HEADER
        .lines()
        .filter(|l| !l.trim_start().starts_with("//") && !l.starts_with(" *") && !l.starts_with('#') && !l.starts_with(' '))
        .filter_map(|l| Some(l[l.find("nui_")?..].split('(').next()?.to_string()))
        .collect();
    assert!(exported.len() > 200);
    assert_eq!(exported, declared);
}
