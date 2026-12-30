//! Place disponible à l'écran : zones sûres, clavier virtuel, orientation.

use std::cell::Cell;
use std::rc::Rc;

use nativeui::{MainWindow, PlatformResult, Signal, VBoxLayout, Widget, WidgetExt, WidgetId};
use nativeui_core::Context;
use nativeui_platform::{Capability, Insets, Margins, OrientationLock, Permission, PermissionStatus, Prop, ScreenMetrics, ScreenOrientation, UiEvent};

/// Classe de largeur, pour adapter la navigation et les colonnes. Elle dépend
/// de la **fenêtre**, pas de l'appareil : une tablette en écran partagé peut
/// être `Compact`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SizeClass {
    /// Moins de 600 px : téléphone en portrait. Un écran à la fois.
    Compact,
    /// De 600 à 839 px : petite tablette, téléphone en paysage.
    Medium,
    /// 840 px et plus : tablette, desktop. Barre latérale et détail ensemble.
    Expanded,
}

impl SizeClass {
    /// Classe d'une largeur, en pixels logiques.
    pub fn from_width(width: f32) -> Self {
        match width {
            w if w < 600.0 => Self::Compact,
            w if w < 840.0 => Self::Medium,
            _ => Self::Expanded,
        }
    }
}

struct InfoState {
    window: WidgetId,
    metrics: Cell<ScreenMetrics>,
    changed: Signal<ScreenMetrics>,
    size_class_changed: Signal<SizeClass>,
}

impl InfoState {
    fn set(&self, m: ScreenMetrics) {
        let before = self.metrics.replace(m);
        if before != m {
            self.changed.emit(&m);
            let class = SizeClass::from_width(m.width);
            if class != SizeClass::from_width(before.width) {
                self.size_class_changed.emit(&class);
            }
        }
    }
}

/// Suit la place disponible d'une fenêtre. Sans la capacité `ScreenMetrics`
/// (desktop), seule la taille est connue : ni zone sûre, ni clavier.
#[derive(Clone)]
pub struct ScreenInfo {
    state: Rc<InfoState>,
}

impl ScreenInfo {
    /// À créer avant d'afficher la fenêtre, pour ne pas manquer les
    /// premières mesures.
    pub fn of(window: &MainWindow) -> Self {
        let c = Context::current();
        let state = Rc::new(InfoState {
            window: window.widget_id(),
            metrics: Cell::default(),
            changed: Signal::new(),
            size_class_changed: Signal::new(),
        });
        let native = c.capabilities().supports(Capability::ScreenMetrics);
        let s = state.clone();
        c.add_handler(
            window.widget_id(),
            Rc::new(move |e| match e {
                UiEvent::ScreenChanged { metrics, .. } => s.set(*metrics),
                UiEvent::Resized { width, height, .. } if !native => {
                    let (width, height) = (*width as f32, *height as f32);
                    let orientation =
                        if width > height { ScreenOrientation::LandscapeLeft } else { ScreenOrientation::Portrait };
                    s.set(ScreenMetrics { width, height, orientation, ..Default::default() });
                }
                _ => {}
            }),
        );
        Self { state }
    }

    /// Dernières mesures (toutes à zéro avant la première).
    pub fn metrics(&self) -> ScreenMetrics {
        self.state.metrics.get()
    }

    /// Classe de taille courante.
    pub fn size_class(&self) -> SizeClass {
        SizeClass::from_width(self.metrics().width)
    }

    /// Le clavier virtuel est-il ouvert ?
    pub fn keyboard_visible(&self) -> bool {
        self.metrics().keyboard > 0.0
    }

    /// Taille, zone sûre, clavier ou orientation changent.
    pub fn changed(&self) -> &Signal<ScreenMetrics> {
        &self.state.changed
    }

    /// Seulement quand on passe d'une classe à une autre (rotation, écran
    /// partagé) : le moment de réorganiser la navigation.
    pub fn size_class_changed(&self) -> &Signal<SizeClass> {
        &self.state.size_class_changed
    }

    /// Montre ou cache le clavier virtuel. Un champ de texte natif le montre
    /// seul en prenant le focus.
    pub fn set_keyboard_visible(&self, visible: bool) -> PlatformResult<()> {
        Context::current().backend().set_soft_keyboard(self.state.window, visible)
    }

    /// Bloque l'orientation, ou la libère.
    pub fn set_orientation_lock(&self, lock: OrientationLock) -> PlatformResult<()> {
        Context::current().backend().set_orientation_lock(self.state.window, lock)
    }
}

/// Garde son contenu hors des zones du système et au-dessus du clavier
/// virtuel. Un fond qui doit aller jusqu'aux bords reste à l'extérieur.
#[derive(Clone)]
pub struct SafeArea {
    layout: VBoxLayout,
}

impl SafeArea {
    /// Tient `content` à l'écart des encoches et du clavier.
    pub fn new(info: &ScreenInfo, content: &impl Widget) -> Self {
        Self::with(info, content, |m| m.insets())
    }

    /// Seulement les côtés et le clavier : le contenu passe sous les barres
    /// du système (voir `AdaptiveTabs::use_system_bar`).
    pub fn sides(info: &ScreenInfo, content: &impl Widget) -> Self {
        Self::with(info, content, |m| Insets { top: 0.0, bottom: m.keyboard, ..m.safe_area })
    }

    fn with(info: &ScreenInfo, content: &impl Widget, insets: impl Fn(&ScreenMetrics) -> Insets + 'static) -> Self {
        let layout = VBoxLayout::with_spacing(0);
        content.set_vexpand(true);
        content.set_hexpand(true);
        layout.add_widget(content);
        let c = Context::current();
        let id = layout.widget_id();
        let apply = move |m: &ScreenMetrics| {
            let i = insets(m);
            // Arrondi vers l'extérieur : jamais un pixel sous l'encoche.
            let [top, right, bottom, left] = [i.top, i.right, i.bottom, i.left].map(|v| v.max(0.0).ceil() as i32);
            Context::current().set(id, Prop::Margins(Margins { top, right, bottom, left }));
        };
        apply(&info.metrics());
        c.own(id, info.changed().connect(apply));
        Self { layout }
    }
}

impl Widget for SafeArea {
    fn widget_id(&self) -> WidgetId {
        self.layout.widget_id()
    }
}

/// Demande une autorisation ; `done` reçoit la réponse sur le thread UI, et
/// n'est jamais appelé si la fonction renvoie `Err`.
pub fn request_permission(p: Permission, done: impl FnOnce(PermissionStatus) + 'static) -> PlatformResult<()> {
    Context::current().backend().request_permission(p, Box::new(done))
}
