//! Traduction du contrat NativeUI vers la bibliothèque Java, et retour.
//!
//! Une mutation devient un petit tableau JSON (`["set", 12, "Text", "Bonjour"]`)
//! accompagné, pour les images et les dessins, d'un bloc binaire. Rien ici ne
//! dépend de la JVM : tout se teste sur n'importe quel système. Le pendant
//! Java est dans `java/org/nativeui/Host.java` et `DrawOps.java`.

use std::path::PathBuf;

use nativeui_platform::*;
use serde_json::{json, Value};

/// Mutation encodée : le message et son bloc binaire éventuel.
#[derive(Clone, PartialEq, Debug)]
pub struct Encoded {
    pub json: String,
    pub blob: Option<Vec<u8>>,
}

pub fn encode(m: &Mutation) -> Encoded {
    let mut blob = None;
    let v = match m {
        Mutation::Create { id, kind } => {
            let (name, horizontal) = kind_name(*kind);
            json!(["create", id.0, name, horizontal])
        }
        Mutation::Set { id, prop } => {
            let (value, b) = prop_value(prop);
            blob = b;
            json!(["set", id.0, prop_key(prop), value])
        }
        Mutation::Insert {
            parent,
            child,
            index,
        } => json!(["insert", parent.0, child.0, index]),
        Mutation::Remove { parent, child } => json!(["remove", parent.0, child.0]),
        Mutation::Destroy { id } => json!(["destroy", id.0]),
        Mutation::Present { window } => json!(["present", window.0]),
        Mutation::Close { window } => json!(["close", window.0]),
    };
    Encoded {
        json: v.to_string(),
        blob,
    }
}

/// Type de widget et sens (les seuls types paramétrés le sont par leur
/// orientation).
fn kind_name(kind: WidgetKind) -> (String, bool) {
    match kind {
        WidgetKind::Box(o) => ("Box".into(), o == Orientation::Horizontal),
        WidgetKind::Splitter(o) => ("Splitter".into(), o == Orientation::Horizontal),
        k => (format!("{k:?}"), false),
    }
}

/// Nom de la propriété. `prop_name` formate la valeur entière : trop cher
/// pour les gros contenus, nommés ici.
fn prop_key(p: &Prop) -> String {
    match p {
        Prop::DrawOps(_) => "DrawOps".into(),
        Prop::ImageData(_) => "ImageData".into(),
        Prop::ListItems(_) => "ListItems".into(),
        Prop::ListItemsSplice { .. } => "ListItemsSplice".into(),
        Prop::TreeItems(_) => "TreeItems".into(),
        Prop::Text(_) => "Text".into(),
        p => prop_name(p),
    }
}

/// `0xAARRGGBB` signé, comme `android.graphics.Color`.
pub fn color(c: Color) -> i32 {
    i32::from_be_bytes([c.a, c.r, c.g, c.b])
}

fn opt_color(c: &Option<Color>) -> Value {
    c.map_or(Value::Null, |c| json!(color(c)))
}

fn icon(i: &Option<StandardIcon>) -> Value {
    i.map_or(Value::Null, |i| json!(i.name()))
}

fn margins(m: &Margins) -> Value {
    json!([m.top, m.right, m.bottom, m.left])
}

/// Raccourci normalisé (`"C+S+p"`), recomposé côté Java depuis `KeyEvent`.
fn shortcut(s: &Shortcut) -> String {
    let mut out = String::new();
    for (on, prefix) in [(s.primary, "C+"), (s.shift, "S+"), (s.alt, "A+")] {
        if on {
            out.push_str(prefix);
        }
    }
    out + &key_name(s.key)
}

fn key_name(k: Key) -> String {
    match k {
        Key::Char(c) => c.to_lowercase().collect(),
        Key::F(n) => format!("F{n}"),
        k => format!("{k:?}"),
    }
}

fn menu(m: &Menu) -> Value {
    let entries: Vec<Value> = m
        .entries
        .iter()
        .map(|e| match e {
            MenuEntry::Item(i) => json!({
                "id": i.id, "title": i.title, "enabled": i.enabled, "icon": icon(&i.icon),
                "checked": i.checked, "shortcut": i.shortcut.as_ref().map(shortcut),
            }),
            MenuEntry::Separator => Value::Null,
            MenuEntry::Submenu(m) => menu(m),
            other => {
                nativeui_platform::report_unhandled(nativeui_platform::Platform::Android, other);
                Value::Null
            }
        })
        .collect();
    json!({ "title": m.title, "entries": entries })
}

