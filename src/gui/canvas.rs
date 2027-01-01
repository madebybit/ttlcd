//! Visual editor canvas: selection, move with smart guides, resize and rotate handles, box
//! selection, zoom and pan. The geometry is plain functions on widgets; the rest draws it.

use super::editor::{Editor, Modal};
use super::look::{self, c, ic, icon, pal};
use super::props::{new_widget, ADDABLE};
use crate::i18n::t;
use crate::theme::{Theme, Widget, WidgetKind};
use gpui::{prelude::*, *};
use std::cell::Cell;
use std::ops::{Add, Mul, Sub};
use std::rc::Rc;

/// A point or a distance, in theme pixels or in window pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V {
    pub x: f32,
    pub y: f32,
}
pub const fn v(x: f32, y: f32) -> V {
    V { x, y }
}
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        v(self.x + o.x, self.y + o.y)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        v(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        v(self.x * k, self.y * k)
    }
}
impl V {
    fn len(self) -> f32 {
        self.x.hypot(self.y)
    }
    fn rot(self, deg: f32) -> V {
        let (s, c) = deg.to_radians().sin_cos();
        v(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    fn angle(self) -> f32 {
        self.y.atan2(self.x).to_degrees()
    }
    fn px(self) -> Point<Pixels> {
        point(px(self.x), px(self.y))
    }
}
impl From<Point<Pixels>> for V {
    fn from(p: Point<Pixels>) -> V {
        v(p.x.as_f32(), p.y.as_f32())
    }
}

/// An upright box: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area(f32, f32, f32, f32);
impl Area {
    fn around(pts: &[V]) -> Area {
        pts.iter().fold(Area(f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, p| Area(a.0.min(p.x), a.1.min(p.y), a.2.max(p.x), a.3.max(p.y)))
    }
    fn union(self, o: Area) -> Area {
        Area(self.0.min(o.0), self.1.min(o.1), self.2.max(o.2), self.3.max(o.3))
    }
    fn touches(self, o: Area) -> bool {
        self.0 <= o.2 && o.0 <= self.2 && self.1 <= o.3 && o.1 <= self.3
    }
    /// Edges and middle on each axis.
    fn xs(self) -> [f32; 3] {
        [self.0, (self.0 + self.2) / 2., self.2]
    }
    fn ys(self) -> [f32; 3] {
        [self.1, (self.1 + self.3) / 2., self.3]
    }
    fn px(self) -> Bounds<Pixels> {
        Bounds::from_corners(v(self.0, self.1).px(), v(self.2, self.3).px())
    }
}

#[derive(Clone, Copy)]
pub enum Action {
    Front,
    Back,
    Forward,
    Backward,
    Duplicate,
    Delete,
    Lock,
    Copy,
    Paste(V),
    Nudge(V),
}

pub struct Canvas {
    pub zoom: f32,
    pub pan: V,
    pub grid: bool,
    pub snap: bool,
    pub guides_on: bool,
    /// Pointer position in theme pixels.
    pub hover: Option<V>,
    /// Guide lines shown while moving: vertical?, position.
    guides: Vec<(bool, f32)>,
    /// Box selection in progress, in window pixels.
    marquee: Option<(V, V)>,
    /// Shows position and size next to the widget being dragged.
    measuring: bool,
    over: Option<u64>,
    cursor: CursorStyle,
    area: Rc<Cell<Bounds<Pixels>>>,
}
impl Default for Canvas {
    fn default() -> Self {
        Self { zoom: 1., pan: V::default(), grid: false, snap: true, guides_on: true, hover: None, guides: vec![], marquee: None, measuring: false, over: None, cursor: CursorStyle::Arrow, area: Default::default() }
    }
}

/// Where theme pixels land in the window.
#[derive(Clone, Copy)]
struct View {
    at: V,
    k: f32,
}
impl View {
    fn out(self, p: V) -> V {
        self.at + p * self.k
    }
    fn into(self, p: V) -> V {
        (p - self.at) * (1. / self.k)
    }
}

const HANDLE: f32 = 5.;
const HANDLES: [(f32, f32); 8] = [(-1., -1.), (0., -1.), (1., -1.), (1., 0.), (1., 1.), (0., 1.), (-1., 1.), (-1., 0.)];

fn center(w: &Widget) -> V {
    v(w.x + w.w / 2., w.y + w.h / 2.)
}
fn contains(w: &Widget, p: V) -> bool {
    let l = (p - center(w)).rot(-w.rotation);
    l.x.abs() <= w.w / 2. && l.y.abs() <= w.h / 2.
}
fn handle_pos(w: &Widget, i: usize) -> V {
    let (hx, hy) = HANDLES[i];
    center(w) + v(hx * w.w / 2., hy * w.h / 2.).rot(w.rotation)
}
fn corners(w: &Widget) -> [V; 4] {
    [0, 2, 4, 6].map(|i| handle_pos(w, i))
}
fn aabb(w: &Widget) -> Area {
    Area::around(&corners(w))
}
/// The round handle, a fixed distance above the widget whatever the zoom `k`.
fn rot_handle(w: &Widget, k: f32) -> V {
    center(w) + v(0., -w.h / 2. - 26. / k).rot(w.rotation)
}
fn handle_cursor(i: usize, deg: f32) -> CursorStyle {
    let a = [45., 90., 135., 0.][i % 4] + deg;
    match ((a.rem_euclid(180.) + 22.5) / 45.) as i32 % 4 {
        0 => CursorStyle::ResizeLeftRight,
        1 => CursorStyle::ResizeUpLeftDownRight,
        2 => CursorStyle::ResizeUpDown,
        _ => CursorStyle::ResizeUpRightDownLeft,
    }
}
/// Topmost widget at `p` that can be picked.
fn hit(t: &Theme, p: V) -> Option<u64> {
    t.widgets.iter().rev().find(|w| w.visible && !w.locked && contains(w, p)).map(|w| w.id)
}

/// Smallest offset that lines one of `edges` up with one of `targets` within `thr`.
fn best(edges: &[f32], targets: &[f32], thr: f32) -> Option<(f32, f32)> {
    let all = edges.iter().flat_map(|e| targets.iter().map(move |t| (t - e, *t)));
    all.filter(|(d, _)| d.abs() <= thr).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

/// Settings of a move: grid size (0 = off) and reach of the smart guides (none = off).
struct Snap {
    grid: f32,
    guides: Option<f32>,
}

/// Corrects the move `d` of the widgets at `orig` so they stick to other widgets, to the
/// screen's edges and middle, or to the grid. Also returns the guide lines to show.
fn snap_move(t: &Theme, orig: &[(u64, f32, f32)], mut d: V, s: &Snap) -> (V, Vec<(bool, f32)>) {
    let mut lines = vec![];
    let moving = |id: u64| orig.iter().find(|o| o.0 == id);
    let Some(bb) = t.widgets.iter().filter_map(|w| moving(w.id).map(|o| aabb(&Widget { x: o.1, y: o.2, ..w.clone() }))).reduce(Area::union) else { return (d, lines) };
    let (mut sx, mut sy) = (false, false);
    if let Some(thr) = s.guides {
        let screen = Area(0., 0., t.width as f32, t.height as f32);
        let boxes: Vec<Area> = t.widgets.iter().filter(|w| w.visible && moving(w.id).is_none()).map(aabb).chain([screen]).collect();
        let (tx, ty): (Vec<f32>, Vec<f32>) = (boxes.iter().flat_map(|b| b.xs()).collect(), boxes.iter().flat_map(|b| b.ys()).collect());
        if let Some((off, at)) = best(&bb.xs().map(|x| x + d.x), &tx, thr) {
            d.x += off;
            lines.push((true, at));
            sx = true;
        }
        if let Some((off, at)) = best(&bb.ys().map(|y| y + d.y), &ty, thr) {
            d.y += off;
            lines.push((false, at));
            sy = true;
        }
    }
    if s.grid >= 2. {
        if !sx {
            d.x = ((bb.0 + d.x) / s.grid).round() * s.grid - bb.0;
        }
        if !sy {
            d.y = ((bb.1 + d.y) / s.grid).round() * s.grid - bb.1;
        }
    }
    (d, lines)
}

/// `orig` after its handle `i` was dragged by `d`; the opposite side stays in place.
fn resized(orig: &Widget, i: usize, d: V, keep_ratio: bool, grid: f32) -> Widget {
    let d = d.rot(-orig.rotation);
    let (hx, hy) = HANDLES[i];
    let (mut l, mut r, mut t, mut b) = (-orig.w / 2., orig.w / 2., -orig.h / 2., orig.h / 2.);
    if hx < 0. {
        l += d.x
    } else if hx > 0. {
        r += d.x
    }
    if hy < 0. {
        t += d.y
    } else if hy > 0. {
        b += d.y
    }
    if keep_ratio && hx != 0. && hy != 0. {
        let ratio = orig.w / orig.h.max(1.);
        let (nw, nh) = (r - l, b - t);
        if nw / ratio > nh {
            let h = nw / ratio;
            if hy < 0. { t = b - h } else { b = t + h }
        } else {
            let w = nh * ratio;
            if hx < 0. { l = r - w } else { r = l + w }
        }
    }
    if grid >= 2. && orig.rotation.abs() < 0.01 {
        let o = center(orig);
        let g = |x: f32, o: f32| ((x + o) / grid).round() * grid - o;
        if hx < 0. {
            l = g(l, o.x)
        } else if hx > 0. {
            r = g(r, o.x)
        }
        if hy < 0. {
            t = g(t, o.y)
        } else if hy > 0. {
            b = g(b, o.y)
        }
    }
    let c = center(orig) + v((l + r) / 2., (t + b) / 2.).rot(orig.rotation);
    let (w, h) = ((r - l).max(4.).round(), (b - t).max(4.).round());
    Widget { w, h, x: (c.x - w / 2.).round(), y: (c.y - h / 2.).round(), ..orig.clone() }
}

impl Canvas {
    pub fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = V::default();
    }
    /// Window pixels per theme pixel with the whole screen showing, and the screen's middle.
    fn frame(&self, t: &Theme) -> (f32, V) {
        let a = self.area.get();
        // room for the bars that float over the canvas
        let (top, bottom) = (68., 92.);
        let (w, h) = (a.size.width.as_f32() - 56., a.size.height.as_f32() - top - bottom);
        let k = (w / t.width as f32).min(h / t.height as f32).max(0.05);
        (k, V::from(a.center()) + v(0., (top - bottom) / 2.))
    }
    fn view(&self, t: &Theme) -> View {
        let (fit, mid) = self.frame(t);
        let k = fit * self.zoom;
        View { at: mid + self.pan - v(t.width as f32, t.height as f32) * (k / 2.), k }
    }
    fn zoom_by(&mut self, t: &Theme, by: f32, at: Option<V>) {
        let old = self.zoom;
        self.zoom = (old * by).clamp(0.25, 8.);
        if let Some(p) = at {
            let mid = self.frame(t).1 + self.pan;
            self.pan = self.pan + (p - mid) * (1. - self.zoom / old);
        }
    }
}

enum Spot {
    Rotate,
    Handle(usize),
    Inside,
}
fn spot(w: &Widget, view: View, p: V) -> Option<Spot> {
    let near = |q: V| (view.out(q) - p).len() <= HANDLE + 3.;
    if near(rot_handle(w, view.k)) {
        return Some(Spot::Rotate);
    }
    if let Some(i) = (0..8).find(|&i| near(handle_pos(w, i))) {
        return Some(Spot::Handle(i));
    }
    contains(w, view.into(p)).then_some(Spot::Inside)
}

impl Editor {
    /// The only selected widget, when it may be changed.
    fn single(&self) -> Option<&Widget> {
        if let [id] = self.sel[..] { self.theme.get(id).filter(|w| !w.locked && w.visible) } else { None }
    }
    fn end_drag(&mut self) {
        self.canvas.guides.clear();
        self.canvas.marquee = None;
        self.canvas.measuring = false;
    }

    fn canvas_down(&mut self, m: &MouseDownEvent, cx: &mut Context<Self>) {
        self.close_popup(cx);
        let view = self.canvas.view(&self.theme);
        let p = V::from(m.position);
        let pc = view.into(p);
        let shift = m.modifiers.shift;
        let grid = if self.canvas.snap { self.s.snap_grid } else { 0. };
        let end = |e: &mut Editor, _: &mut Window, _: &mut Context<Editor>| e.end_drag();
        if m.button == MouseButton::Middle {
            let from = self.canvas.pan;
            self.grab(m, move |e, q, _, cx| {
                e.canvas.pan = from + (V::from(q) - p);
                cx.notify();
            });
            return;
        }
        match self.single().cloned().and_then(|w| Some((spot(&w, view, p)?, w))) {
            Some((Spot::Rotate, w)) => {
                let (mid, id) = (view.out(center(&w)), w.id);
                let g = self.grab(m, move |e, q, mods, cx| {
                    let mut a = w.rotation + (V::from(q) - mid).angle() - (p - mid).angle();
                    if mods.shift {
                        a = (a / 15.).round() * 15.
                    }
                    a = (a + 180.).rem_euclid(360.) - 180.;
                    e.canvas.measuring = true;
                    e.edit_widget(id, cx, |w| w.rotation = (a * 10.).round() / 10.);
                });
                g.done = Some(Rc::new(end));
                return;
            }
            Some((Spot::Handle(i), w)) => {
                let g = self.grab(m, move |e, q, mods, cx| {
                    let d = e.canvas.view(&e.theme).into(V::from(q)) - pc;
                    let n = resized(&w, i, d, mods.shift, grid);
                    e.canvas.measuring = true;
                    e.edit_widget(w.id, cx, |w| (w.x, w.y, w.w, w.h) = (n.x, n.y, n.w, n.h));
                });
                g.done = Some(Rc::new(end));
                return;
            }
            _ => {}
        }
        if let Some(id) = hit(&self.theme, pc) {
            let was = self.sel.clone();
            if !was.contains(&id) {
                let mut sel = if shift { was.clone() } else { vec![] };
                sel.push(id);
                self.select(sel);
            }
            let orig: Vec<(u64, f32, f32)> = self.theme.widgets.iter().filter(|w| self.sel.contains(&w.id) && !w.locked).map(|w| (w.id, w.x, w.y)).collect();
            let g = self.grab(m, move |e, q, mods, cx| {
                let view = e.canvas.view(&e.theme);
                let s = Snap { grid, guides: (e.canvas.guides_on && !mods.alt).then_some(6. / view.k) };
                let (d, lines) = snap_move(&e.theme, &orig, view.into(V::from(q)) - pc, &s);
                e.canvas.guides = lines;
                e.canvas.measuring = true;
                e.edit(cx, |t| {
                    for (id, x, y) in &orig {
                        if let Some(w) = t.get_mut(*id) {
                            (w.x, w.y) = ((x + d.x).round(), (y + d.y).round());
                        }
                    }
                });
            });
            g.done = Some(Rc::new(end));
            // a plain click picks only this one, and Shift+click takes it out again
            g.click = Some(Rc::new(move |e, _, _| {
                let mut sel = if shift { e.sel.clone() } else { vec![id] };
                if shift && was.contains(&id) {
                    sel.retain(|x| *x != id);
                }
                e.select(sel);
            }));
        } else {
            let base = if shift { self.sel.clone() } else { vec![] };
            self.select(base.clone());
            let g = self.grab(m, move |e, q, _, cx| {
                let (view, q) = (e.canvas.view(&e.theme), V::from(q));
                let r = Area::around(&[view.into(p), view.into(q)]);
                let mut sel = base.clone();
                sel.extend(e.theme.widgets.iter().filter(|w| w.visible && !w.locked && !base.contains(&w.id) && r.touches(aabb(w))).map(|w| w.id));
                e.select(sel);
                e.canvas.marquee = Some((p, q));
                cx.notify();
            });
            g.done = Some(Rc::new(end));
        }
        cx.notify();
    }

    fn canvas_hover(&mut self, p: V, cx: &mut Context<Self>) {
        let view = self.canvas.view(&self.theme);
        let pc = view.into(p);
        self.canvas.hover = Some(pc);
        let over = self.theme.widgets.iter().rev().find(|w| w.visible && contains(w, pc)).map(|w| w.id);
        let cursor = match self.single().and_then(|w| Some((spot(w, view, p)?, w.rotation))) {
            Some((Spot::Rotate, _)) => CursorStyle::PointingHand,
            Some((Spot::Handle(i), a)) => handle_cursor(i, a),
            Some((Spot::Inside, _)) => CursorStyle::OpenHand,
            None => CursorStyle::Arrow,
        };
        if (over, cursor) != (self.canvas.over, self.canvas.cursor) {
            (self.canvas.over, self.canvas.cursor) = (over, cursor);
            self.redraw(&[super::Side::Canvas], cx);
        }
    }

    pub fn draw_canvas(&mut self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let view = self.canvas.view(&self.theme);
        let (area, me) = (self.canvas.area.clone(), cx.entity());
        let scene = self.scene();
        let wide = self.canvas.area.get().size.width;
        // names, icons only, or smaller icons when the window shares the screen with another
        let narrow = (wide < px(700.)).then(|| ((wide.as_f32() - 34.) / ADDABLE.len() as f32 - 1.).clamp(20., 36.));
        let tag = self.canvas.measuring.then(|| self.single()).flatten().map(|w| {
            let b = aabb(w);
            let at = view.out(v(b.0, b.3)) - V::from(self.canvas.area.get().origin) + v(0., 12.);
            div().absolute().left(px(at.x)).top(px(at.y)).px(px(9.)).py(px(4.)).rounded(px(8.)).bg(c(0x000000cc)).text_size(px(11.5)).whitespace_nowrap().child(format!("{:.0}, {:.0}   {:.0} × {:.0}   {:.0}°", w.x, w.y, w.w, w.h, w.rotation))
        });
        let menu = self.is_open("canvas").then(|| self.canvas_menu(cx));
        let down = cx.listener(|e, m: &MouseDownEvent, _, cx| e.canvas_down(m, cx));
        let middle = cx.listener(|e, m: &MouseDownEvent, _, cx| e.canvas_down(m, cx));
        look::card()
            .relative()
            .size_full()
            .bg(pal::canvas())
            .child(
                div()
                    .id("canvas")
                    .absolute()
                    .inset_0()
                    .cursor(self.canvas.cursor)
                    .child(
                        canvas(
                            move |b, _, cx| {
                                // the first layout, and every change of size, move the picture
                                if area.replace(b) != b {
                                    let me = me.clone();
                                    cx.defer(move |cx| me.update(cx, |_, cx| cx.notify()));
                                }
                            },
                            move |b, _, w, _| w.with_content_mask(Some(ContentMask { bounds: b }), |w| scene.paint(view, b, w)),
                        )
                        .size_full(),
                    )
                    .on_mouse_down(MouseButton::Left, down)
                    .on_mouse_down(MouseButton::Middle, middle)
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|e, m: &MouseDownEvent, _, cx| {
                            let pc = e.canvas.view(&e.theme).into(V::from(m.position));
                            e.canvas.hover = Some(pc);
                            if let Some(id) = hit(&e.theme, pc).filter(|id| !e.sel.contains(id)) {
                                e.select(vec![id]);
                            }
                            e.popup_closed = None;
                            e.popup = Some(super::controls::Popup { id: "canvas".into(), at: m.position });
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(|e, m: &MouseMoveEvent, _, cx| e.canvas_hover(V::from(m.position), cx)))
                    .on_hover(cx.listener(|e, over: &bool, _, cx| {
                        if !over {
                            e.canvas.hover = None;
                            e.canvas.over = None;
                            e.redraw(&[super::Side::Canvas], cx);
                        }
                    }))
                    .on_scroll(cx.listener(|e, s: &ScrollEvent, _, cx| {
                        let d = s.delta.pixel_delta(px(40.));
                        if s.modifiers.control || s.modifiers.platform {
                            e.canvas.zoom_by(&e.theme, 1.0015f32.powf(d.y.as_f32() * 2.), Some(V::from(s.position)));
                        } else if e.canvas.zoom > 1.01 {
                            e.canvas.pan = e.canvas.pan + V::from(d);
                        }
                        e.redraw(&[super::Side::Canvas], cx);
                    }))
                    .on_drop(cx.listener(|e, files: &ExternalPaths, w, cx| {
                        let p = e.canvas.view(&e.theme).into(V::from(w.mouse_position()));
                        let (cw, ch) = (e.theme.width as f32, e.theme.height as f32);
                        let at = if p.x >= 0. && p.y >= 0. && p.x <= cw && p.y <= ch { p } else { v(cw / 2., ch / 2.) };
                        e.drop_files(files.paths(), at, cx);
                    })),
            )
            .children(tag)
            .child(self.canvas_top(cx))
            .child(self.add_bar(narrow, w, cx))
            .children(menu)
            .into_any_element()
    }

    /// Name and warnings on the left, view options on the right.
    fn canvas_top(&mut self, cx: &mut Context<Self>) -> Div {
        let unsaved = self.theme != self.saved;
        let snap = self.hub.snapshot();
        let no_cpu = cfg!(windows) && !snap.order.is_empty() && snap.get("cpu.temp").is_none();
        let warn = |id: &'static str, text: &'static str, color: Hsla| {
            div()
                .id(id)
                .occlude()
                .flex()
                .items_center()
                .gap(px(7.))
                .h(px(32.))
                .px(px(11.))
                .rounded_full()
                .bg(pal::popup())
                .border_1()
                .border_color(color.opacity(0.35))
                .text_size(px(12.))
                .text_color(color)
                .cursor_pointer()
                .child(ic(icon::WARN, 14., color))
                .child(div().truncate().child(text))
        };
        let left = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(8.))
            .child(div().min_w_0().truncate().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(crate::faces::theme_title(&self.theme.name)))
            .when(unsaved, |d| d.child(div().id("unsaved").flex_none().size(px(7.)).rounded_full().bg(pal::warn()).tooltip(look::tip(t("Saving…")))))
            .when(matches!(self.usb, crate::usb_access::Access::Denied(_)), |d| {
                d.child(warn("usb", t("No USB permission for the LCD: fix"), pal::bad()).on_click(cx.listener(|e, _, _, cx| {
                    e.modal = Some(Modal::Usb);
                    cx.notify()
                })))
            })
            .when(no_cpu, |d| {
                d.child(warn("cpu", t("No CPU temperature: how to enable"), pal::warn()).on_click(cx.listener(|e, _, _, cx| {
                    e.modal = Some(Modal::CpuHelp);
                    cx.notify()
                })))
            });
        let c0 = &self.canvas;
        let bar = div()
            .occlude()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .p(px(3.))
            .rounded(px(12.))
            .bg(pal::popup())
            .border_1()
            .border_color(pal::line())
            .child(self.tool("grid", icon::GRID, t("Grid (Ctrl+G)"), c0.grid, cx, |e, _, _| e.canvas.grid = !e.canvas.grid))
            .child(self.tool("snap", icon::MAGNET, t("Snap to grid"), c0.snap, cx, |e, _, _| e.canvas.snap = !e.canvas.snap))
            .child(self.tool("guides", icon::GUIDES, t("Smart guides (Alt disables)"), c0.guides_on, cx, |e, _, _| e.canvas.guides_on = !e.canvas.guides_on))
            .child(div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(pal::line()))
            .child(self.tool("out", icon::MINUS, t("Zoom out"), false, cx, |e, _, _| e.canvas.zoom_by(&e.theme, 1. / 1.25, None)))
            .child(
                div()
                    .id("fit")
                    .w(px(46.))
                    .text_center()
                    .text_size(px(12.))
                    .text_color(pal::dim())
                    .cursor_pointer()
                    .hover(|s| s.text_color(pal::text()))
                    .child(format!("{:.0}%", c0.zoom * 100.))
                    .tooltip(look::tip(t("Fit to the window (Ctrl+0)")))
                    .on_click(cx.listener(|e, _, _, cx| {
                        e.canvas.fit();
                        cx.notify();
                    })),
            )
            .child(self.tool("in", icon::PLUS, t("Zoom in"), false, cx, |e, _, _| e.canvas.zoom_by(&e.theme, 1.25, None)));
        div().absolute().top(px(10.)).left(px(18.)).right(px(10.)).flex().items_center().gap(px(10.)).child(left).child(bar)
    }

    /// Bar with everything that can be put on the screen.
    fn add_bar(&mut self, narrow: Option<f32>, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let items = ADDABLE.iter().map(|&(kind, label, icon)| {
            div()
                .id(kind)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(4.))
                .h(px(if narrow.is_some() { 36. } else { 50. }))
                .map(|d| match narrow {
                    Some(side) => d.w(px(side)),
                    None => d.min_w(px(58.)).px(px(5.)),
                })
                .rounded(px(11.))
                .text_size(px(10.5))
                .text_color(pal::dim())
                .whitespace_nowrap()
                .cursor_pointer()
                .hover(|s| s.bg(pal::hover()).text_color(pal::text()))
                .active(|s| s.bg(pal::press()))
                .child(ic(icon, 18., pal::accent()))
                .map(|d| if narrow.is_some() { d.tooltip(look::tip(t(label))) } else { d.child(t(label)) })
                .on_click(cx.listener(move |e, _, _, cx| e.add_widget(kind, cx)))
        });
        div().absolute().bottom(px(12.)).left_0().right_0().flex().justify_center().child(
            div().occlude().flex().gap(px(1.)).p(px(4.)).rounded(px(15.)).bg(pal::popup()).border_1().border_color(pal::line()).shadow(look::shadow()).children(items),
        )
    }

    fn canvas_menu(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let at = self.popup.as_ref().map(|p| p.at);
        let paste = Action::Paste(self.canvas.hover.unwrap_or(v(40., 40.)));
        let mut rows: Vec<AnyElement> = vec![];
        let row = |id: &'static str, icon: &'static str, text: &'static str, keys: &str, a: Action| {
            let r = look::menu_row(id, Some(icon), text, keys, true).on_click(cx.listener(move |e, _, _, cx| {
                e.close_popup(cx);
                e.act(a, cx)
            }));
            r.into_any_element()
        };
        if !self.sel.is_empty() {
            rows.push(row("front", icon::FRONT, t("Bring to front"), "", Action::Front));
            rows.push(row("fwd", icon::UP_ARROW, t("Bring forward"), "", Action::Forward));
            rows.push(row("bwd", icon::DOWN_ARROW, t("Send backward"), "", Action::Backward));
            rows.push(row("back", icon::BACK, t("Send to back"), "", Action::Back));
            rows.push(look::menu_line().into_any_element());
            rows.push(row("dup", icon::LAYERS, t("Duplicate"), "Ctrl+D", Action::Duplicate));
            rows.push(row("copy", icon::COPY, t("Copy"), "Ctrl+C", Action::Copy));
        }
        rows.push(row("paste", icon::IMPORT, t("Paste here"), "Ctrl+V", paste));
        if !self.sel.is_empty() {
            rows.push(row("lock", icon::LOCK, t("Lock/unlock"), "", Action::Lock));
            rows.push(look::menu_line().into_any_element());
            rows.push(row("del", icon::TRASH, t("Delete"), "Del", Action::Delete));
        } else {
            rows.push(
                look::menu_row("all", Some(icon::SCREEN), t("Select all"), "Ctrl+A", true)
                    .on_click(cx.listener(|e, _, _, cx| {
                        e.close_popup(cx);
                        e.select_all()
                    }))
                    .into_any_element(),
            );
        }
        self.popover(230., at, rows, cx)
    }

