//! Accessibilité sous WinUI 3 : `AutomationProperties` et pairs
//! d'automatisation, exposés à UI Automation (fiche d'évolution, § 6).

use nativeui_platform::{AccessibleInfo, AccessibleRole, AccessibleState, Politeness, Prop};
use windows_core::Result;

use crate::bindings::*;

/// `true` pour les propriétés traitées ici.
pub(crate) fn handles(prop: &Prop) -> bool {
    matches!(
        prop,
        Prop::AccessibleName(_) | Prop::AccessibleDescription(_) | Prop::AccessibleRole(_) | Prop::AccessibleLabelledBy(_) | Prop::AccessibleHidden(_) | Prop::AccessibleState(_)
    )
}

/// Applique une propriété d'accessibilité à `el`. `label` : élément désigné
/// par `AccessibleLabelledBy`.
pub(crate) fn apply(el: &UIElement, prop: &Prop, label: Option<&UIElement>, french: bool) -> Result<()> {
    match prop {
        Prop::AccessibleName(name) => AutomationProperties::SetName(el, name)?,
        Prop::AccessibleDescription(d) => AutomationProperties::SetHelpText(el, d)?,
        Prop::AccessibleRole(role) => {
            if *role == AccessibleRole::Presentation {
                AutomationProperties::SetAccessibilityView(el, AccessibilityView::Raw)?;
            } else {
                AutomationProperties::SetAutomationControlType(el, control_type(*role))?;
                // UI Automation n'a pas de type pour un interrupteur.
                if *role == AccessibleRole::Switch {
                    AutomationProperties::SetLocalizedControlType(el, role.name())?;
                }
            }
            let level = match role {
                AccessibleRole::Heading(l) => AutomationHeadingLevel((*l).clamp(1, 9) as i32),
                _ => AutomationHeadingLevel::None,
            };
            AutomationProperties::SetHeadingLevel(el, level)?;
        }
        Prop::AccessibleLabelledBy(_) => AutomationProperties::SetLabeledBy(el, label)?,
        Prop::AccessibleHidden(h) => AutomationProperties::SetAccessibilityView(el, if *h { AccessibilityView::Raw } else { AccessibilityView::Content })?,
        Prop::AccessibleState(s) => {
            AutomationProperties::SetIsRequiredForForm(el, s.required)?;
            AutomationProperties::SetIsDataValidForForm(el, !s.invalid)?;
            // Un contrôle natif dit lui-même s'il est coché ou déplié ; pour une
            // vue dessinée, l'état se lit après le nom.
            let rest = AccessibleState { required: false, invalid: false, ..*s };
            AutomationProperties::SetItemStatus(el, &rest.text(french))?;
        }
        _ => {}
    }
    Ok(())
}

/// Ce que lit le Narrateur, demandé au pair d'automatisation.
pub(crate) fn info(el: &UIElement) -> Result<AccessibleInfo> {
    let peer = peer(el)?;
    let mut info = AccessibleInfo::default();
    info.role = control_type_name(peer.GetAutomationControlType()?).into();
    info.name = peer.GetName()?;
    info.description = peer.GetHelpText()?;
    info.value = peer.GetItemStatus()?;
    info.hidden = !peer.IsContentElement()?;
    Ok(info)
}

fn peer(el: &UIElement) -> Result<AutomationPeer> {
    FrameworkElementAutomationPeer::FromElement(el).or_else(|_| FrameworkElementAutomationPeer::CreatePeerForElement(el))
}

fn control_type(role: AccessibleRole) -> AutomationControlType {
    use AccessibleRole::*;
    use AutomationControlType as T;
    match role {
        Button | Switch => T::Button,
        Link => T::Hyperlink,
        CheckBox => T::CheckBox,
        RadioButton => T::RadioButton,
        Heading(_) | Label => T::Text,
        Image => T::Image,
        List => T::List,
        ListItem => T::ListItem,
        Tree => T::Tree,
        TreeItem => T::TreeItem,
        TabList => T::Tab,
        Tab => T::TabItem,
        TabPanel => T::Pane,
        TextInput | SearchInput => T::Edit,
        Slider => T::Slider,
        ProgressBar => T::ProgressBar,
        Dialog | Alert => T::Window,
        Status => T::StatusBar,
        Toolbar => T::ToolBar,
        Menu => T::Menu,
        MenuItem => T::MenuItem,
        Document => T::Document,
        _ => T::Group,
    }
}

fn control_type_name(t: AutomationControlType) -> &'static str {
    use AutomationControlType as T;
    match t {
        T::Button => "Button",
        T::Hyperlink => "Hyperlink",
        T::CheckBox => "CheckBox",
        T::RadioButton => "RadioButton",
        T::Text => "Text",
        T::Image => "Image",
        T::List => "List",
        T::ListItem => "ListItem",
        T::Edit => "Edit",
        T::Slider => "Slider",
        T::Document => "Document",
        T::Group => "Group",
        T::Custom => "Custom",
        _ => "autre",
    }
}

/// Annonce par `AutomationPeer.RaiseNotificationEvent` (Narrateur).
pub(crate) fn announce(el: &UIElement, text: &str, politeness: Politeness) -> Result<()> {
    let peer = peer(el)?;
    let processing = match politeness {
        Politeness::Polite => AutomationNotificationProcessing::MostRecent,
        Politeness::Assertive => AutomationNotificationProcessing::ImportantMostRecent,
    };
    peer.RaiseNotificationEvent(AutomationNotificationKind::Other, processing, text, "nativeui.announce")
}