fn nav_item(i: &NavItem) -> Value {
    json!({
        "id": i.id, "title": i.title, "icon": icon(&i.icon), "badge": i.badge, "tint": opt_color(&i.tint),
        "subtitle": i.subtitle, "avatar": i.avatar, "menu": i.menu.as_ref().map(menu),
    })
}

fn list_items(items: &[ListItem]) -> Value {
    items
        .iter()
        .map(|i| {
            json!([
                i.title,
                i.subtitle,
                icon(&i.icon),
                i.indent,
                opt_color(&i.tint)
            ])
        })
        .collect()
}

fn tree_item(t: &TreeItem) -> Value {
    json!({
        "id": t.id, "parent": t.parent, "title": t.title, "subtitle": t.subtitle, "icon": icon(&t.icon),
        "badge": t.badge.as_ref().map(|(text, tone)| json!([text, format!("{tone:?}")])), "expanded": t.expanded,
    })
}

fn debug(v: impl std::fmt::Debug) -> Value {
    json!(format!("{v:?}"))
}

fn prop_value(p: &Prop) -> (Value, Option<Vec<u8>>) {
    let v = match p {
        Prop::Text(s)
        | Prop::Title(s)
        | Prop::Subtitle(s)
        | Prop::Placeholder(s)
        | Prop::Tooltip(s)
        | Prop::SelectedNavigation(s)
        | Prop::PageTitle(s)
        | Prop::SidebarTitle(s)
        | Prop::AccessibleName(s)
        | Prop::AccessibleDescription(s)
        | Prop::StyleClass(s) => json!(s),
        Prop::Icon(i) => json!(i.name()),
        Prop::IconSize(n)
        | Prop::Spacing(n)
        | Prop::RowSpacing(n)
        | Prop::ColumnSpacing(n)
        | Prop::SplitPosition(n)
        | Prop::CornerRadius(n)
        | Prop::MaxWidth(n) => json!(n),
        Prop::Value(v) | Prop::ScrollOffset(v) | Prop::Opacity(v) => json!(v),
        Prop::Checked(b)
        | Prop::Visible(b)
        | Prop::Enabled(b)
        | Prop::Homogeneous(b)
        | Prop::HExpand(b)
        | Prop::VExpand(b)
        | Prop::AnimatedChildren(b)
        | Prop::SidebarVisible(b)
        | Prop::Wrap(b)
        | Prop::Framed(b)
        | Prop::AccessibleHidden(b)
        | Prop::ReportTouch(b)
        | Prop::Compact(b)
        | Prop::AcceptDrops(b)
        | Prop::FollowEnd(b)
        | Prop::ReportViewport(b)
        | Prop::BackEnabled(b)
        | Prop::Expanded(b)
        | Prop::Closable(b)
        | Prop::Clickable(b)
        | Prop::Selectable(b) => json!(b),
        Prop::Margins(m) | Prop::Padding(m) => margins(m),
        Prop::HAlign(a) | Prop::VAlign(a) => debug(a),
        Prop::MinSize { width, height } | Prop::DefaultSize { width, height } => json!([width, height]),
        Prop::GridCell { row, column, row_span, column_span } => json!([row, column, row_span, column_span]),
        Prop::Navigation { items, footer } => {
            json!([items.iter().map(nav_item).collect::<Vec<_>>(), footer.iter().map(nav_item).collect::<Vec<_>>()])
        }
        Prop::ToolbarActions(a) => a
            .iter()
            .map(|a| json!({ "id": a.id, "title": a.title, "icon": icon(&a.icon), "primary": a.role == ActionRole::Primary, "enabled": a.enabled }))
            .collect(),
        Prop::Search(p) => json!(p),
        Prop::CurrentPage(i) => json!(i),
        Prop::MenuBar(m) => m.iter().map(menu).collect(),
        Prop::SplitKeep(k) => debug(k),
        Prop::Tabs(t) => t.iter().map(|t| json!({ "title": t.title, "icon": icon(&t.icon), "closable": t.closable, "modified": t.modified })).collect(),
        Prop::Items(i) => json!(i),
        Prop::ListItems(i) => list_items(i),
        Prop::ListItemsSplice { index, remove, insert } => json!([index, remove, list_items(insert)]),
        Prop::SelectedIndex(i) => json!(i),
        Prop::ImageData(None) => Value::Null,
        Prop::ImageData(Some(i)) => return (json!([i.width, i.height]), Some(premultiply(&i.rgba))),
        Prop::TextStyle(s) => debug(s),
        Prop::Tone(t) => debug(t),
        Prop::ButtonStyle(s) => debug(s),
        Prop::Material(m) => debug(m),
        Prop::Tint(c) | Prop::Foreground(c) | Prop::Background(c) => opt_color(c),
        Prop::DrawOps(ops) => return (Value::Null, Some(draw_ops(ops))),
        Prop::CanvasFont(f) => match &f.family {
            FontFamily::Monospace => json!(["", f.size]),
            FontFamily::Ui => json!(["ui", f.size]),
            FontFamily::Named(n) => json!([n, f.size]),
            _ => json!(["", f.size]),
        },
        Prop::Cursor(c) => debug(c),
        Prop::CapturedShortcuts(l) => l.iter().map(shortcut).collect(),
        Prop::CaretRect(x, y, w, h) => json!([x, y, w, h]),
        Prop::AccessibleRole(r) => debug(r),
        Prop::AccessibleLabelledBy(w) => json!(w.map(|w| w.0)),
        Prop::AccessibleState(s) => json!({
            "checked": s.checked, "expanded": s.expanded, "selected": s.selected,
            "busy": s.busy, "invalid": s.invalid, "required": s.required,
        }),
        Prop::Keyboard(k) => json!([format!("{:?}", k.input), format!("{:?}", k.return_key)]),
        Prop::Focus => Value::Null,
        Prop::PopupMenu { menu: m, x, y } => json!([menu(m), x, y]),
        Prop::WindowShortcuts(l) => l.iter().map(|(id, s)| json!([id, shortcut(s)])).collect(),
        Prop::StackTransition(t) => debug(t),
        Prop::Toast { text, tone } => json!([text, format!("{tone:?}")]),
        Prop::TreeItems(i) => i.iter().map(tree_item).collect(),
        Prop::SelectedItem(i) => json!(i),
        Prop::Range { min, max, step } => json!([min, max, step]),
        Prop::Digits(d) => json!(d),
        Prop::Date(d) => json!(d.map(|(y, m, d)| [y, m as i32, d as i32])),
        Prop::Translation { x, y } | Prop::Scale { x, y } | Prop::TransformOrigin { x, y } => json!([x, y]),
        Prop::ContextMenu(m) | Prop::ButtonMenu(m) => json!(m.as_ref().map(menu)),
        Prop::Owner(w) => json!(w.0),
        Prop::ContentButtons(b) => {
            b.iter().map(|b| json!({ "id": b.id, "label": b.label, "role": format!("{:?}", b.role), "enabled": b.enabled })).collect()
        }
        Prop::InfoAction(a) => json!(a),
        Prop::Border(b) => json!(b.map(|(c, w)| [color(c), w])),
        Prop::Spans(s) => s
            .iter()
            .map(|s| json!({ "text": s.text, "bold": s.bold, "italic": s.italic, "code": s.code, "strike": s.strike, "link": s.link }))
            .collect(),
    };
    (v, None)
}

