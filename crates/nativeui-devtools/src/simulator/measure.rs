//! Taille naturelle des contrôles : les règles du backend UIKit
//! (`uikit/widgets.rs`, `measure`), avec les mesures du vrai iOS à la place
//! d'UIKit.

use nativeui_backend_uikit::layout::{Arrange, Edges, Node, Size};
use nativeui_platform::*;

use super::font::{releve, span_fonts, wrap, Font};
use crate::model::Widget;

/// Hauteur de la bande d'onglets d'un `TabView`.
pub const TABS: f64 = 44.0;

/// Taille d'un contrôle du système, relevée.
fn fixed(name: &str) -> Size {
    let s = &releve()["tailles"][name];
    Size::new(s[0].as_f64().unwrap_or(44.0), s[1].as_f64().unwrap_or(44.0))
}

/// Nœud de mise en page d'un type de widget (`uikit/widgets.rs`, `node`).
pub fn node(kind: WidgetKind) -> Node {
    let mut n = Node::new(match kind {
        WidgetKind::Box(o) => Arrange::Line { horizontal: o == Orientation::Horizontal },
        WidgetKind::Card => Arrange::Line { horizontal: false },
        WidgetKind::Grid => Arrange::Grid,
        WidgetKind::Flow => Arrange::Flow,
        WidgetKind::Splitter(o) => Arrange::Split { horizontal: o == Orientation::Horizontal },
        WidgetKind::ScrollArea => Arrange::Scroll,
        WidgetKind::Spacer => Arrange::Spacer,
        WidgetKind::Window | WidgetKind::Dialog | WidgetKind::Popover | WidgetKind::Stack | WidgetKind::Overlay | WidgetKind::TabView | WidgetKind::Expander => Arrange::Layer,
        _ => Arrange::Leaf,
    });
    match kind {
        WidgetKind::Canvas | WidgetKind::TabView => (n.hexpand, n.vexpand) = (Some(true), Some(true)),
        WidgetKind::ItemList | WidgetKind::Tree | WidgetKind::TextEdit | WidgetKind::ScrollArea => n.hexpand = Some(true),
        WidgetKind::Button
        | WidgetKind::Badge
        | WidgetKind::Icon
        | WidgetKind::Switch
        | WidgetKind::Segmented
        | WidgetKind::ComboBox
        | WidgetKind::Spinner
        | WidgetKind::DatePicker => n.halign = Align::Start,
        WidgetKind::Dialog => n.padding = Edges { top: 16.0, right: 20.0, bottom: 16.0, left: 20.0 },
        WidgetKind::Popover => n.padding = Edges { top: 12.0, right: 12.0, bottom: 12.0, left: 12.0 },
        _ => {}
    }
    n
}

/// Une valeur d'iOS qui suit la taille du texte.
fn scaled(v: f64, scale: f64) -> f64 {
    v * scale
}

/// Hauteur d'une ligne de liste.
pub fn row_height(w: &Widget, scale: f64) -> f64 {
    let two = match w.kind {
        WidgetKind::Tree => w.tree_items().iter().any(|i| i.subtitle.is_some()),
        _ => w.list_items().iter().any(|i| i.subtitle.is_some()),
    };
    scaled(
        match (w.on("Compact"), two) {
            (true, false) => 36.0,
            (true, true) | (false, false) => 48.0,
            (false, true) => 60.0,
        },
        scale,
    )
}

/// Hauteur de l'en-tête d'une section repliable.
pub fn header_height(w: &Widget, scale: f64) -> f64 {
    scaled(if w.string("Subtitle").is_empty() { 48.0 } else { 64.0 }, scale)
}

/// Lignes d'un texte dans la largeur donnée ; `None` : une seule, coupée au
/// besoin par la page.
pub fn lines(w: &Widget, width: f64, scale: f64) -> Option<Vec<Vec<(usize, String)>>> {
    match w.kind {
        WidgetKind::Label if w.on("Wrap") && !w.on("Elided") => Some(wrap(&[(w.string("Text").into(), Font::of(w.text_style(TextStyle::Body), scale))], width)),
        WidgetKind::RichText => Some(wrap(&span_fonts(w.spans(), w.text_style(TextStyle::Body), scale), width)),
        _ => None,
    }
}

