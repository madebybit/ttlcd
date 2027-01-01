//! Right panel: properties of the selected items, of the theme, and the sensor list.

use super::controls::{row, set, small, Item, Num, Set};
use super::editor::Editor;
use super::look::{self, btn, ic, icon, pal, Tone};
use crate::i18n::{sensor_text, t, t_dyn, tf};
use crate::theme::{Background, *};
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString, Window};

/// What can be added: kind, name and icon.
pub const ADDABLE: &[(&str, &str, &str)] = &[
    ("text", "Text", icon::TEXT),
    ("sensor", "Sensor", icon::SENSOR),
    ("clock", "Clock", icon::CLOCK),
    ("gauge", "Gauge", icon::GAUGE),
    ("bar", "Bar", icon::BAR),
    ("graph", "Graph", icon::GRAPH),
    ("image", "Image", icon::IMAGE),
    ("media", "GIF/Video", icon::FILM),
    ("rect", "Rectangle", icon::RECT),
    ("ellipse", "Circle", icon::ELLIPSE),
    ("line", "Line", icon::LINE),
];

pub const MEDIA_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif", "mp4", "mkv", "webm", "mov", "avi", "m4v", "wmv"];
pub const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif"];

pub fn new_widget(kind: &str, cx: f32, cy: f32) -> Widget {
    let accent = Color::rgba(41, 211, 255, 255);
    let (w, h, k) = match kind {
        "text" => (300.0, 60.0, WidgetKind::Text { text: t("Text").into(), style: TextStyle::default() }),
        "sensor" => (260.0, 90.0, WidgetKind::Sensor { sensor: "cpu.usage".into(), decimals: 0, show_unit: true, prefix: String::new(), suffix: String::new(), style: TextStyle { size: 64.0, ..Default::default() } }),
        "clock" => (360.0, 110.0, WidgetKind::Clock { format: "%H:%M".into(), style: TextStyle { size: 96.0, bold: true, ..Default::default() } }),
        "gauge" => (240.0, 240.0, WidgetKind::Gauge {
            sensor: "cpu.usage".into(),
            range: Range::default(),
            start_angle: -135.0,
            sweep: 270.0,
            thickness: 22.0,
            color: accent,
            color_end: None,
            track: Color::rgba(255, 255, 255, 35),
            round_caps: true,
            show_value: true,
            decimals: 0,
            show_unit: true,
            style: TextStyle { size: 56.0, ..Default::default() },
        }),
        "bar" => (400.0, 22.0, WidgetKind::Bar { sensor: "mem.usage".into(), range: Range::default(), vertical: false, color: accent, color_end: None, track: Color::rgba(255, 255, 255, 35), radius: 11.0 }),
        "graph" => (420.0, 140.0, WidgetKind::Graph { sensor: "cpu.usage".into(), range: Some(Range::default()), seconds: 120, color: accent, fill: Color::rgba(41, 211, 255, 50), line_width: 3.0, background: Color::rgba(0, 0, 0, 0) }),
        "image" => (300.0, 300.0, WidgetKind::Image { path: String::new(), fit: Fit::Contain, radius: 0.0 }),
        "media" => (300.0, 300.0, WidgetKind::Media { path: String::new(), fit: Fit::Cover, radius: 0.0 }),
        "rect" => (240.0, 160.0, WidgetKind::Shape { shape: ShapeKind::Rect, fill: Some(Color::rgba(255, 255, 255, 40)), stroke: None, stroke_width: 2.0, radius: 16.0 }),
        "ellipse" => (200.0, 200.0, WidgetKind::Shape { shape: ShapeKind::Ellipse, fill: None, stroke: Some(accent), stroke_width: 6.0, radius: 0.0 }),
        _ => (300.0, 8.0, WidgetKind::Shape { shape: ShapeKind::Line, fill: None, stroke: Some(Color::rgba(255, 255, 255, 120)), stroke_width: 4.0, radius: 0.0 }),
    };
    Widget { x: (cx - w / 2.0).round(), y: (cy - h / 2.0).round(), w, h, kind: k, ..Default::default() }
}

/// (format, example in English, example in Portuguese)
const CLOCK_PRESETS: &[(&str, &str, &str)] = &[
    ("%H:%M", "14:05", "14:05"),
    ("%H:%M:%S", "14:05:09", "14:05:09"),
    ("%I:%M %p", "02:05 PM", "02:05 PM"),
    ("%m/%d/%Y", "10/21/2026", "10/21/2026"),
    ("%d/%m/%Y", "21/10/2026", "21/10/2026"),
    ("%a, %b %d", "Wed, Oct 21", "qua, out 21"),
    ("%a, %d de %b", "Wed, 21 de Oct", "qua, 21 de out"),
    ("%A", "Wednesday", "quarta-feira"),
    ("%B %d, %Y", "October 21, 2026", "outubro 21, 2026"),
    ("%d de %B de %Y", "21 de October de 2026", "21 de outubro de 2026"),
    ("%S", "seconds", "segundos"),
];