/// `Bitmap.Config.ARGB_8888` attend des composantes prémultipliées.
fn premultiply(rgba: &[u8]) -> Vec<u8> {
    let mut out = rgba.to_vec();
    for p in out.chunks_exact_mut(4) {
        let a = p[3] as u16;
        if a != 255 {
            p[..3]
                .iter_mut()
                .for_each(|c| *c = ((*c as u16 * a + 127) / 255) as u8);
        }
    }
    out
}

// ── Dessins ─────────────────────────────────────────────────────────────

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn i32(&mut self, v: i32) {
        self.0.extend(v.to_be_bytes());
    }
    fn f32(&mut self, v: f64) {
        self.0.extend((v as f32).to_be_bytes());
    }
    fn floats(&mut self, v: &[f64]) {
        v.iter().for_each(|v| self.f32(*v));
    }
    fn str(&mut self, s: &str) {
        self.i32(s.len() as i32);
        self.0.extend(s.as_bytes());
    }
    fn path(&mut self, p: &Path) {
        self.i32(p.segs.len() as i32);
        for s in &p.segs {
            match s {
                PathSeg::MoveTo(p) => {
                    self.u8(0);
                    self.floats(&[p.x, p.y]);
                }
                PathSeg::LineTo(p) => {
                    self.u8(1);
                    self.floats(&[p.x, p.y]);
                }
                PathSeg::CubicTo(a, b, c) => {
                    self.u8(2);
                    self.floats(&[a.x, a.y, b.x, b.y, c.x, c.y]);
                }
                PathSeg::Close => self.u8(3),
            }
        }
    }
    fn paint(&mut self, p: &Paint) {
        match p {
            Paint::Solid(c) => {
                self.u8(0);
                self.i32(color(*c));
            }
            Paint::Linear { from, to, stops } => {
                self.u8(1);
                self.floats(&[from.x, from.y, to.x, to.y]);
                self.i32(stops.len() as i32);
                for (at, c) in stops {
                    self.f32(*at as f64);
                    self.i32(color(*c));
                }
            }
            other => {
                nativeui_platform::report_unhandled(nativeui_platform::Platform::Android, other)
            }
        }
    }
}

