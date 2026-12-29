//! Signalement des demandes non prises en charge.
//!
//! Quand un backend reçoit une demande qu'il ne sait pas honorer et qui ne
//! peut pas renvoyer d'erreur (une [`Mutation`](crate::Mutation) par
//! exemple), il appelle [`report_unsupported`] au lieu de l'ignorer :
//!
//! - le premier signalement de chaque demande est écrit sur `stderr` ;
//! - tous restent consultables par [`unsupported_reports`] (tests, page
//!   « À propos » d'une application, outils de diagnostic) ;
//! - avec la variable d'environnement `NATIVEUI_STRICT=1`, le signalement
//!   provoque une panique : utile en CI et pendant le développement d'un
//!   backend.

use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock};

use crate::{Capability, Platform, Prop, Unsupported, WidgetKind};

fn reports() -> &'static Mutex<Vec<Unsupported>> {
    static R: OnceLock<Mutex<Vec<Unsupported>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Vec::new()))
}

fn seen() -> &'static Mutex<BTreeSet<String>> {
    static S: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(BTreeSet::new()))
}

/// `true` si `NATIVEUI_STRICT` vaut `1` ou `true`.
pub fn strict_mode() -> bool {
    static STRICT: OnceLock<bool> = OnceLock::new();
    *STRICT.get_or_init(|| {
        matches!(
            std::env::var("NATIVEUI_STRICT").as_deref(),
            Ok("1") | Ok("true")
        )
    })
}

/// Signale une demande non prise en charge (une seule fois par demande).
pub fn report_unsupported(u: Unsupported) {
    if strict_mode() {
        panic!("NativeUI (NATIVEUI_STRICT) : {u}");
    }
    let key = format!("{:?}/{:?}/{}", u.platform, u.capability, u.what);
    let first = seen().lock().map(|mut s| s.insert(key)).unwrap_or(false);
    if first {
        eprintln!("NativeUI : {u}");
        if let Ok(mut r) = reports().lock() {
            r.push(u);
        }
    }
}

/// Propriété qu'un backend ne sait pas appliquer à ce type de widget.
pub fn report_unsupported_prop(platform: Platform, kind: WidgetKind, prop: &Prop) {
    report_unsupported(Unsupported {
        capability: None,
        what: format!("Prop::{} sur {kind:?}", prop_name(prop)).into(),
        platform,
        reason: "propriété non appliquée par ce backend".into(),
    });
}

/// Variante ajoutée à un type extensible (`DrawOp`, `MenuEntry`…) que le
/// backend ne connaît pas encore.
pub fn report_unhandled(platform: Platform, value: &dyn std::fmt::Debug) {
    let text = format!("{value:?}");
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    report_unsupported(Unsupported {
        capability: None,
        what: text[..end].to_string().into(),
        platform,
        reason: "variante inconnue de ce backend".into(),
    });
}

/// Fonctionnalité répertoriée qu'un backend ne fournit pas.
pub fn report_unsupported_capability(
    platform: Platform,
    capability: Capability,
    what: &'static str,
) {
    report_unsupported(Unsupported::new(platform, capability, what));
}

/// Signalements reçus depuis le démarrage (sans doublon).
pub fn unsupported_reports() -> Vec<Unsupported> {
    reports().lock().map(|r| r.clone()).unwrap_or_default()
}

/// Nom de la variante d'une propriété (« Text », « Badge »…).
pub fn prop_name(prop: &Prop) -> String {
    let dbg = format!("{prop:?}");
    let end = dbg
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(dbg.len());
    dbg[..end].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prop_names() {
        assert_eq!(prop_name(&Prop::Text("x".into())), "Text");
        assert_eq!(prop_name(&Prop::Focus), "Focus");
    }

    #[test]
    fn reports_are_deduplicated() {
        let u = Unsupported::new(Platform::Headless, Capability::Trash, "test::dedup");
        report_unsupported(u.clone());
        report_unsupported(u.clone());
        assert_eq!(unsupported_reports().iter().filter(|r| **r == u).count(), 1);
    }
}
