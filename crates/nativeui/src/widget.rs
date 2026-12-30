use nativeui_core::{Context, Material, Property, Signal};
use std::rc::Rc;

use nativeui_platform::{Align, Color, Margins, Menu, NativeMaterial, Prop, Rect, UiEvent, WidgetId};

/// Tout ce qui peut être placé dans une interface (équivalent `QWidget`).
pub trait Widget {
    /// Identifiant du widget dans l'arbre.
    fn widget_id(&self) -> WidgetId;
}

impl<W: Widget + ?Sized> Widget for &W {
    fn widget_id(&self) -> WidgetId {
        (**self).widget_id()
    }
}

/// Méthodes communes à tous les widgets.
pub trait WidgetExt: Widget {
    /// Montre ou cache le widget.
    fn set_visible(&self, v: bool) {
        ctx().set(self.widget_id(), Prop::Visible(v));
    }
    /// Montre le widget.
    fn show(&self) {
        self.set_visible(true);
    }
    /// Cache le widget.
    fn hide(&self) {
        self.set_visible(false);
    }
    /// Active ou grise le widget.
    fn set_enabled(&self, v: bool) {
        ctx().set(self.widget_id(), Prop::Enabled(v));
    }
    /// Infobulle.
    fn set_tool_tip(&self, text: &str) {
        ctx().set(self.widget_id(), Prop::Tooltip(text.into()));
    }
    /// Marges extérieures (gauche, haut, droite, bas — ordre Qt).
    fn set_contents_margins(&self, left: i32, top: i32, right: i32, bottom: i32) {
        ctx().set(self.widget_id(), Prop::Margins(Margins::new(top, right, bottom, left)));
    }
    /// Marges extérieures.
    fn set_margins(&self, m: Margins) {
        ctx().set(self.widget_id(), Prop::Margins(m));
    }
    /// Prend la largeur disponible.
    fn set_hexpand(&self, v: bool) {
        ctx().set(self.widget_id(), Prop::HExpand(v));
    }
    /// Prend la hauteur disponible.
    fn set_vexpand(&self, v: bool) {
        ctx().set(self.widget_id(), Prop::VExpand(v));
    }
    /// Place dans l'espace donné par la disposition.
    fn set_alignment(&self, horizontal: Align, vertical: Align) {
        ctx().set(self.widget_id(), Prop::HAlign(horizontal));
        ctx().set(self.widget_id(), Prop::VAlign(vertical));
    }
    /// Place horizontale.
    fn set_halign(&self, a: Align) {
        ctx().set(self.widget_id(), Prop::HAlign(a));
    }
    /// Place verticale.
    fn set_valign(&self, a: Align) {
        ctx().set(self.widget_id(), Prop::VAlign(a));
    }
    /// Taille minimale ; `-1` : celle du système.
    fn set_minimum_size(&self, width: i32, height: i32) {
        ctx().set(self.widget_id(), Prop::MinSize { width, height });
    }
    /// Largeur imposée.
    fn set_fixed_width(&self, width: i32) {
        ctx().set(self.widget_id(), Prop::MinSize { width, height: -1 });
    }
    /// Applique un matériau (verre, Mica…) ; renvoie celui retenu sur cet OS.
    fn set_material(&self, material: Material) -> NativeMaterial {
        ctx().set_material(self.widget_id(), &material)
    }
    /// Teinte le fond, ou retire la teinte.
    fn set_tint(&self, color: Option<Color>) {
        ctx().set(self.widget_id(), Prop::Tint(color));
    }
    // ── Styles (.nuis) ──