    pub fn select_all(&mut self) {
        self.select(self.theme.widgets.iter().filter(|w| w.visible && !w.locked).map(|w| w.id).collect());
    }

    /// Adds a sensor value in the middle of the screen.
    pub fn add_sensor(&mut self, id: String, cx: &mut Context<Self>) {
        let mut w = new_widget("sensor", self.theme.width as f32 / 2., self.theme.height as f32 / 2.);
        if let WidgetKind::Sensor { sensor, .. } = &mut w.kind {
            *sensor = id;
        }
        self.insert(w, cx);
    }

    fn scene(&self) -> Scene {
        let c0 = &self.canvas;
        let dragging = self.grab.is_some();
        let outline = |w: &Widget| {
            let on = self.sel.contains(&w.id);
            (w.visible && (on || (!dragging && c0.over == Some(w.id)))).then(|| (corners(w), on))
        };
        Scene {
            size: v(self.theme.width as f32, self.theme.height as f32),
            frame: self.frame.clone(),
            grid: if c0.grid { self.s.snap_grid } else { 0. },
            outlines: self.theme.widgets.iter().filter_map(outline).collect(),
            single: self.single().cloned(),
            guides: c0.guides.clone(),
            marquee: c0.marquee,
        }
    }
}

/// What the canvas shows, in theme pixels.
struct Scene {
    size: V,
    frame: Option<std::sync::Arc<RenderImage>>,
    grid: f32,
    outlines: Vec<([V; 4], bool)>,
    single: Option<Widget>,
    guides: Vec<(bool, f32)>,
    marquee: Option<(V, V)>,
}

