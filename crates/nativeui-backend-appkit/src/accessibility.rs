//! Accessibilité sous AppKit : protocole `NSAccessibility` des vues
//! (fiche d'évolution, § 6).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityPostNotificationWithUserInfo, NSApplication, NSView,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString};

use nativeui_platform::{AccessibleRole, Platform, Politeness, Prop, WidgetKind};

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

/// Applique une propriété d'accessibilité à `view`. `label` : vue désignée
/// par `AccessibleLabelledBy`.
pub(crate) fn apply(kind: WidgetKind, view: &NSView, prop: &Prop, label: Option<&NSView>) {
    match prop {
        Prop::AccessibleName(name) => view.setAccessibilityLabel(Some(&NSString::from_str(name))),
        Prop::AccessibleDescription(d) => view.setAccessibilityHelp(Some(&NSString::from_str(d))),
        Prop::AccessibleRole(role) => {
            if *role == AccessibleRole::Presentation {
                view.setAccessibilityElement(false);
                return;
            }
            view.setAccessibilityElement(true);
            view.setAccessibilityRole(Some(&NSString::from_str(ax_role(*role))));
            if let AccessibleRole::Heading(_) = role {
                view.setAccessibilityRoleDescription(Some(&NSString::from_str("heading")));
            }
        }
        Prop::AccessibleLabelledBy(_) => unsafe {
            view.setAccessibilityTitleUIElement(label.map(|l| l as &AnyObject));
        },
        Prop::AccessibleHidden(h) => {
            // NSAccessibility n'a pas d'état « caché » pour un sous-arbre :
            // la vue elle-même n'est plus un élément accessible.
            view.setAccessibilityElement(!*h);
            if *h && !view.subviews().is_empty() {
                nativeui_platform::report_unsupported_prop(Platform::MacOS, kind, prop);
            }
        }
        Prop::AccessibleState(s) => {
            if let Some(c) = s.checked {
                unsafe { view.setAccessibilityValue(Some(&NSNumber::new_bool(c))) };
            }
            if let Some(e) = s.expanded {
                view.setAccessibilityExpanded(e);
            }
            if let Some(sel) = s.selected {
                view.setAccessibilitySelected(sel);
            }
            view.setAccessibilityRequired(s.required);
            if s.busy || s.invalid {
                nativeui_platform::report_unsupported_prop(Platform::MacOS, kind, prop);
            }
        }
        _ => {}
    }
}

/// Annonce par `NSAccessibilityAnnouncementRequestedNotification`.
pub(crate) fn announce(
    mtm: MainThreadMarker,
    source: Option<&NSView>,
    text: &str,
    politeness: Politeness,
) {
    let app = NSApplication::sharedApplication(mtm);
    let element: Retained<AnyObject> =
        match source.and_then(|v| v.window()).or_else(|| app.mainWindow()) {
            Some(w) => w.into(),
            None => app.into(),
        };
    let priority = match politeness {
        Politeness::Polite => 50,    // NSAccessibilityPriorityMedium
        Politeness::Assertive => 90, // NSAccessibilityPriorityHigh
    };
    unsafe {
        let keys = [
            objc2_app_kit::NSAccessibilityAnnouncementKey,
            objc2_app_kit::NSAccessibilityPriorityKey,
        ];
        let text = NSString::from_str(text);
        let priority = NSNumber::new_isize(priority);
        let values: [&AnyObject; 2] = [&text, &priority];
        let info = NSDictionary::from_slices(&keys, &values);
        NSAccessibilityPostNotificationWithUserInfo(
            &element,
            objc2_app_kit::NSAccessibilityAnnouncementRequestedNotification,
            Some(&info),
        );
    }
}

/// Rôles `AX…` d'AppKit.
fn ax_role(role: AccessibleRole) -> &'static str {
    use AccessibleRole::*;
    match role {
        Generic | Group | TabPanel => "AXGroup",
        Presentation => "AXUnknown",
        Button => "AXButton",
        Link => "AXLink",
        CheckBox | Switch => "AXCheckBox",
        RadioButton => "AXRadioButton",
        Heading(_) => "AXHeading",
        Label | Status => "AXStaticText",
        Image => "AXImage",
        List => "AXList",
        ListItem => "AXGroup",
        Tree => "AXOutline",
        TreeItem => "AXRow",
        TabList => "AXTabGroup",
        Tab => "AXRadioButton",
        TextInput | SearchInput => "AXTextField",
        Slider => "AXSlider",
        ProgressBar => "AXProgressIndicator",
        Dialog | Alert => "AXSheet",
        Toolbar => "AXToolbar",
        Menu => "AXMenu",
        MenuItem => "AXMenuItem",
        Document => "AXTextArea",
        _ => "AXGroup",
    }
}