    /// Nom du widget dans les feuilles de style (`#nom`), comme
    /// `QObject::setObjectName`.
    fn set_object_name(&self, name: &str) {
        ctx().set_style_name(self.widget_id(), Some(name));
    }
    /// Ajoute une classe de style (`.classe` dans les feuilles `.nuis`).
    fn add_class(&self, class: &str) {
        ctx().set_style_class(self.widget_id(), class, true);
    }
    /// Retire une classe de style.
    fn remove_class(&self, class: &str) {
        ctx().set_style_class(self.widget_id(), class, false);
    }
    /// Ajoute ou retire une classe selon `on` (état : `.actif`, `.erreur`…).
    fn set_class(&self, class: &str, on: bool) {
        ctx().set_style_class(self.widget_id(), class, on);
    }
    /// Le widget a-t-il cette classe de style ?
    fn has_class(&self, class: &str) -> bool {
        ctx().style_classes(self.widget_id()).iter().any(|c| c == class)
    }
    /// Style en ligne (`"margin: 4; tone: dim"`), après les feuilles.
    fn set_inline_style(&self, style: &str) -> Result<(), nativeui_core::StyleError> {
        let s = nativeui_core::InlineStyle::parse(style)?;
        ctx().set_inline_style(self.widget_id(), Some(s));
        Ok(())
    }
    /// Règle le widget et le rend, pour l'écrire là où il sert :
    /// `Label::new("Prêt").configure(|l| l.set_tone(Tone::Dim))`.
    fn configure(self, f: impl FnOnce(&Self)) -> Self
    where
        Self: Sized,
    {
        f(&self);
        self
    }
    /// Couleur d'une propriété personnalisée (`--editeur-fond: #1e1f22`)
    /// du widget ou de ses ancêtres : palette d'une vue dessinée.
    fn style_color(&self, name: &str) -> Option<Color> {
        ctx().style_var(self.widget_id(), name)?.first()?.as_color()
    }
    /// Nombre défini par la feuille de style pour ce widget.
    fn style_number(&self, name: &str) -> Option<f64> {
        ctx().style_var(self.widget_id(), name)?.first()?.as_number()
    }
    /// Lie une connexion à la vie du widget : déconnectée à sa destruction.
    fn own(&self, connection: nativeui_core::Connection) {
        ctx().own(self.widget_id(), connection);
    }
    /// Classe de style du toolkit (classe CSS de GTK), sans effet ailleurs.
    /// Pour les feuilles `.nuis`, voir [`WidgetExt::add_class`].
    fn add_native_class(&self, class: &str) {
        ctx().set(self.widget_id(), Prop::StyleClass(class.into()));
    }
    #[doc(hidden)]
    #[deprecated(since = "1.0.0", note = "remplacé par `add_native_class`")]
    fn add_style_class(&self, class: &str) {
        self.add_native_class(class);
    }
    /// La visibilité suit une propriété.
    fn bind_visible(&self, p: &Property<bool>) {
        bind(self.widget_id(), p, |v| Prop::Visible(*v));
    }
    /// L'état actif suit une propriété.
    fn bind_enabled(&self, p: &Property<bool>) {
        bind(self.widget_id(), p, |v| Prop::Enabled(*v));
    }
    /// Détruit le widget et ses enfants (`QObject::deleteLater`).
    fn delete_later(&self) {
        ctx().destroy(self.widget_id());
    }

    // ── Accessibilité (fiche d'évolution, § 6) ──

    /// Nom lu par les lecteurs d'écran (bouton à icône seule, vue dessinée…).
    fn set_accessible_name(&self, name: &str) {
        ctx().set(self.widget_id(), Prop::AccessibleName(name.into()));
    }
    /// Description complémentaire lue après le nom.
    fn set_accessible_description(&self, text: &str) {
        ctx().set(self.widget_id(), Prop::AccessibleDescription(text.into()));
    }
    /// Rôle sémantique, surtout pour les widgets dessinés ou composés. À
    /// poser avant l'affichage (GTK fixe le rôle à la première exposition).
    fn set_accessible_role(&self, role: nativeui_platform::AccessibleRole) {
        ctx().set(self.widget_id(), Prop::AccessibleRole(role));
    }
    /// `label` nomme ce widget (étiquette d'un champ de saisie).
    fn set_accessible_labelled_by(&self, label: &dyn Widget) {
        ctx().set(self.widget_id(), Prop::AccessibleLabelledBy(Some(label.widget_id())));
    }
    /// Cache le widget aux technologies d'assistance (décoration).
    fn set_accessible_hidden(&self, hidden: bool) {
        ctx().set(self.widget_id(), Prop::AccessibleHidden(hidden));
    }
    /// États coché, déplié, sélectionné, occupé, invalide, obligatoire.
    fn set_accessible_state(&self, state: nativeui_platform::AccessibleState) {
        ctx().set(self.widget_id(), Prop::AccessibleState(state));
    }
    /// Région vivante : chaque nouveau texte du widget (`set_text`) est
    /// annoncé aux lecteurs d'écran. `None` arrête les annonces.
    fn set_accessible_live(&self, politeness: Option<nativeui_platform::Politeness>) {
        ctx().set_live_region(self.widget_id(), politeness);
    }

