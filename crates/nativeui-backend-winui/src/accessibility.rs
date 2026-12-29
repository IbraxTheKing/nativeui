//! Accessibilité sous WinUI 3 : `AutomationProperties` et pairs
//! d'automatisation, exposés à UI Automation (fiche d'évolution, § 6).

use nativeui_platform::{AccessibleRole, Platform, Politeness, Prop, WidgetKind};
use windows_core::Result;

use crate::bindings::*;

/// `true` pour les propriétés traitées ici.
pub(crate) fn handles(prop: &Prop) -> bool {
    matches!(
        prop,
        Prop::AccessibleName(_)
            | Prop::AccessibleDescription(_)
            | Prop::AccessibleRole(_)
            | Prop::AccessibleLabelledBy(_)
            | Prop::AccessibleHidden(_)
            | Prop::AccessibleState(_)
    )
}

/// Applique une propriété d'accessibilité à `el`. `label` : élément désigné
/// par `AccessibleLabelledBy`.
pub(crate) fn apply(
    kind: WidgetKind,
    el: &UIElement,
    prop: &Prop,
    label: Option<&UIElement>,
) -> Result<()> {
    match prop {
        Prop::AccessibleName(name) => AutomationProperties::SetName(el, name)?,
        Prop::AccessibleDescription(d) => AutomationProperties::SetHelpText(el, d)?,
        Prop::AccessibleRole(role) => {
            // Le type de contrôle UIA vient du pair d'automatisation de la
            // classe : sans pair personnalisé, on en donne le nom localisé
            // et, pour un titre, son niveau.
            if *role == AccessibleRole::Presentation {
                AutomationProperties::SetAccessibilityView(el, AccessibilityView::Raw)?;
            } else {
                AutomationProperties::SetLocalizedControlType(el, role.name())?;
            }
            let level = match role {
                AccessibleRole::Heading(l) => AutomationHeadingLevel((*l).clamp(1, 9) as i32),
                _ => AutomationHeadingLevel::None,
            };
            AutomationProperties::SetHeadingLevel(el, level)?;
        }
        Prop::AccessibleLabelledBy(_) => AutomationProperties::SetLabeledBy(el, label)?,
        Prop::AccessibleHidden(h) => AutomationProperties::SetAccessibilityView(
            el,
            if *h {
                AccessibilityView::Raw
            } else {
                AccessibilityView::Content
            },
        )?,
        Prop::AccessibleState(s) => {
            // Les états viennent des pairs natifs (ToggleButton, Expander…) ;
            // seul « obligatoire » se règle sans pair personnalisé.
            AutomationProperties::SetIsRequiredForForm(el, s.required)?;
            if s.checked.is_some()
                || s.expanded.is_some()
                || s.selected.is_some()
                || s.busy
                || s.invalid
            {
                nativeui_platform::report_unsupported_prop(Platform::Windows, kind, prop);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Annonce par `AutomationPeer.RaiseNotificationEvent` (Narrateur).
pub(crate) fn announce(el: &UIElement, text: &str, politeness: Politeness) -> Result<()> {
    let peer = match FrameworkElementAutomationPeer::FromElement(el) {
        Ok(p) => p,
        Err(_) => FrameworkElementAutomationPeer::CreatePeerForElement(el)?,
    };
    let processing = match politeness {
        Politeness::Polite => AutomationNotificationProcessing::MostRecent,
        Politeness::Assertive => AutomationNotificationProcessing::ImportantMostRecent,
    };
    peer.RaiseNotificationEvent(
        AutomationNotificationKind::Other,
        processing,
        text,
        "nativeui.announce",
    )
}