/// Gros-boutiste, comme `ByteBuffer` par défaut.
pub fn draw_ops(ops: &[DrawOp]) -> Vec<u8> {
    let mut w = Writer(Vec::with_capacity(ops.len() * 32));
    for op in ops {
        match op {
            DrawOp::Rect {
                x,
                y,
                width,
                height,
                color: c,
            } => {
                w.u8(1);
                w.floats(&[*x as f64, *y as f64, *width as f64, *height as f64]);
                w.i32(color(*c));
            }
            DrawOp::Text {
                x,
                y,
                text,
                color: c,
                bold,
                italic,
            } => {
                w.u8(2);
                w.floats(&[*x as f64, *y as f64]);
                w.i32(color(*c));
                w.u8(*bold as u8 | (*italic as u8) << 1);
                w.str(text);
            }
            DrawOp::Path { path, fill, stroke } => {
                w.u8(3);
                w.path(path);
                w.u8(fill.is_some() as u8);
                if let Some(p) = fill {
                    w.paint(p);
                }
                w.u8(stroke.is_some() as u8);
                if let Some(s) = stroke {
                    w.f32(s.width);
                    w.paint(&s.paint);
                    w.u8(s.cap as u8);
                    w.u8(s.join as u8);
                    w.i32(s.dash.len() as i32);
                    w.floats(&s.dash);
                }
            }
            DrawOp::TextAt {
                x,
                y,
                text,
                size,
                weight,
                color: c,
                align,
                baseline,
                tabular,
            } => {
                w.u8(4);
                w.floats(&[*x, *y, *size]);
                w.i32(color(*c));
                w.0.extend([*weight as u8, *align as u8, *baseline as u8, *tabular as u8]);
                w.str(text);
            }
            DrawOp::PushClip(r) => {
                w.u8(5);
                w.floats(&[r.x, r.y, r.width, r.height]);
            }
            DrawOp::PopClip => w.u8(6),
            other => {
                nativeui_platform::report_unhandled(nativeui_platform::Platform::Android, other)
            }
        }
    }
    w.0
}

/// Tracé d'une icône (boîte 256 × 256), au même format que les chemins des dessins.
pub fn icon_shape(name: &str) -> Option<Vec<u8>> {
    let icon = StandardIcon::from_name(name)?;
    let mut w = Writer(Vec::new());
    w.path(&icon.bundled_shape());
    Some(w.0)
}

// ── Événements ──────────────────────────────────────────────────────────

/// Lecture tolérante des arguments d'un événement.
struct Args<'a>(&'a [Value]);

impl Args<'_> {
    fn f(&self, i: usize) -> Option<f64> {
        self.0.get(i)?.as_f64()
    }
    fn f32(&self, i: usize) -> Option<f32> {
        self.f(i).map(|v| v as f32)
    }
    fn u(&self, i: usize) -> Option<u64> {
        self.0.get(i)?.as_u64()
    }
    fn index(&self, i: usize) -> Option<usize> {
        self.u(i).map(|v| v as usize)
    }
    fn b(&self, i: usize) -> Option<bool> {
        self.0.get(i)?.as_bool()
    }
    fn s(&self, i: usize) -> Option<&str> {
        self.0.get(i)?.as_str()
    }
}