    // ── Ajouts ──

    /// Largeur maximale (colonne de lecture) ; `-1` pour l'enlever.
    fn set_maximum_width(&self, width: i32) {
        ctx().set(self.widget_id(), Prop::MaxWidth(width));
    }
    #[doc(hidden)]
    #[deprecated(since = "1.0.0", note = "remplacé par `set_maximum_width`")]
    fn set_max_width(&self, width: i32) {
        self.set_maximum_width(width);
    }
    /// Opacité, de 0 à 1.
    fn set_opacity(&self, v: f64) {
        ctx().set(self.widget_id(), Prop::Opacity(v));
    }
    /// Décale le widget à l'écran sans changer la mise en page.
    fn set_translation(&self, x: f64, y: f64) {
        ctx().set(self.widget_id(), Prop::Translation { x, y });
    }
    /// Agrandit ou réduit à l'écran sans changer la mise en page.
    fn set_scale(&self, x: f64, y: f64) {
        ctx().set(self.widget_id(), Prop::Scale { x, y });
    }
    /// Origine des transformations, relative (0…1).
    fn set_transform_origin(&self, x: f64, y: f64) {
        ctx().set(self.widget_id(), Prop::TransformOrigin { x, y });
    }
    /// Couleur du texte / de l'icône.
    fn set_foreground(&self, c: Option<Color>) {
        ctx().set(self.widget_id(), Prop::Foreground(c));
    }
    /// Couleur du fond ; `None` rend celle du système.
    fn set_background(&self, c: Option<Color>) {
        ctx().set(self.widget_id(), Prop::Background(c));
    }
    /// Bordure : couleur et épaisseur.
    fn set_border(&self, b: Option<(Color, i32)>) {
        ctx().set(self.widget_id(), Prop::Border(b));
    }
    /// Rayon des coins.
    fn set_corner_radius(&self, px: i32) {
        ctx().set(self.widget_id(), Prop::CornerRadius(px));
    }
    /// Marge intérieure, égale des quatre côtés.
    fn set_padding_all(&self, px: i32) {
        ctx().set(self.widget_id(), Prop::Padding(Margins::all(px)));
    }
    /// L'utilisateur peut glisser ces fichiers vers une autre application, qui en
    /// reçoit une copie ; liste vide : plus rien à glisser.
    /// ([`Capability::FileDrag`](nativeui_platform::Capability::FileDrag))
    fn set_drag_files(&self, files: impl IntoIterator<Item = impl Into<std::path::PathBuf>>) {
        ctx().set(self.widget_id(), Prop::DragFiles(files.into_iter().map(Into::into).collect()));
    }
    /// Donne le focus clavier au widget.
    fn set_focus(&self) {
        ctx().set(self.widget_id(), Prop::Focus);
    }
    #[doc(hidden)]
    #[deprecated(since = "1.0.0", note = "remplacé par `set_focus`")]
    fn grab_focus(&self) {
        self.set_focus();
    }
    /// Le widget prend-il part au parcours du focus (Tab, clic) ? `false`
    /// pour un contrôle redondant ; un `Canvas` décoratif, par exemple.
    /// Sans effet et signalé sous iOS, où le système décide.
    fn set_focusable(&self, on: bool) {
        ctx().set(self.widget_id(), Prop::Focusable(on));
    }
    /// Le focus clavier est-il dans ce widget ou dans son contenu ?
    /// ([`Capability::FocusEvents`](nativeui_platform::Capability::FocusEvents))
    fn has_focus(&self) -> bool {
        ctx().has_focus(self.widget_id())
    }
    /// Appelle `f` quand le focus clavier entre dans le widget ou son contenu
    /// (`true`), puis quand il en sort (`false`). Passer d'un enfant à
    /// l'autre ne compte pas.
    fn on_focus_changed(&self, f: impl Fn(bool) + 'static) {
        ctx().on_focus(self.widget_id(), Rc::new(f));
    }
    /// Appelle `f` une fois, à la destruction du widget : libérer une
    /// ressource, arrêter une tâche. Ses enfants sont déjà détruits.
    fn on_destroy(&self, f: impl FnOnce() + 'static) {
        ctx().own(self.widget_id(), nativeui_core::Connection::new(f));
    }
    /// `false` une fois le widget détruit ; toute opération est alors sans effet.
    fn is_alive(&self) -> bool {
        ctx().exists(self.widget_id())
    }
    /// Ce que le système expose de ce widget aux lecteurs d'écran, pour les tests
    /// ([`Capability::AccessibilityInspection`](nativeui_platform::Capability::AccessibilityInspection)).
    fn accessible_info(&self) -> nativeui_platform::PlatformResult<Option<nativeui_platform::AccessibleInfo>> {
        ctx().accessible_info(self.widget_id())
    }
    /// Rectangle du widget dans sa fenêtre, s'il est affiché.
    /// `Ok(None)` : widget non affiché ; `Err` : le backend ne sait pas
    /// mesurer ses widgets ([`Capability::WidgetBounds`](nativeui_platform::Capability::WidgetBounds)).
    fn bounds(&self) -> nativeui_platform::PlatformResult<Option<Rect>> {
        ctx().bounds(self.widget_id())
    }
    /// Menu contextuel natif (clic droit, appui long, touche Menu).
    fn set_context_menu(&self, menu: Option<Menu>) {
        ctx().set(self.widget_id(), Prop::ContextMenu(menu));
    }
    /// Ouvre un menu natif sous le widget.
    fn popup_menu(&self, menu: Menu) {
        ctx().set(self.widget_id(), Prop::PopupMenu { menu, x: -1.0, y: -1.0 });
    }
    /// Reçoit l'id de l'entrée choisie dans un menu porté par ce widget
    /// (contextuel, de bouton, ouvert par [`WidgetExt::popup_menu`]).
    fn on_menu(&self, f: impl Fn(&str) + 'static) {
        let id = self.widget_id();
        ctx().add_handler(
            id,
            Rc::new(move |e| {
                if let UiEvent::ActionTriggered(_, item) = e {
                    f(item)
                }
            }),
        );
    }
    /// Rend le widget cliquable (cartes, lignes) : `f` à chaque clic.
    fn on_click(&self, f: impl Fn() + 'static) {
        let id = self.widget_id();
        ctx().set(id, Prop::Clickable(true));
        ctx().add_handler(
            id,
            Rc::new(move |e| {
                if let UiEvent::Clicked(_) = e {
                    f()
                }
            }),
        );
    }
}