/// Hauteur de chaque ligne d'un texte riche : la plus haute de ses polices.
pub fn line_heights(w: &Widget, lines: &[Vec<(usize, String)>], scale: f64) -> Vec<f64> {
    let base = Font::of(w.text_style(TextStyle::Body), scale);
    let fonts = span_fonts(w.spans(), w.text_style(TextStyle::Body), scale);
    lines.iter().map(|l| l.iter().filter_map(|(i, _)| fonts.get(*i)).map(|f| f.1.line).fold(base.line, f64::max)).collect()
}

fn width(runs: &[(String, Font)], line: &[(usize, String)]) -> f64 {
    line.iter().map(|(i, t)| runs[*i].1.width(t)).sum()
}

/// Taille naturelle dans la place donnée.
pub fn measure(w: &Widget, room: Size, scale: f64) -> Size {
    let up = |w: f64, h: f64| Size::new((w - 0.01).ceil(), (h - 0.01).ceil());
    let line = |s: TextStyle| Font::of(s, scale);
    let text = w.string("Text");
    match w.kind {
        WidgetKind::Label => {
            let f = line(w.text_style(TextStyle::Body));
            if text.is_empty() {
                return Size::default();
            }
            match lines(w, room.w, scale) {
                Some(l) => {
                    let widest = l.iter().flatten().map(|(_, t)| f.width(t)).fold(0.0, f64::max);
                    up(widest, l.len() as f64 * f.line)
                }
                None if w.on("Elided") => up(0.0, f.line),
                None => up(f.width(text.split('\n').next().unwrap_or_default()).min(room.w), f.line),
            }
        }
        WidgetKind::RichText => {
            let runs = span_fonts(w.spans(), w.text_style(TextStyle::Body), scale);
            let l = wrap(&runs, room.w);
            let widest = l.iter().map(|l| width(&runs, l)).fold(0.0, f64::max);
            up(widest, line_heights(w, &l, scale).iter().sum())
        }
        WidgetKind::Badge => {
            let f = line(TextStyle::Caption);
            let s = up(f.width(text), f.line);
            Size::new((s.w + 16.0).max(s.h + 6.0), s.h + 6.0)
        }
        WidgetKind::Button => {
            let plain = matches!(w.button_style(), ButtonStyle::Flat | ButtonStyle::Link);
            let f = line(w.text_style(if plain { TextStyle::Body } else { TextStyle::Strong }));
            let icon = w.prop("Icon").map(|_| w.int("IconSize").map_or(17.0, f64::from));
            let bare = text.is_empty();
            let compact = w.on("Compact");
            let (v, h) = if compact { (4.0, 10.0) } else { (10.0, if bare { 10.0 } else { 16.0 }) };
            let min = if compact { 32.0 } else { 44.0 };
            let content = if bare { 0.0 } else { f.width(text) } + icon.unwrap_or(0.0) + if bare || icon.is_none() { 0.0 } else { 8.0 };
            let s = up(content + 2.0 * h, if bare { icon.unwrap_or(0.0) } else { f.line.max(icon.unwrap_or(0.0)) } + 2.0 * v);
            Size::new(s.w.max(min).min(room.w.max(min)), s.h.max(min))
        }
        WidgetKind::CheckBox => {
            let f = line(TextStyle::Body);
            let s = up(CHECK * scale + 10.0 + f.width(text) + 8.0, f.line + 16.0);
            Size::new(s.w.max(44.0).min(room.w.max(44.0)), s.h.max(44.0))
        }
        WidgetKind::ComboBox => {
            let f = line(TextStyle::Body);
            let items = w.items();
            let shown = w.selected_index().and_then(|i| items.get(i)).map_or("", String::as_str);
            // Le double chevron du système et ses marges : ce que le relevé
            // donne en plus du titre.
            let base = Font::of(TextStyle::Body, 1.0).width("Orange");
            let s = up(f.width(shown) + fixed("combo").w - base, f.line + 14.0);
            Size::new(s.w.max(44.0).min(room.w.max(44.0)), s.h.max(44.0))
        }
        WidgetKind::LineEdit | WidgetKind::PasswordField | WidgetKind::SearchField => Size::new(200.0, line(TextStyle::Body).line.ceil().max(44.0)),
        WidgetKind::TextEdit => Size::new(200.0, 96.0),
        WidgetKind::Slider => Size::new(120.0, fixed("slider").h),
        WidgetKind::ProgressBar => Size::new(120.0, fixed("progress").h),
        WidgetKind::Separator => Size::new(0.5, 0.5),
        WidgetKind::Switch => fixed("switch"),
        WidgetKind::Spinner => fixed("spinner"),
        WidgetKind::Segmented => {
            // Des segments égaux, à la largeur du plus long.
            let f = segment_font(scale);
            let items = w.items();
            let widest = |l: &[String], f: Font| l.iter().map(|t| f.width(t)).fold(0.0, f64::max);
            let known = ["Jour", "Semaine", "Mois"].map(String::from);
            let edge = fixed("segmented").w / 3.0 - widest(&known, segment_font(1.0));
            Size::new((items.len() as f64 * (widest(&items, f) + edge)).ceil(), fixed("segmented").h)
        }
        WidgetKind::DatePicker => {
            let s = fixed("date");
            Size::new((s.w * scale).ceil(), s.h.max((s.h * scale).ceil()))
        }
        WidgetKind::NumberField => Size::new(180.0, 44.0),
        WidgetKind::ItemList => Size::new(200.0, row_height(w, scale) * w.list_items().len() as f64),
        WidgetKind::Tree => Size::new(200.0, row_height(w, scale) * w.tree_lines().len() as f64),
        WidgetKind::Icon => {
            let side = if w.prop("Icon").is_some() { w.int("IconSize").unwrap_or(20) as f64 } else { 0.0 };
            Size::new(side, side)
        }
        WidgetKind::Image if w.has_class("cover") => Size::default(),
        WidgetKind::Image => {
            let Some(Prop::ImageData(Some(d))) = w.prop("ImageData") else { return Size::default() };
            let (iw, ih) = (d.width as f64, d.height as f64);
            let k = if iw > room.w { room.w / iw } else { 1.0 };
            Size::new(iw * k, ih * k)
        }
        WidgetKind::InfoBar => {
            let (strong, body) = (line(TextStyle::Strong), line(TextStyle::Body));
            let mut around = 32.0 + INFO_ICON + 12.0;
            if let Some(Prop::InfoAction(Some((_, label)))) = w.prop("InfoAction") {
                around += 12.0 + body.width(label);
            }
            if w.on("Closable") {
                around += 12.0 + INFO_ICON;
            }
            let title = w.string("Title");
            let text = if text.is_empty() { w.string("Subtitle") } else { text };
            let inner = (room.w.min(2000.0) - around).max(1.0);
            let of = |t: &str, f: Font| {
                if t.is_empty() {
                    return (0.0, 0.0);
                }
                let l = f.wrap(t, inner);
                (l.iter().map(|l| f.width(l)).fold(0.0, f64::max), l.len() as f64 * f.line)
            };
            let ((tw, th), (bw, bh)) = (of(title, strong), of(text, body));
            let gap = if th > 0.0 && bh > 0.0 { 2.0 } else { 0.0 };
            up(tw.max(bw) + around, (th + gap + bh).max(INFO_ICON) + 24.0)
        }
        _ => Size::default(),
    }
}

/// Côté du symbole d'une case à cocher.
const CHECK: f64 = 20.0;
/// Côté des symboles d'un bandeau.
const INFO_ICON: f64 = 20.0;

/// Police des segments : corps 13, demi-gras.
fn segment_font(scale: f64) -> Font {
    Font::of(TextStyle::Heading, 1.0).sized(13.0 * if scale > 1.0 { 1.0 } else { scale })
}