fn key(name: &str) -> Option<Key> {
    // `+` sépare les parties d'un raccourci : illisible par `parse`.
    if name == "+" {
        Some(Key::Char('+'))
    } else {
        Shortcut::parse(name).map(|s| s.key)
    }
}

fn modifiers(bits: u64) -> Modifiers {
    Modifiers {
        primary: bits & 1 != 0,
        shift: bits & 2 != 0,
        alt: bits & 4 != 0,
    }
}

fn insets(a: &Args, at: usize) -> Option<Insets> {
    Some(Insets::new(
        a.f32(at)?,
        a.f32(at + 1)?,
        a.f32(at + 2)?,
        a.f32(at + 3)?,
    ))
}

/// Événement envoyé par Java : `["Nom", widget, arguments…]`. `None` si le
/// message est inconnu ou mal formé (bibliothèque Java d'une autre version).
pub fn decode_event(json: &str) -> Option<UiEvent> {
    let v: Value = serde_json::from_str(json).ok()?;
    let a = Args(v.as_array()?);
    let id = WidgetId(a.u(1)?);
    Some(match a.s(0)? {
        "Clicked" => UiEvent::Clicked(id),
        "TextChanged" => UiEvent::TextChanged(id, a.s(2)?.into()),
        "Activated" => UiEvent::Activated(id),
        "Toggled" => UiEvent::Toggled(id, a.b(2)?),
        "CloseRequested" => UiEvent::CloseRequested(id),
        "Resized" => UiEvent::Resized {
            window: id,
            width: a.f(2)?.round() as i32,
            height: a.f(3)?.round() as i32,
        },
        "NavigationSelected" => UiEvent::NavigationSelected(id, a.s(2)?.into()),
        "SidebarToggled" => UiEvent::SidebarToggled(id, a.b(2)?),
        "ActionTriggered" => UiEvent::ActionTriggered(id, a.s(2)?.into()),
        "SearchChanged" => UiEvent::SearchChanged(id, a.s(2)?.into()),
        "SelectionChanged" => UiEvent::SelectionChanged(id, a.index(2)),
        "SplitMoved" => UiEvent::SplitMoved(id, a.f(2)?.round() as i32),
        "TabCloseRequested" => UiEvent::TabCloseRequested(id, a.index(2)?),
        "ContextMenuRequested" => UiEvent::ContextMenuRequested {
            id,
            row: a.index(2),
            x: a.f32(3)?,
            y: a.f32(4)?,
        },
        "CanvasResized" => UiEvent::CanvasResized(id, a.f32(2)?, a.f32(3)?),
        "CanvasMetrics" => UiEvent::CanvasMetrics(
            id,
            CanvasMetrics {
                char_width: a.f32(2)?,
                line_height: a.f32(3)?,
                ascent: a.f32(4)?,
            },
        ),
        "CanvasAppearance" => UiEvent::CanvasAppearance(
            id,
            CanvasAppearance {
                dark: a.b(2)?,
                accent: argb(a.f(3)? as i32),
            },
        ),
        "Pointer" => UiEvent::Pointer(
            id,
            PointerEvent {
                phase: match a.s(2)? {
                    "Down" => PointerPhase::Down,
                    "Move" => PointerPhase::Move,
                    "Up" => PointerPhase::Up,
                    "Enter" => PointerPhase::Enter,
                    "Leave" => PointerPhase::Leave,
                    "Cancel" => PointerPhase::Cancel,
                    _ => return None,
                },
                x: a.f32(3)?,
                y: a.f32(4)?,
                button: match a.u(5)? {
                    0 => MouseButton::None,
                    1 => MouseButton::Primary,
                    2 => MouseButton::Middle,
                    _ => MouseButton::Secondary,
                },
                clicks: a.u(6)? as u8,
                modifiers: modifiers(a.u(7)?),
            },
        ),
        "Scroll" => UiEvent::Scroll(id, a.f32(2)?, a.f32(3)?),
        "KeyPressed" => UiEvent::KeyPressed(
            id,
            KeyEvent {
                key: key(a.s(2)?)?,
                modifiers: modifiers(a.u(3)?),
            },
        ),
        "TextInput" => UiEvent::TextInput(id, a.s(2)?.into()),
        "TextPreedit" => {
            let text = a.s(2)?.to_string();
            let cursor = text
                .char_indices()
                .nth(a.index(3)?)
                .map_or(text.len(), |(i, _)| i);
            UiEvent::TextPreedit(id, Preedit { text, cursor })
        }
        "FocusChanged" => UiEvent::FocusChanged(id, a.b(2)?),
        "ValueChanged" => UiEvent::ValueChanged(id, a.f(2)?),
        "DateChanged" => UiEvent::DateChanged(
            id,
            a.f(2)
                .and_then(|y| Some((y as i32, a.u(3)? as u32, a.u(4)? as u32))),
        ),
        "BackRequested" => UiEvent::BackRequested(id),
        "DialogResponse" => UiEvent::DialogResponse(id, a.s(2)?.into()),
        "TreeSelected" => UiEvent::TreeSelected(id, a.u(2)),
        "TreeActivated" => UiEvent::TreeActivated(id, a.u(2)?),
        "TreeExpanded" => UiEvent::TreeExpanded {
            id,
            item: a.u(2)?,
            expanded: a.b(3)?,
        },
        "Appearance" => UiEvent::Appearance(appearance(&v.as_array()?[2..])?),
        "ViewportChanged" => UiEvent::ViewportChanged {
            id,
            offset: a.f(2)?,
            height: a.f(3)?,
        },
        "Suspended" => UiEvent::Lifecycle(LifecycleEvent::ApplicationSuspended),
        "Resumed" => UiEvent::Lifecycle(LifecycleEvent::ApplicationResumed),
        "Closing" => UiEvent::Lifecycle(LifecycleEvent::ApplicationClosing),
        "WindowActivated" => UiEvent::Lifecycle(LifecycleEvent::WindowActivated(id, a.b(2)?)),
        "ScreenChanged" => UiEvent::ScreenChanged {
            window: id,
            metrics: ScreenMetrics {
                width: a.f32(2)?,
                height: a.f32(3)?,
                orientation: match a.u(4)? {
                    1 => ScreenOrientation::LandscapeLeft,
                    2 => ScreenOrientation::PortraitUpsideDown,
                    3 => ScreenOrientation::LandscapeRight,
                    _ => ScreenOrientation::Portrait,
                },
                safe_area: insets(&a, 5)?,
                keyboard: a.f32(9)?,
            },
        },
        "Touch" => UiEvent::Touch(
            id,
            TouchEvent {
                finger: a.u(2)?,
                phase: match a.u(3)? {
                    0 => TouchPhase::Began,
                    1 => TouchPhase::Moved,
                    2 => TouchPhase::Ended,
                    _ => TouchPhase::Cancelled,
                },
                x: a.f32(4)?,
                y: a.f32(5)?,
                time_ms: a.u(6)?,
            },
        ),
        _ => return None,
    })
}

