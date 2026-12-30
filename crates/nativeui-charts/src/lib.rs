//! Graphiques pour NativeUI : courbes, aires, barres.
//!
//! ```no_run
//! use nativeui::prelude::*;
//! use nativeui_charts::{Chart, ChartKind, Series};
//!
//! let chart = Chart::new(ChartKind::Line, "Température");
//! chart.set_labels(["lun.", "mar.", "mer."]);
//! chart.set_series([Series::new("Paris", [12.0, 15.5, 14.0]), Series::new("Lyon", [14.0, 18.0, 17.5])]);
//! chart.set_format(|v| format!("{v:.1} °C"));
//! ```
//!
//! Le graphique suit le thème clair ou sombre. Les flèches, Début et Fin
//! parcourent les points comme le fait la souris ; la description lue par un
//! lecteur d'écran donne les mêmes valeurs.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod draw;
mod scale;

use std::cell::RefCell;
use std::rc::Rc;

use nativeui::prelude::*;

pub use scale::format_number;

/// Forme du graphique.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum ChartKind {
    /// Évolution : une courbe par série.
    Line,
    /// Évolution : courbe au-dessus d'un lavis de couleur.
    Area,
    /// Comparaison : les séries côte à côte. L'axe part toujours de zéro.
    Bars,
    /// Composition : les séries empilées. Les valeurs négatives descendent.
    StackedBars,
}

/// Une suite de valeurs, une par étiquette.
#[derive(Clone, PartialEq, Debug)]
pub struct Series {
    name: String,
    values: Vec<Option<f64>>,
    color: Option<Color>,
}

impl Series {
    /// Série complète.
    pub fn new(name: &str, values: impl IntoIterator<Item = f64>) -> Self {
        Self::with_gaps(name, values.into_iter().map(Some))
    }

    /// Série à trous : une mesure absente coupe la courbe. Une valeur infinie
    /// ou `NaN` compte comme absente.
    pub fn with_gaps(name: &str, values: impl IntoIterator<Item = Option<f64>>) -> Self {
        Self { name: name.into(), values: values.into_iter().map(|v| v.filter(|v| v.is_finite())).collect(), color: None }
    }

    /// Couleur choisie, la même en clair et en sombre. Sans elle, la place dans
    /// la liste donne la couleur : la fixer si des séries peuvent disparaître.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Nom, montré dans la légende.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Valeurs.
    pub fn values(&self) -> &[Option<f64>] {
        &self.values
    }
}

type Format = Rc<dyn Fn(f64) -> String>;

#[derive(Clone)]
struct Data {
    kind: ChartKind,
    title: String,
    labels: Vec<String>,
    series: Vec<Series>,
    format: Format,
}

/// Langue des quelques textes que le module écrit lui-même.
fn french() -> bool {
    Application::instance().is_none_or(|a| a.locale().starts_with("fr"))
}

impl Data {
    /// Nombre d'emplacements le long de l'axe.
    fn len(&self) -> usize {
        self.series.iter().map(|s| s.values.len()).max().unwrap_or(0)
    }

    fn label(&self, i: usize) -> String {
        self.labels.get(i).cloned().unwrap_or_else(|| (i + 1).to_string())
    }

    fn value(&self, series: usize, i: usize) -> Option<f64> {
        self.series[series].values.get(i).copied().flatten()
    }

    /// « mar. : Paris 15.5 °C, Lyon 18 °C »
    fn point_text(&self, i: usize) -> String {
        let values: Vec<String> = (0..self.series.len()).map(|s| format!("{} {}", self.series[s].name, self.value(s, i).map_or("—".into(), |v| (self.format)(v)))).collect();
        format!("{}: {}", self.label(i), values.join(", "))
    }

    /// Résumé lu quand aucun point n'est choisi.
    fn summary(&self) -> String {
        let fr = french();
        let one = |s: &Series| {
            let v: Vec<f64> = s.values.iter().flatten().copied().collect();
            let Some(last) = v.last() else { return format!("{} : {}", s.name, if fr { "aucune valeur" } else { "no data" }) };
            let (min, max) = v.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            let f = &self.format;
            let (name, min, max, last) = (&s.name, f(min), f(max), f(*last));
            if fr { format!("{name} : de {min} à {max}, dernière valeur {last}") } else { format!("{name}: {min} to {max}, latest {last}") }
        };
        self.series.iter().map(one).collect::<Vec<_>>().join(". ")
    }
}

struct State {
    canvas: Canvas,
    data: RefCell<Data>,
    current: Property<Option<usize>>,
}

/// Graphique. Se clone sans copier ses données ; se place comme tout widget.
#[derive(Clone)]
pub struct Chart(Component<State>);

impl Widget for Chart {
    fn widget_id(&self) -> WidgetId {
        self.0.widget_id()
    }
}

