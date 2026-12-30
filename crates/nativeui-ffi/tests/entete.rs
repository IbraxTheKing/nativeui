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
