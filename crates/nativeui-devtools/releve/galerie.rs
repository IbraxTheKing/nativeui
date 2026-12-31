//! Un exemplaire de chaque contrôle, décrit par les seules `Mutation`.
//!
//! Le même code tourne sur le vrai UIKit
//! (`crates/nativeui-backend-uikit/tests/releve.rs`) et dans le simulateur : le
//! premier donne les mesures que le second doit retrouver.

use nativeui_platform::*;

pub const WINDOW: WidgetId = WidgetId(1);
const COLUMN: WidgetId = WidgetId(2);
pub const SCROLL: WidgetId = WidgetId(3);

/// Phrase qui passe à la ligne sur un téléphone.
pub const LONG: &str = "Un texte assez long pour passer à la ligne sur un téléphone, mais pas sur une tablette.";

fn entries() -> Vec<(&'static str, WidgetKind, Vec<Prop>)> {
    use nativeui_platform::ButtonStyle as S;
    use Prop::*;
    use WidgetKind as K;
    let text = |t: &str| Text(t.into());
    let button = |s: S| vec![text("Enregistrer"), ButtonStyle(s)];
    let styled = |s: nativeui_platform::TextStyle| vec![text("Voyage à Lisbonne 128"), TextStyle(s)];
    use nativeui_platform::TextStyle as T;
    vec![
        ("label", K::Label, styled(T::Body)),
        ("label-large", K::Label, styled(T::LargeTitle)),
        ("label-title", K::Label, styled(T::Title)),
        ("label-heading", K::Label, styled(T::Heading)),
        ("label-strong", K::Label, styled(T::Strong)),
        ("label-caption", K::Label, styled(T::Caption)),
        ("label-numeric", K::Label, styled(T::Numeric)),
        ("label-mono", K::Label, styled(T::Monospace)),
        ("label-wrap", K::Label, vec![text(LONG), Wrap(true)]),
        ("badge", K::Badge, vec![text("12")]),
        ("button", K::Button, button(S::Standard)),
        ("button-accent", K::Button, button(S::Accent)),
        ("button-tonal", K::Button, button(S::Tonal)),
        ("button-flat", K::Button, button(S::Flat)),
        ("button-link", K::Button, button(S::Link)),
        ("button-compact", K::Button, vec![text("Enregistrer"), Compact(true)]),
        ("button-icon", K::Button, vec![Icon(StandardIcon::Add)]),
        ("button-both", K::Button, vec![text("Ajouter"), Icon(StandardIcon::Add)]),
        ("checkbox", K::CheckBox, vec![text("Rappel la veille"), Checked(true)]),
        ("switch", K::Switch, vec![Checked(true)]),
        ("slider", K::Slider, vec![Range { min: 0.0, max: 1.0, step: 0.0 }, Value(0.4)]),
        ("progress", K::ProgressBar, vec![Range { min: 0.0, max: 1.0, step: 0.0 }, Value(0.4)]),
        ("line-edit", K::LineEdit, vec![text("Courses")]),
        ("search", K::SearchField, vec![Placeholder("Rechercher".into())]),
        ("number", K::NumberField, vec![Range { min: 1.0, max: 12.0, step: 1.0 }, Value(4.0)]),
        ("combo", K::ComboBox, vec![Items(vec!["Bleu".into(), "Orange".into()]), SelectedIndex(Some(1))]),
        ("segmented", K::Segmented, vec![Items(vec!["Jour".into(), "Semaine".into(), "Mois".into()]), SelectedIndex(Some(1))]),
        ("date", K::DatePicker, vec![Date(Some((2026, 12, 31)))]),
        ("spinner", K::Spinner, vec![]),
        ("icon", K::Icon, vec![Icon(StandardIcon::Star)]),
        ("info", K::InfoBar, vec![Title("Enregistré".into()), text("La note est à jour."), Tone(nativeui_platform::Tone::Success)]),
        ("rich", K::RichText, vec![Spans(vec![TextSpan::plain("Un mot "), TextSpan { bold: true, ..TextSpan::plain("gras") }])]),
        ("list", K::ItemList, vec![ListItems(vec![ListItem { title: "Une ligne".into(), ..Default::default() }; 2])]),
        ("list-two", K::ItemList, vec![ListItems(vec![ListItem { title: "Une ligne".into(), subtitle: Some("Détail".into()), ..Default::default() }; 2])]),
        ("expander", K::Expander, vec![Title("Détails".into())]),
    ]
}

/// Construit la galerie dans [`WINDOW`], sans la montrer ; rend le nom et
/// l'identifiant de chaque exemplaire.
pub fn build(b: &dyn Backend) -> Vec<(&'static str, WidgetId)> {
    let set = |id, prop| b.apply(Mutation::Set { id, prop });
    b.apply(Mutation::Create { id: WINDOW, kind: WidgetKind::Window });
    b.apply(Mutation::Create { id: SCROLL, kind: WidgetKind::ScrollArea });
    b.apply(Mutation::Insert { parent: WINDOW, child: SCROLL, index: 0 });
    b.apply(Mutation::Create { id: COLUMN, kind: WidgetKind::Box(Orientation::Vertical) });
    set(COLUMN, Prop::Spacing(8));
    set(COLUMN, Prop::Padding(Margins::all(20)));
    b.apply(Mutation::Insert { parent: SCROLL, child: COLUMN, index: 0 });
    let mut out = Vec::new();
    for (i, (name, kind, props)) in entries().into_iter().enumerate() {
        let id = WidgetId(10 + i as u64);
        b.apply(Mutation::Create { id, kind });
        // Sa taille à lui, pas la largeur de l'écran.
        set(id, Prop::HAlign(Align::Start));
        for p in props {
            set(id, p);
        }
        b.apply(Mutation::Insert { parent: COLUMN, child: id, index: i });
        out.push((name, id));
    }
    out
}