impl Chart {
    /// Graphique vide. `title` le nomme pour les lecteurs d'écran et à
    /// l'impression ; il n'est pas dessiné dans la fenêtre.
    pub fn new(kind: ChartKind, title: &str) -> Self {
        let data = Data { kind, title: title.into(), labels: Vec::new(), series: Vec::new(), format: Rc::new(format_number) };
        let canvas = Canvas::new();
        let me = Component::new(&canvas, State { canvas: canvas.clone(), data: RefCell::new(data), current: Property::new(None) });
        me.set_minimum_size(240, 180);
        me.set_accessible_role(AccessibleRole::Image);
        me.set_accessible_name(title);

        let weak = me.downgrade();
        canvas.on_draw(move |w, h| match weak.upgrade() {
            Some(me) => draw::draw(&me.data.borrow(), w, h, &draw::Inks::styled(&me.canvas, me.canvas.appearance().dark), me.current.get(), false),
            None => Drawing::new(),
        });
        me.on(canvas.appearance_changed(), |me, _| me.canvas.update());
        me.on(&nativeui::theme::style_changed(), |me, _| me.canvas.update());
        me.on(canvas.pointer(), |me, e| {
            let (w, h) = me.canvas.size();
            let at = match e.phase {
                PointerPhase::Leave => None,
                _ => draw::Plot::new(&me.data.borrow(), w.into(), h.into(), false).hit(e.x.into(), e.y.into()),
            };
            me.current.set(at);
        });
        me.on(canvas.key_pressed(), |me, e| {
            let last = match me.data.borrow().len() {
                0 => return,
                n => n - 1,
            };
            me.current.set(match (e.key, me.current.get()) {
                (Key::Escape, _) => None,
                (Key::Home, _) => Some(0),
                (Key::End, _) => Some(last),
                (Key::Left, i) => Some(i.map_or(last, |i| i.saturating_sub(1))),
                (Key::Right, i) => Some(i.map_or(0, |i| (i + 1).min(last))),
                _ => return,
            });
        });
        me.on(me.current.changed(), |me, _| Self(me.clone()).refresh());
        Self(me)
    }

    fn refresh(&self) {
        let text = {
            let d = self.0.data.borrow();
            self.0.current.get().map_or_else(|| d.summary(), |i| d.point_text(i))
        };
        self.set_accessible_description(&text);
        self.0.canvas.update();
    }

    fn change(&self, f: impl FnOnce(&mut Data)) {
        f(&mut self.0.data.borrow_mut());
        let len = self.0.data.borrow().len();
        if self.0.current.get().is_some_and(|i| i >= len) {
            self.0.current.set(None);
        } else {
            self.refresh();
        }
    }

    /// Étiquettes de l'axe horizontal, une par valeur.
    pub fn set_labels(&self, labels: impl IntoIterator<Item = impl Into<String>>) {
        self.change(|d| d.labels = labels.into_iter().map(Into::into).collect());
    }

    /// Remplace les séries.
    pub fn set_series(&self, series: impl IntoIterator<Item = Series>) {
        self.change(|d| d.series = series.into_iter().collect());
    }

    /// Change de forme en gardant les données.
    pub fn set_kind(&self, kind: ChartKind) {
        self.change(|d| d.kind = kind);
    }

    /// Écriture des valeurs : axe, bulle, lecteurs d'écran
    /// ([`format_number`] par défaut).
    pub fn set_format(&self, format: impl Fn(f64) -> String + 'static) {
        self.change(|d| d.format = Rc::new(format));
    }

    /// Emplacement désigné par la souris ou le clavier. Le régler depuis
    /// l'application relie deux graphiques, ou un graphique et un tableau.
    pub fn current(&self) -> &Property<Option<usize>> {
        &self.0.current
    }

    /// Les valeurs en texte, une ligne par étiquette, colonnes séparées par des
    /// tabulations : pour le presse-papiers ou un tableur.
    pub fn to_tsv(&self) -> String {
        let d = self.0.data.borrow();
        // Une tabulation dans un nom casserait les colonnes.
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let mut out = String::new();
        for s in &d.series {
            out += "\t";
            out += &clean(&s.name);
        }
        for i in 0..d.len() {
            out += "\n";
            out += &clean(&d.label(i));
            for s in 0..d.series.len() {
                out += "\t";
                out += &d.value(s, i).map_or(String::new(), |v| v.to_string());
            }
        }
        out
    }

    /// Le graphique aux dimensions données, en clair, avec son titre : pour
    /// l'imprimer (`nativeui::print`).
    pub fn drawing(&self, width: f64, height: f64) -> Drawing {
        draw::draw(&self.0.data.borrow(), width, height, &draw::Inks::new(false), None, true)
    }
}
