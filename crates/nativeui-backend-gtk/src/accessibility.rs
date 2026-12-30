//! Accessibilité sous GTK 4 : propriétés, relations et états de
//! `GtkAccessible`, exposés à AT-SPI par GTK (fiche d'évolution, § 6).

use gtk::prelude::*;
use gtk::accessible::{Property, Relation, State};

use nativeui_platform::{AccessibleRole, AccessibleState, Platform, Politeness, Prop, WidgetKind};

/// `true` pour les propriétés traitées ici.
pub(crate) fn handles(prop: &Prop) -> bool {
    matches!(
        prop,
        Prop::AccessibleName(_) | Prop::AccessibleDescription(_) | Prop::AccessibleRole(_) | Prop::AccessibleLabelledBy(_) | Prop::AccessibleHidden(_) | Prop::AccessibleState(_)
    )
}

const HIDDEN: &str = "nativeui-a11y-hidden";

/// Applique une propriété d'accessibilité à `target` (le widget focalisable :
/// la vue interne d'un `TextEdit`, la zone de dessin d'un `Canvas`…).
/// `label` : widget désigné par `AccessibleLabelledBy`.
pub(crate) fn apply(kind: WidgetKind, target: &gtk::Widget, prop: &Prop, label: Option<&gtk::Widget>) {
    match prop {
        Prop::AccessibleName(name) => target.update_property(&[Property::Label(name)]),
        Prop::AccessibleDescription(d) => target.update_property(&[Property::Description(d)]),
        Prop::AccessibleRole(role) => {
            // GTK fixe le rôle quand l'arbre d'accessibilité est construit :
            // il ne peut plus changer une fois le widget affiché.
            if target.is_mapped() {
                nativeui_platform::report_unsupported_prop(Platform::Linux, kind, prop);
                return;
            }
            target.set_property("accessible-role", gtk_role(*role));
            if let AccessibleRole::Heading(level) = role {
                target.update_property(&[Property::Level((*level).clamp(1, 6) as i32)]);
            }
        }
        Prop::AccessibleLabelledBy(_) => match label {
            Some(l) => target.update_relation(&[Relation::LabelledBy(&[l.upcast_ref()])]),
            None => target.reset_relation(gtk::AccessibleRelation::LabelledBy),
        },
        Prop::AccessibleHidden(h) => {
            target.update_state(&[State::Hidden(*h)]);
            // GTK remet cet état à « visible » quand il affiche le widget. La
            // classe sert de mémoire : elle suit le widget jusqu'à sa fin.
            if *h && !target.has_css_class(HIDDEN) {
                target.add_css_class(HIDDEN);
                target.connect_map(|w| {
                    // Au tour suivant : GTK le fait après ce signal.
                    let w = w.downgrade();
                    gtk::glib::idle_add_local_once(move || {
                        if let Some(w) = w.upgrade().filter(|w| w.has_css_class(HIDDEN)) {
                            w.update_state(&[State::Hidden(true)]);
                        }
                    });
                });
            } else if !h {
                target.remove_css_class(HIDDEN);
            }
        }
        Prop::AccessibleState(s) => apply_state(target, s),
        _ => {}
    }
}

fn apply_state(target: &gtk::Widget, s: &AccessibleState) {
    let mut states = vec![
        State::Busy(s.busy),
        State::Invalid(if s.invalid { gtk::AccessibleInvalidState::True } else { gtk::AccessibleInvalidState::False }),
    ];
    if let Some(c) = s.checked {
        states.push(State::Checked(if c { gtk::AccessibleTristate::True } else { gtk::AccessibleTristate::False }));
    }
    if s.expanded.is_some() {
        states.push(State::Expanded(s.expanded));
    }
    if s.selected.is_some() {
        states.push(State::Selected(s.selected));
    }
    target.update_state(&states);
    target.update_property(&[Property::Required(s.required)]);
}

/// Annonce par `gtk_accessible_announce` (GTK 4.14).
pub(crate) fn announce(source: &gtk::Widget, text: &str, politeness: Politeness) {
    let priority = match politeness {
        Politeness::Polite => gtk::AccessibleAnnouncementPriority::Medium,
        Politeness::Assertive => gtk::AccessibleAnnouncementPriority::High,
    };
    source.announce(text, priority);
}

pub(crate) fn gtk_role(role: AccessibleRole) -> gtk::AccessibleRole {
    use gtk::AccessibleRole as G;
    use AccessibleRole::*;
    match role {
        Generic => G::Generic,
        Presentation => G::Presentation,
        Group => G::Group,
        Button => G::Button,
        Link => G::Link,
        CheckBox => G::Checkbox,
        Switch => G::Switch,
        RadioButton => G::Radio,
        Heading(_) => G::Heading,
        Label => G::Label,
        Image => G::Img,
        List => G::List,
        ListItem => G::ListItem,
        Tree => G::Tree,
        TreeItem => G::TreeItem,
        TabList => G::TabList,
        Tab => G::Tab,
        TabPanel => G::TabPanel,
        TextInput => G::TextBox,
        SearchInput => G::SearchBox,
        Slider => G::Slider,
        ProgressBar => G::ProgressBar,
        Dialog => G::Dialog,
        Alert => G::Alert,
        Status => G::Status,
        Toolbar => G::Toolbar,
        Menu => G::Menu,
        MenuItem => G::MenuItem,
        Document => G::Document,
        _ => G::Generic,
    }
}