pub fn argb(v: i32) -> Color {
    let [a, r, g, b] = v.to_be_bytes();
    Color::rgba(r, g, b, a)
}

/// `[sombre, accent, animations réduites, contraste élevé]`.
pub fn appearance(v: &[Value]) -> Option<Appearance> {
    let a = Args(v);
    Some(Appearance {
        dark: a.b(0)?,
        accent: a.f(1).map(|c| argb(c as i32)),
        reduced_motion: a.b(2)?,
        high_contrast: a.b(3)?,
    })
}

// ── Services ────────────────────────────────────────────────────────────

pub fn dialog(d: &Dialog) -> Value {
    json!({
        "title": d.title, "message": d.message,
        "buttons": d.buttons.iter().map(|b| json!([b.label, format!("{:?}", b.role)])).collect::<Vec<_>>(),
        "input": d.input.as_ref().map(|i| json!({ "text": i.text, "placeholder": i.placeholder, "selection": i.selection })),
    })
}

pub fn dialog_response(v: &Value) -> DialogResponse {
    DialogResponse {
        button: v[0].as_u64().map(|b| b as usize),
        text: v[1].as_str().unwrap_or_default().into(),
    }
}

pub fn paths(v: &Value) -> Vec<PathBuf> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str())
        .map(PathBuf::from)
        .collect()
}

pub fn permission_status(v: &Value) -> PermissionStatus {
    match v.as_str() {
        Some("Granted") => PermissionStatus::Granted,
        Some("Limited") => PermissionStatus::Limited,
        Some("Blocked") => PermissionStatus::Blocked,
        _ => PermissionStatus::Denied,
    }
}
