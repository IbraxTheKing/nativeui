//! La documentation dit ce que la suite fait vraiment.

use nativeui_platform::Capability;

const CONFORMITE: &str = include_str!("../../../docs/architecture/conformite.md");
const CAPACITES: &str = include_str!("../../../docs/architecture/capacites.md");

/// Premières cellules « `nom` » du tableau qui suit `title`.
fn first_cells<'a>(doc: &'a str, title: &str) -> Vec<&'a str> {
    let from = doc.find(title).unwrap_or_else(|| panic!("« {title} » introuvable"));
    doc[from..]
        .lines()
        .skip_while(|l| !l.starts_with("| `"))
        .take_while(|l| l.starts_with('|'))
        .filter_map(|l| l.split('`').nth(1))
        .collect()
}

#[test]
fn every_case_is_documented_in_order() {
    assert_eq!(first_cells(CONFORMITE, "## `nativeui-conformance`"), nativeui_conformance::case_names());
}

#[test]
fn every_capability_is_documented_in_order() {
    let names: Vec<String> = Capability::ALL.iter().map(|c| format!("{c:?}")).collect();
    assert_eq!(first_cells(CAPACITES, "## Déclarations actuelles"), names);
}