/// Setter for something of widget `id`.
fn put<T: 'static>(id: u64, f: impl Fn(&mut Widget, T) + 'static) -> Set<T> {
    set(move |e: &mut Editor, v, cx| e.edit_widget(id, cx, |w| f(w, v)))
}
/// Setter for the text style of widget `id`.
fn style<T: 'static>(id: u64, f: impl Fn(&mut TextStyle, T) + 'static) -> Set<T> {
    put(id, move |w, v| {
        if let Some(s) = w.kind.style_mut() {
            f(s, v)
        }
    })
}
/// Setter for one field of a widget kind, with an optional conversion.
macro_rules! k {
    ($id:expr, $($kind:ident)|+ . $f:ident) => {
        put($id, |w, v| if let $(WidgetKind::$kind { $f, .. })|+ = &mut w.kind { *$f = v })
    };
    ($id:expr, $($kind:ident)|+ . $f:ident, $conv:expr) => {
        put($id, |w, v| if let $(WidgetKind::$kind { $f, .. })|+ = &mut w.kind { *$f = ($conv)(v) })
    };
}

const PLACE: Num = Num::new(-2000., 4000., 1.).dec(1);
const SIDE: Num = Num::new(1., 4000., 1.).dec(1);
const DECIMALS: Num = Num::new(0., 3., 0.05);
const VALUE: Num = Num::new(-1e6, 1e6, 0.5).dec(2);
const ANGLE: Num = Num::new(-360., 360., 1.).suf("°");
const CORNER: Num = Num::new(0., 1000., 0.5).dec(1);
const PERCENT: Num = Num::new(0., 100., 1.).suf("%");

const FITS: [(Fit, &str); 3] = [(Fit::Cover, "Cover"), (Fit::Contain, "Contain"), (Fit::Stretch, "Stretch")];
const SHAPES: [(ShapeKind, &str); 3] = [(ShapeKind::Rect, "Rectangle"), (ShapeKind::Ellipse, "Ellipse"), (ShapeKind::Line, "Line")];
const ALIGNS: [Align; 3] = [Align::Left, Align::Center, Align::Right];
const VALIGNS: [VAlign; 3] = [VAlign::Top, VAlign::Middle, VAlign::Bottom];
const HOT: Color = Color([255, 70, 70, 255]);

type W<'a> = &'a mut Window;
type Cx<'a, 'b> = &'a mut Context<'b, Editor>;

fn error_box(text: String) -> AnyElement {
    div()
        .flex()
        .gap(px(8.))
        .p(px(10.))
        .rounded(px(11.))
        .bg(pal::bad().opacity(0.12))
        .text_size(px(12.))
        .text_color(pal::bad())
        .child(ic(icon::WARN, 15., pal::bad()).mt(px(1.)))
        .child(div().flex_1().min_w_0().child(text))
        .into_any_element()
}

impl Editor {
    pub fn draw_right(&mut self, w: W, cx: Cx) -> AnyElement {
        let body = match self.sel[..] {
            [] => self.nothing_selected(w, cx),
            [id] => self.widget_props(id, w, cx),
            _ => self.several(cx),
        };
        look::card().size_full().children(body).into_any_element()
    }

    fn scroll(id: &'static str, body: Vec<AnyElement>) -> AnyElement {
        div().id(id).flex().flex_col().flex_1().min_h_0().gap(px(8.)).p(px(10.)).overflow_y_scroll().children(body).into_any_element()
    }

    fn several(&mut self, cx: Cx) -> Vec<AnyElement> {
        let icons = [
            (icon::AL_LEFT, t("Left")),
            (icon::AL_CENTER, t("Horizontal center")),
            (icon::AL_RIGHT, t("Right")),
            (icon::AL_TOP, t("Top")),
            (icon::AL_MIDDLE, t("Vertical center")),
            (icon::AL_BOTTOM, t("Bottom")),
        ];
        let tools = icons.iter().enumerate().map(|(i, (p, hint))| self.tool(("al", i), p, hint, false, cx, move |e, _, cx| e.align_selection(i, cx))).collect::<Vec<_>>();
        vec![
            div().px(px(14.)).pt(px(14.)).child(look::title(tf("{} items selected", &[&self.sel.len()]))).into_any_element(),
            div().px(px(14.)).pt(px(6.)).child(look::note(t("Drag on the canvas to move them together; right-click for order, lock, duplicate."))).into_any_element(),
            Self::scroll("several", vec![self.section("Align", vec![div().flex().justify_between().children(tools).into_any_element()], cx)]),
        ]
    }