fn stroke(w: &mut Window, pts: &[V], closed: bool, width: f32, color: Hsla) {
    let mut p = PathBuilder::stroke(px(width));
    p.move_to(pts[0].px());
    for q in &pts[1..] {
        p.line_to(q.px());
    }
    if closed {
        p.close();
    }
    if let Ok(p) = p.build() {
        w.paint_path(p, color);
    }
}

impl Scene {
    fn paint(&self, view: View, clip: Bounds<Pixels>, w: &mut Window) {
        let accent = pal::accent();
        let (a, b) = (view.out(V::default()), view.out(self.size));
        let screen = Area(a.x, a.y, b.x, b.y).px();
        // the cooler's rim
        let rim = screen.dilate(px(10.));
        w.paint_drop_shadows(rim, px(20.).into(), &look::shadow());
        w.paint_quad(quad(rim, px(20.), linear_gradient(160., linear_color_stop(c(0x2b303cff), 0.), linear_color_stop(c(0x14171eff), 1.)), px(1.), c(0xffffff1a), BorderStyle::Solid));
        w.paint_quad(fill(screen, c(0x050608ff)));
        if let Some(f) = &self.frame {
            let _ = w.paint_image(screen, screen, px(3.).into(), f.clone(), 0, false);
        }
        if self.grid >= 2. {
            let line = c(0xffffff16);
            for i in 1..(self.size.x / self.grid).ceil() as i32 {
                let x = view.out(v(i as f32 * self.grid, 0.)).x;
                w.paint_quad(fill(Bounds::from_corners(v(x, a.y).px(), v(x + 1., b.y).px()), line));
            }
            for i in 1..(self.size.y / self.grid).ceil() as i32 {
                let y = view.out(v(0., i as f32 * self.grid)).y;
                w.paint_quad(fill(Bounds::from_corners(v(a.x, y).px(), v(b.x, y + 1.).px()), line));
            }
        }
        for (q, on) in &self.outlines {
            let q = q.map(|p| view.out(p));
            stroke(w, &q, true, if *on { 1.5 } else { 1. }, if *on { accent } else { accent.opacity(0.5) });
        }
        if let Some(s) = &self.single {
            let r = view.out(rot_handle(s, view.k));
            stroke(w, &[view.out(handle_pos(s, 1)), r], false, 1., accent);
            let mut knob = |p: V, round: bool| {
                let b = Bounds::centered_at(p.px(), size(px(HANDLE * 2.), px(HANDLE * 2.)));
                w.paint_quad(quad(b, px(if round { HANDLE } else { 2.5 }), c(0xffffffff), px(1.5), accent, BorderStyle::Solid));
            };
            knob(r, true);
            for i in 0..8 {
                knob(view.out(handle_pos(s, i)), false);
            }
        }
        for &(vertical, at) in &self.guides {
            let p = view.out(v(at, at));
            let (o, e) = (clip.origin, clip.bottom_right());
            let b = if vertical { Bounds::from_corners(point(px(p.x), o.y), point(px(p.x + 1.), e.y)) } else { Bounds::from_corners(point(o.x, px(p.y)), point(e.x, px(p.y + 1.))) };
            w.paint_quad(fill(b, c(0xff5cc8ff)));
        }
        if let Some((p, q)) = self.marquee {
            w.paint_quad(quad(Area::around(&[p, q]).px(), px(3.), accent.opacity(0.13), px(1.), accent, BorderStyle::Solid));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{contains, resized, snap_move, v, Canvas, Snap};
    use crate::theme::{Theme, Widget};
    use gpui::{point, px, size, Bounds};

    fn wid(x: f32, y: f32, w: f32, h: f32) -> Widget {
        Widget { x, y, w, h, ..Default::default() }
    }
    fn theme(ws: Vec<Widget>) -> Theme {
        let mut t = Theme::default();
        for w in ws {
            t.add(w);
        }
        t
    }

    #[test]
    fn rotated_widgets_are_hit_where_they_show() {
        let w = Widget { rotation: 90., ..wid(100., 100., 200., 20.) };
        assert!(contains(&w, v(200., 30.)));
        assert!(!contains(&w, v(110., 110.)));
    }

    #[test]
    fn resize_keeps_the_opposite_side() {
        let n = resized(&wid(100., 100., 200., 100.), 4, v(50., 20.), false, 0.);
        assert_eq!((n.x, n.y, n.w, n.h), (100., 100., 250., 120.));
        let n = resized(&wid(100., 100., 200., 100.), 0, v(-20., 0.), true, 0.);
        assert_eq!((n.x + n.w, n.y + n.h, n.w, n.h), (300., 200., 220., 110.));
        let n = resized(&wid(100., 100., 200., 100.), 3, v(13., 50.), false, 10.);
        assert_eq!((n.w, n.h), (210., 100.));
        assert_eq!(resized(&wid(0., 0., 10., 10.), 3, v(-90., 0.), false, 0.).w, 4.);
    }

    #[test]
    fn moves_stick_to_guides_before_the_grid() {
        let t = theme(vec![wid(100., 100., 100., 100.), wid(400., 400., 50., 50.)]);
        let orig = [(t.widgets[1].id, 400., 400.)];
        let (d, lines) = snap_move(&t, &orig, v(-297., -3.), &Snap { grid: 10., guides: Some(6.) });
        assert_eq!(d.x, -300.);
        assert!(lines.contains(&(true, 100.)));
        let (d, lines) = snap_move(&t, &orig, v(-87., 3.), &Snap { grid: 10., guides: None });
        assert_eq!((d, lines.len()), (v(-90., 0.), 0));
        let (d, _) = snap_move(&t, &orig, v(-87., 3.), &Snap { grid: 0., guides: None });
        assert_eq!(d, v(-87., 3.));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let t = Theme::default();
        let mut c = Canvas::default();
        c.area.set(Bounds::new(point(px(250.), px(50.)), size(px(800.), px(800.))));
        let p = v(400., 300.);
        let before = c.view(&t).into(p);
        c.zoom_by(&t, 2., Some(p));
        let after = c.view(&t).into(p);
        assert!((before - after).len() < 0.01);
    }
}