impl<W: Widget + ?Sized> WidgetExt for W {}

pub(crate) fn ctx() -> Context {
    Context::current()
}

/// Lie une propriété à une propriété native ; la liaison meurt avec le widget.
pub(crate) fn bind<T: Clone + PartialEq + 'static>(
    id: WidgetId,
    p: &Property<T>,
    to_prop: impl Fn(&T) -> Prop + 'static,
) {
    let c = ctx();
    let c2 = c.clone();
    let conn = p.observe(move |v| c2.set(id, to_prop(v)));
    c.own(id, conn);
}

/// Contenu d'un widget à un seul enfant ; l'ancien est retiré, pas détruit.
pub(crate) fn set_only_child(id: WidgetId, w: &impl Widget) {
    let c = ctx();
    for child in c.children(id) {
        c.remove(id, child);
    }
    c.append(id, w.widget_id());
}

/// Liaison dans les deux sens : `set` règle le widget et sa valeur lue,
/// `changed` dit ce qu'a choisi l'utilisateur. Une valeur déjà affichée n'est
/// pas renvoyée au widget (le curseur d'un champ de texte y sauterait).
pub(crate) fn link<T: Clone + PartialEq + 'static>(
    id: WidgetId,
    p: &Property<T>,
    get: impl Fn() -> T + 'static,
    set: impl Fn(T) + 'static,
    changed: &Signal<T>,
) {
    let c = ctx();
    let conn = p.observe(move |v| {
        if get() != *v {
            set(v.clone());
        }
    });
    c.own(id, conn);
    let p = p.clone();
    c.own(id, changed.connect(move |v| p.set(v.clone())));
}

macro_rules! impl_widget {
    ($($t:ty),* $(,)?) => {
        $(impl $crate::widget::Widget for $t {
            fn widget_id(&self) -> nativeui_platform::WidgetId { self.id }
        })*
    };
}
pub(crate) use impl_widget;