    // ---------- one widget ----------
    fn widget_props(&mut self, id: u64, w: W, cx: Cx) -> Vec<AnyElement> {
        let Some(wid) = self.theme.get(id).cloned() else { return vec![] };
        let name = self.text("w:name", &wid.name, "", 1, put(id, |w, v| w.name = v), w, cx);
        let head = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .pt(px(12.))
            .pb(px(2.))
            .child(
                div()
                    .id("kind")
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(34.))
                    .rounded(px(10.))
                    .bg(pal::accent().opacity(0.14))
                    .child(ic(look::kind_icon(wid.kind.type_name()), 18., pal::accent()))
                    .tooltip(look::tip(t(wid.kind.type_name()))),
            )
            .child(div().flex_1().min_w_0().child(name))
            .child(self.tool("close", icon::CLOSE, t("Deselect (Esc)"), false, cx, |e, _, _| e.select(vec![])));
        let mut body = vec![];
        if let Some(e) = self.engine.errors.lock().unwrap().get(&id) {
            body.push(error_box(t_dyn(e)));
        }
        let content = self.content(&wid, w, cx);
        body.push(self.section("Content", content, cx));
        let mut kind = wid.kind.clone();
        let shows_text = !matches!(kind, WidgetKind::Gauge { show_value: false, .. });
        if let Some(s) = kind.style_mut().filter(|_| shows_text) {
            let text = self.text_style(id, s, w, cx);
            body.push(self.section("Text style", text, cx));
        }
        let pos = self.place(&wid, w, cx);
        body.push(self.section("Position and size", pos, cx));
        if let Some(s) = kind.style_mut().filter(|_| shows_text) {
            let effects = self.effects(id, s, w, cx);
            body.push(self.section("Effects", effects, cx));
        }
        vec![head.into_any_element(), Self::scroll("props", body)]
    }

    fn place(&mut self, wid: &Widget, w: W, cx: Cx) -> Vec<AnyElement> {
        let id = wid.id;
        let xy = vec![self.number("w:x", wid.x, PLACE.pre("X  "), put(id, |w, v| w.x = v), w, cx), self.number("w:y", wid.y, PLACE.pre("Y  "), put(id, |w, v| w.y = v), w, cx)];
        let wh = vec![self.number("w:w", wid.w, SIDE, put(id, |w, v| w.w = v), w, cx), small("×"), self.number("w:h", wid.h, SIDE, put(id, |w, v| w.h = v), w, cx)];
        let rot = self.slider("w:rot", wid.rotation, Num::new(-180., 180., 1.).dec(1).suf("°"), put(id, |w, v| w.rotation = v), w, cx);
        let opa = self.slider("w:opa", wid.opacity * 100., PERCENT, put(id, |w, v: f32| w.opacity = v / 100.), w, cx);
        let icons = [
            (icon::AL_LEFT, t("Left")),
            (icon::AL_CENTER, t("Horizontal center")),
            (icon::AL_RIGHT, t("Right")),
            (icon::AL_TOP, t("Top")),
            (icon::AL_MIDDLE, t("Vertical center")),
            (icon::AL_BOTTOM, t("Bottom")),
        ];
        let mut tools: Vec<AnyElement> = icons
            .iter()
            .enumerate()
            .map(|(i, (p, hint))| {
                self.tool(("al", i), p, hint, false, cx, move |e, _, cx| {
                    let (cw, ch) = (e.theme.width as f32, e.theme.height as f32);
                    e.edit_widget(id, cx, |w| super::editor::align(w, i, (0., 0., cw, ch)))
                })
            })
            .collect();
        tools.push(self.tool("full", icon::FIT, t("Full screen"), false, cx, move |e, _, cx| {
            let (cw, ch) = (e.theme.width as f32, e.theme.height as f32);
            e.edit_widget(id, cx, |w| (w.x, w.y, w.w, w.h) = (0., 0., cw, ch))
        }));
        vec![
            row(t("Position"), xy).into_any_element(),
            row(t("Size"), wh).into_any_element(),
            row(t("Rotation"), rot).into_any_element(),
            row(t("Opacity"), opa).into_any_element(),
            div().flex().justify_between().pt(px(4.)).children(tools).into_any_element(),
        ]
    }

    /// Searchable list of sensors with their values right now.
    fn sensor_list(&mut self, id: &'static str, sensor: &str, set_to: Set<String>, w: W, cx: Cx) -> AnyElement {
        let snap = self.hub.snapshot();
        let shown = match snap.get(sensor) {
            Some(r) => format!("{}   {:.1} {}", sensor_text(&r.label), r.value, r.unit),
            None if sensor.is_empty() => t("choose sensor").into(),
            None => tf("{} (no reading)", &[&sensor]),
        };
        let items = move |_: &Editor| {
            let item = |id: &String| {
                let r = snap.map.get(id)?;
                Some(Item { value: r.id.clone(), text: sensor_text(&r.label), extra: format!("{:.1} {}", r.value, r.unit), group: sensor_text(&r.group) })
            };
            snap.order.iter().filter_map(item).collect()
        };
        self.list(id, shown, items, sensor, set_to, w, cx)
    }
    fn sensor_row(&mut self, id: u64, sensor: &str, w: W, cx: Cx) -> AnyElement {
        let l = self.sensor_list("w:sensor", sensor, k!(id, Sensor | Gauge | Bar | Graph.sensor), w, cx);
        row(t("Sensor"), vec![l]).into_any_element()
    }
    fn range_row(&mut self, id: u64, r: &Range, w: W, cx: Cx) -> AnyElement {
        fn of(w: &mut Widget) -> Option<&mut Range> {
            match &mut w.kind {
                WidgetKind::Gauge { range, .. } | WidgetKind::Bar { range, .. } => Some(range),
                WidgetKind::Graph { range, .. } => range.as_mut(),
                _ => None,
            }
        }
        let min = put(id, |w, v: f32| if let Some(r) = of(w) { r.min = v as f64 });
        let max = put(id, |w, v: f32| if let Some(r) = of(w) { r.max = v as f64 });
        let a = self.number("w:min", r.min as f32, VALUE.pre(t("min ")), min, w, cx);
        let b = self.number("w:max", r.max as f32, VALUE.pre(t("max ")), max, w, cx);
        row(t("Range"), vec![a, b]).into_any_element()
    }
    fn fit_row(&mut self, fit: Fit, set_to: Set<Fit>, cx: Cx) -> AnyElement {
        let names = FITS.map(|f| (None, t(f.1)));
        let c = self.choice("fit", &names, FITS.iter().position(|f| f.0 == fit).unwrap_or(0), set(move |e, i: usize, cx| set_to(e, FITS[i].0, cx)), cx);
        row(t("Fit"), vec![c]).into_any_element()
    }
    /// Name of a media file and the button that picks another.
    fn file_row(&mut self, path: &str, only_images: bool, set_to: Set<String>, cx: Cx) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(if path.is_empty() { pal::faint() } else { pal::text() }).child(if path.is_empty() { t("no file").to_string() } else { path.to_string() }))
            .child(btn("pick", Some(icon::FOLDER), t("Choose…"), Tone::Plain).on_click(cx.listener(move |e, _, _, cx| {
                let s = set_to.clone();
                e.pick_media(only_images, cx, move |e, name, cx| s(e, name, cx))
            })))
            .into_any_element()
    }

    fn content(&mut self, wid: &Widget, w: W, cx: Cx) -> Vec<AnyElement> {
        let id = wid.id;
        let mut b: Vec<AnyElement> = vec![];
        match &wid.kind {
            WidgetKind::Text { text, .. } => {
                b.push(self.text("w:text", text, "", 3, k!(id, Text.text), w, cx).into_any_element());
                let insert = put(id, |w, v: String| if let WidgetKind::Text { text, .. } = &mut w.kind { text.push_str(&format!("{{{v}:u}}")) });
                // the text box follows the theme only while it is not in use
                let snap = self.hub.snapshot();
                let items = move |_: &Editor| {
                    let item = |id: &String| snap.map.get(id).map(|r| Item { value: r.id.clone(), text: sensor_text(&r.label), extra: format!("{:.1} {}", r.value, r.unit), group: sensor_text(&r.group) });
                    snap.order.iter().filter_map(item).collect()
                };
                b.push(self.list("w:insert", t("Insert a sensor").into(), items, "", insert, w, cx));
                b.push(look::note(t("{cpu.temp} value · {cpu.temp:1u} 1 decimal + unit · {time:%H:%M}")).into_any_element());
            }
            WidgetKind::Sensor { sensor, decimals, show_unit, prefix, suffix, .. } => {
                b.push(self.sensor_row(id, sensor, w, cx));
                let n = self.number("w:dec", *decimals as f32, DECIMALS, k!(id, Sensor.decimals, |v: f32| v as u8), w, cx);
                let u = self.toggle("unit", t("unit"), *show_unit, k!(id, Sensor.show_unit), cx);
                b.push(row(t("Decimals"), vec![n, u]).into_any_element());
                let p = self.text("w:prefix", prefix, t("before"), 1, k!(id, Sensor.prefix), w, cx).into_any_element();
                let s = self.text("w:suffix", suffix, t("after"), 1, k!(id, Sensor.suffix), w, cx).into_any_element();
                b.push(row(t("Extra text"), vec![p, s]).into_any_element());
            }
            WidgetKind::Clock { format, .. } => {
                let ex = |p: &(&str, &str, &str)| if crate::i18n::is_pt() { p.2 } else { p.1 }.to_string();
                let now = CLOCK_PRESETS.iter().find(|p| p.0 == format).map(ex).unwrap_or(t("custom").into());
                let items = move |_: &Editor| CLOCK_PRESETS.iter().map(|p| Item::new(p.0, ex(p))).collect();
                // replaces the format box's text as well
                let choose = set(move |e: &mut Editor, v: String, cx| {
                    e.fields.remove("w:format");
                    k!(id, Clock.format)(e, v, cx)
                });
                let l = self.list("w:preset", now, items, format, choose, w, cx);
                b.push(row(t("Show"), vec![l]).into_any_element());
                let f = self.text("w:format", format, "%H:%M", 1, k!(id, Clock.format), w, cx).into_any_element();
                b.push(row(t("Format"), vec![f]).into_any_element());
                b.push(look::note(t("%H hour · %M min · %S sec · %d day · %m month · %Y year · %a/%A weekday · %b/%B month name")).into_any_element());
            }
            WidgetKind::Gauge { sensor, range, start_angle, sweep, thickness, color, color_end, track, round_caps, show_value, decimals, show_unit, .. } => {
                b.push(self.sensor_row(id, sensor, w, cx));
                b.push(self.range_row(id, range, w, cx));
                let s = self.number("w:start", *start_angle, ANGLE.pre(t("start ")), k!(id, Gauge.start_angle), w, cx);
                let e = self.number("w:sweep", *sweep, ANGLE.pre(t("sweep ")), k!(id, Gauge.sweep), w, cx);
                b.push(row(t("Arc"), vec![s, e]).into_any_element());
                let n = self.number("w:thick", *thickness, Num::new(1., 300., 0.5).dec(1), k!(id, Gauge.thickness), w, cx);
                let r = self.toggle("caps", t("Round ends"), *round_caps, k!(id, Gauge.round_caps), cx);
                b.push(row(t("Thickness"), vec![n]).into_any_element());
                b.push(r);
                let a = self.color("w:color", *color, k!(id, Gauge.color), w, cx);
                let t2 = self.color("w:track", *track, k!(id, Gauge.track), w, cx);
                b.push(row(t("Colors"), vec![a, small(t("track")), t2]).into_any_element());
                b.push(self.opt_color("w:end", t("Color at maximum (gradient)"), *color_end, HOT, k!(id, Gauge.color_end), w, cx));
                let v = self.toggle("value", t("Show the value"), *show_value, k!(id, Gauge.show_value), cx);
                b.push(v);
                if *show_value {
                    let n = self.number("w:dec", *decimals as f32, DECIMALS, k!(id, Gauge.decimals, |v: f32| v as u8), w, cx);
                    let u = self.toggle("unit", t("unit"), *show_unit, k!(id, Gauge.show_unit), cx);
                    b.push(row(t("Decimals"), vec![n, u]).into_any_element());
                }
            }
            WidgetKind::Bar { sensor, range, vertical, color, color_end, track, radius } => {
                b.push(self.sensor_row(id, sensor, w, cx));
                b.push(self.range_row(id, range, w, cx));
                let dir = self.choice("dir", &[(None, t("Horizontal")), (None, t("Vertical"))], *vertical as usize, k!(id, Bar.vertical, |i: usize| i == 1), cx);
                b.push(row(t("Direction"), vec![dir]).into_any_element());
                let r = self.number("w:radius", *radius, CORNER, k!(id, Bar.radius), w, cx);
                b.push(row(t("Corners"), vec![r]).into_any_element());
                let a = self.color("w:color", *color, k!(id, Bar.color), w, cx);
                let t2 = self.color("w:track", *track, k!(id, Bar.track), w, cx);
                b.push(row(t("Colors"), vec![a, small(t("track")), t2]).into_any_element());
                b.push(self.opt_color("w:end", t("Color at maximum (gradient)"), *color_end, HOT, k!(id, Bar.color_end), w, cx));
            }
            WidgetKind::Graph { sensor, range, seconds, color, fill, line_width, background } => {
                b.push(self.sensor_row(id, sensor, w, cx));
                let auto = self.toggle("auto", t("automatic"), range.is_none(), k!(id, Graph.range, |on: bool| (!on).then(Range::default)), cx);
                b.push(row(t("Scale"), vec![auto]).into_any_element());
                if let Some(r) = range {
                    b.push(self.range_row(id, r, w, cx));
                }
                let n = self.slider("w:secs", *seconds as f32, Num::new(10., 600., 1.).suf(" s"), k!(id, Graph.seconds, |v: f32| v as u32), w, cx);
                b.push(row(t("Window"), n).into_any_element());
                let a = self.color("w:color", *color, k!(id, Graph.color), w, cx);
                let n = self.number("w:line", *line_width, Num::new(0.5, 30., 0.1).dec(1), k!(id, Graph.line_width), w, cx);
                b.push(row(t("Line"), vec![a, n]).into_any_element());
                let f = self.color("w:fill", *fill, k!(id, Graph.fill), w, cx);
                let g = self.color("w:back", *background, k!(id, Graph.background), w, cx);
                b.push(row(t("Fill"), vec![f, small(t("background")), g]).into_any_element());
            }
            WidgetKind::Image { path, fit, radius } | WidgetKind::Media { path, fit, radius } => {
                b.push(self.file_row(path, false, k!(id, Image | Media.path), cx));
                b.push(self.fit_row(*fit, k!(id, Image | Media.fit), cx));
                let r = self.number("w:radius", *radius, CORNER, k!(id, Image | Media.radius), w, cx);
                b.push(row(t("Corners"), vec![r]).into_any_element());
                b.push(look::note(t("GIFs and videos (mp4, mkv, webm…) animate; video uses ffmpeg.")).into_any_element());
            }
            WidgetKind::Shape { shape, fill, stroke, stroke_width, radius } => {
                let names = SHAPES.map(|s| (None, t(s.1)));
                let s = self.choice("shape", &names, SHAPES.iter().position(|s| s.0 == *shape).unwrap_or(0), k!(id, Shape.shape, |i: usize| SHAPES[i].0), cx);
                b.push(s);
                b.push(self.opt_color("w:fill", t("Fill color"), *fill, Color([255, 255, 255, 60]), k!(id, Shape.fill), w, cx));
                b.push(self.opt_color("w:stroke", t("Border"), *stroke, Color::WHITE, k!(id, Shape.stroke), w, cx));
                let n = self.number("w:thick", *stroke_width, Num::new(0., 200., 0.2).dec(1), k!(id, Shape.stroke_width), w, cx);
                b.push(row(t("Thickness"), vec![n]).into_any_element());
                if *shape == ShapeKind::Rect {
                    let r = self.number("w:radius", *radius, CORNER, k!(id, Shape.radius), w, cx);
                    b.push(row(t("Corners"), vec![r]).into_any_element());
                }
            }
        }
        b
    }

    fn text_style(&mut self, id: u64, s: &TextStyle, w: W, cx: Cx) -> Vec<AnyElement> {
        let fonts = |e: &Editor| e.fonts.iter().map(|f| Item::new(f.value.clone(), f.name.clone())).collect();
        let font = self.list("w:font", super::fonts::font_label(&s.font), fonts, &s.font, style(id, |s, v| s.font = v), w, cx);
        let file = self.tool("fontfile", icon::FOLDER, t("Choose a font file"), false, cx, move |e, _, cx| {
            e.pick_file(
                || rfd::FileDialog::new().add_filter(t("Fonts"), &["ttf", "otf"]).pick_file(),
                cx,
                move |e, p, cx| style(id, |s, v| s.font = v)(e, p.to_string_lossy().to_string(), cx),
            )
        });
        let size = self.number("w:size", s.size, Num::new(4., 600., 0.5).dec(1), style(id, |s, v| s.size = v), w, cx);
        let color = self.color("w:tcolor", s.color, style(id, |s, v| s.color = v), w, cx);
        let on = s.bold;
        let bold = div()
            .id("bold")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(30.))
            .rounded(px(9.))
            .border_1()
            .border_color(pal::line())
            .bg(if on { pal::accent().opacity(0.18) } else { pal::field() })
            .text_color(if on { pal::accent() } else { pal::dim() })
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .child("B")
            .tooltip(look::tip(t("Bold")))
            .on_click(cx.listener(move |e, _, _, cx| style(id, |s, v| s.bold = v)(e, !on, cx)))
            .into_any_element();
        let h = [(Some(icon::TX_LEFT), t("Left")), (Some(icon::TX_CENTER), t("Horizontal center")), (Some(icon::TX_RIGHT), t("Right"))];
        let v = [(Some(icon::AL_TOP), t("Top")), (Some(icon::AL_MIDDLE), t("Vertical center")), (Some(icon::AL_BOTTOM), t("Bottom"))];
        let h = self.choice("halign", &h, ALIGNS.iter().position(|a| *a == s.align).unwrap_or(1), style(id, |s, i: usize| s.align = ALIGNS[i]), cx);
        let v = self.choice("valign", &v, VALIGNS.iter().position(|a| *a == s.valign).unwrap_or(1), style(id, |s, i: usize| s.valign = VALIGNS[i]), cx);
        let ls = self.number("w:spacing", s.letter_spacing, Num::new(-20., 100., 0.2).dec(1), style(id, |s, v| s.letter_spacing = v), w, cx);
        let lh = self.number("w:lineh", s.line_height, Num::new(0.5, 3., 0.01).dec(2), style(id, |s, v| s.line_height = v), w, cx);
        vec![
            row(t("Font"), vec![font, file]).into_any_element(),
            row(t("Font size"), vec![size, bold, color]).into_any_element(),
            row(t("Alignment"), vec![h, v]).into_any_element(),
            row(t("Spacing"), vec![ls, small(t("line")), lh]).into_any_element(),
        ]
    }

    fn effects(&mut self, id: u64, s: &TextStyle, w: W, cx: Cx) -> Vec<AnyElement> {
        fn sh<T: 'static>(id: u64, f: impl Fn(&mut Shadow, T) + 'static) -> Set<T> {
            style(id, move |s, v| if let Some(x) = &mut s.shadow { f(x, v) })
        }
        const OFF: Num = Num::new(-50., 50., 0.2).dec(1);
        let mut b = vec![];
        let on = self.toggle("shadow", t("Shadow"), s.shadow.is_some(), style(id, |s, on: bool| s.shadow = on.then(Shadow::default)), cx);
        let col = s.shadow.as_ref().map(|x| self.color("w:shcolor", x.color, sh(id, |s, v| s.color = v), w, cx));
        b.push(div().flex().justify_between().child(on).children(col).into_any_element());
        if let Some(x) = &s.shadow {
            let dx = self.number("w:shx", x.dx, OFF.pre("X  "), sh(id, |s, v| s.dx = v), w, cx);
            let dy = self.number("w:shy", x.dy, OFF.pre("Y  "), sh(id, |s, v| s.dy = v), w, cx);
            b.push(row(t("Offset"), vec![dx, dy]).into_any_element());
            let n = self.slider("w:shblur", x.blur, Num::new(0., 30., 0.1).dec(1), sh(id, |s, v| s.blur = v), w, cx);
            b.push(row(t("Blur"), n).into_any_element());
        }
        let on = self.toggle("outline", t("Outline"), s.outline.is_some(), style(id, |s, on: bool| s.outline = on.then_some((Color::BLACK, 2.))), cx);
        let col = s.outline.map(|x| self.color("w:olcolor", x.0, style(id, |s, v| if let Some(o) = &mut s.outline { o.0 = v }), w, cx));
        b.push(div().flex().justify_between().child(on).children(col).into_any_element());
        if let Some(x) = s.outline {
            let n = self.slider("w:olwidth", x.1, Num::new(0.5, 20., 0.1).dec(1), style(id, |s, v| if let Some(o) = &mut s.outline { o.1 = v }), w, cx);
            b.push(row(t("Thickness"), n).into_any_element());
        }
        b
    }

    // ---------- nothing selected: the theme and the sensors ----------
    fn nothing_selected(&mut self, w: W, cx: Cx) -> Vec<AnyElement> {
        let tab = |on: bool, id: &'static str, icon: &'static str, text: &'static str| {
            let fg = if on { pal::text() } else { pal::dim() };
            div()
                .id(id)
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(7.))
                .h(px(32.))
                .rounded(px(10.))
                .text_size(px(13.))
                .text_color(fg)
                .cursor_pointer()
                .map(|d| if on { d.bg(pal::press()).font_weight(FontWeight::SEMIBOLD) } else { d.hover(|s| s.bg(pal::field())) })
                .child(ic(icon, 15., if on { pal::accent() } else { fg }))
                .child(text)
        };
        let on = self.sensors_tab;
        let pick = |on: bool| {
            move |e: &mut Editor, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Editor>| {
                e.sensors_tab = on;
                cx.notify();
            }
        };
        let tabs = div().flex().gap(px(4.)).m(px(10.)).mb(px(0.)).p(px(3.)).rounded(px(13.)).bg(pal::field()).child(tab(!on, "t-theme", icon::PALETTE, t("Theme")).on_click(cx.listener(pick(false)))).child(tab(on, "t-sensors", icon::PULSE, t("Sensors")).on_click(cx.listener(pick(true))));
        let body = if on { self.sensors_tab(w, cx) } else { self.theme_tab(w, cx) };
        std::iter::once(tabs.into_any_element()).chain(body).collect()
    }

    fn theme_tab(&mut self, w: W, cx: Cx) -> Vec<AnyElement> {
        let th = self.theme.clone();
        let mut body = vec![];
        if let Some(e) = self.engine.errors.lock().unwrap().get(&0) {
            body.push(error_box(tf("background: {}", &[&t_dyn(e)])));
        }
        let name = self.text("t:name", &th.name, "", 1, set(|e, v, cx| e.edit(cx, |t| t.name = v)), w, cx).into_any_element();
        let fps = self.slider("t:fps", th.fps as f32, Num::new(1., 60., 0.3).suf(" fps"), set(|e, v: f32, cx| e.edit(cx, |t| t.fps = v as u32)), w, cx);
        let general = vec![row(t("Name"), vec![name]).into_any_element(), row(t("Animation"), fps).into_any_element(), look::note(t("used with GIF/video; 60 reduces tearing on the panel")).into_any_element()];
        body.push(self.section("General", general, cx));
        let kind = match &th.background {
            Background::Color { .. } => 0,
            Background::Gradient { .. } => 1,
            Background::Image { .. } => 2,
            Background::Media { .. } => 3,
        };
        let change = set(move |e: &mut Editor, i: usize, cx| {
            if i == kind {
                return;
            }
            e.edit(cx, |t| {
                t.background = match i {
                    0 => Background::Color { color: Color::rgba(5, 7, 13, 255) },
                    1 => Background::Gradient { from: Color::rgba(20, 24, 60, 255), to: Color::rgba(0, 0, 0, 255), angle: 0. },
                    2 => Background::Image { path: String::new(), fit: Fit::Cover },
                    _ => Background::Media { path: String::new(), fit: Fit::Cover },
                }
            })
        });
        let mut b = vec![self.choice("bg", &[(None, t("Color")), (None, t("Gradient")), (None, t("Image")), (None, t("GIF/Video"))], kind, change, cx)];
        match th.background {
            Background::Color { color } => {
                let s = set(|e: &mut Editor, v, cx| e.edit(cx, |t| if let Background::Color { color } = &mut t.background { *color = v }));
                let x = self.color("t:color", color, s, w, cx);
                b.push(row(t("Color"), vec![x]).into_any_element());
            }
            Background::Gradient { from, to, angle } => {
                let s = set(|e: &mut Editor, v, cx| e.edit(cx, |t| if let Background::Gradient { from, .. } = &mut t.background { *from = v }));
                let x = self.color("t:from", from, s, w, cx);
                let s = set(|e: &mut Editor, v, cx| e.edit(cx, |t| if let Background::Gradient { to, .. } = &mut t.background { *to = v }));
                let y = self.color("t:to", to, s, w, cx);
                b.push(row(t("Colors"), vec![x, small(t("to")), y]).into_any_element());
                let s = set(|e: &mut Editor, v, cx| e.edit(cx, |t| if let Background::Gradient { angle, .. } = &mut t.background { *angle = v }));
                let n = self.slider("t:angle", angle, Num::new(0., 360., 1.).suf("°"), s, w, cx);
                b.push(row(t("Angle"), n).into_any_element());
            }
            Background::Image { path, fit } | Background::Media { path, fit } => {
                let s = set(|e: &mut Editor, v, cx| e.edit(cx, |t| if let Background::Image { path, .. } | Background::Media { path, .. } = &mut t.background { *path = v }));
                b.push(self.file_row(&path, kind == 2, s, cx));
                let s = set(|e: &mut Editor, v, cx| e.edit(cx, |t| if let Background::Image { fit, .. } | Background::Media { fit, .. } = &mut t.background { *fit = v }));
                b.push(self.fit_row(fit, s, cx));
            }
        }
        body.push(self.section("Background", b, cx));
        vec![Self::scroll("theme", body)]
    }

    fn sensors_tab(&mut self, w: W, cx: Cx) -> Vec<AnyElement> {
        let snap = self.hub.snapshot();
        let filter = self.sensor_filter.clone();
        let search = self.text("t:filter", &filter, t("filter…"), 1, set(|e, v, _| e.sensor_filter = v), w, cx);
        let needle = filter.to_lowercase();
        let mut rows = vec![];
        let mut group = String::new();
        for (i, r) in snap.order.iter().filter_map(|id| snap.map.get(id)).enumerate() {
            let label = sensor_text(&r.label);
            if !needle.is_empty() && !label.to_lowercase().contains(&needle) && !r.label.to_lowercase().contains(&needle) && !r.id.contains(&needle) {
                continue;
            }
            if r.group != group {
                group = r.group.clone();
                rows.push(div().flex_none().px(px(8.)).pt(px(10.)).pb(px(3.)).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(pal::faint()).child(sensor_text(&group)).into_any_element());
            }
            let id = r.id.clone();
            rows.push(
                div()
                    .id(("sensor", i))
                    .group("sensor")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(px(9.))
                    .text_size(px(12.5))
                    .cursor_pointer()
                    .hover(|s| s.bg(pal::hover()))
                    .child(div().flex_1().min_w_0().truncate().text_color(pal::dim()).child(label))
                    .child(div().flex_none().child(format!("{:.1} {}", r.value, r.unit)))
                    .child(div().flex_none().opacity(0.25).group_hover("sensor", |s| s.opacity(1.)).child(ic(icon::PLUS, 14., pal::accent())))
                    .tooltip(look::tip(SharedString::from(r.id.clone())))
                    .on_click(cx.listener(move |e, _, _, cx| e.add_sensor(id.clone(), cx)))
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            rows.push(div().p(px(8.)).child(look::note(if snap.order.is_empty() { t("Reading the sensors…") } else { t("Nothing found.") })).into_any_element());
        }
        vec![
            div().px(px(12.)).pt(px(10.)).flex().flex_col().gap(px(8.)).child(look::note(t("Click a sensor to put it on the screen."))).child(search).into_any_element(),
            div().id("sensors").flex().flex_col().flex_1().min_h_0().px(px(8.)).pb(px(8.)).overflow_y_scroll().children(rows).into_any_element(),
        ]
    }
}
