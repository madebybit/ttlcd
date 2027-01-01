//! Form controls of the editor: numbers that are dragged or typed, sliders, switches, lists,
//! colours and text boxes. Each one shows a value and calls a setter when it changes.

use super::editor::Editor;
use super::field::{Field, FieldEvent};
use super::look::{self, c, ic, icon, icon_btn, pal};
use crate::i18n::t;
use crate::theme::Color;
use gpui::{prelude::*, *};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

pub type Set<T> = Rc<dyn Fn(&mut Editor, T, &mut Context<Editor>)>;
type DragFn = Rc<dyn Fn(&mut Editor, Point<Pixels>, Modifiers, &mut Context<Editor>)>;
type ClickFn = Rc<dyn Fn(&mut Editor, &mut Window, &mut Context<Editor>)>;

/// A mouse drag in progress. It follows the pointer anywhere, also outside the window.
pub struct Grab {
    pub button: MouseButton,
    start: Point<Pixels>,
    moved: bool,
    /// Called with the pointer position from the first move on.
    pub drag: DragFn,
    /// Called on release when the pointer did not move.
    pub click: Option<ClickFn>,
    /// Called on release after a move.
    pub done: Option<ClickFn>,
}

pub struct Popup {
    pub id: String,
    pub at: Point<Pixels>,
}

/// A text box and what to do with its text.
pub struct Slot {
    pub field: Entity<Field>,
    set: Set<String>,
    _subs: Vec<Subscription>,
}

#[derive(Clone)]
pub struct Num {
    pub min: f32,
    pub max: f32,
    /// Change per pixel dragged.
    pub step: f32,
    pub decimals: usize,
    pub prefix: &'static str,
    pub suffix: &'static str,
}
impl Num {
    pub const fn new(min: f32, max: f32, step: f32) -> Self {
        Self { min, max, step, decimals: 0, prefix: "", suffix: "" }
    }
    pub const fn dec(mut self, d: usize) -> Self {
        self.decimals = d;
        self
    }
    pub const fn pre(mut self, p: &'static str) -> Self {
        self.prefix = p;
        self
    }
    pub const fn suf(mut self, s: &'static str) -> Self {
        self.suffix = s;
        self
    }
    fn fix(&self, v: f32) -> f32 {
        let k = 10f32.powi(self.decimals as i32);
        ((v * k).round() / k).clamp(self.min, self.max)
    }
    /// The number without needless zeros.
    fn text(&self, v: f32) -> String {
        let s = format!("{v:.*}", self.decimals);
        let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
        if s == "-0" { "0".into() } else { s.into() }
    }
    fn parse(&self, s: &str) -> Option<f32> {
        s.trim().trim_end_matches(self.suffix.trim()).trim().replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| self.fix(v))
    }
}

/// One entry of a list: the value it stands for, its text and a hint.
#[derive(Clone)]
pub struct Item {
    pub value: String,
    pub text: String,
    pub extra: String,
    pub group: String,
}
impl Item {
    pub fn new(value: impl Into<String>, text: impl Into<String>) -> Self {
        Self { value: value.into(), text: text.into(), extra: String::new(), group: String::new() }
    }
}

pub fn set<T: 'static>(f: impl Fn(&mut Editor, T, &mut Context<Editor>) + 'static) -> Set<T> {
    Rc::new(f)
}

pub fn to_hsla(x: Color) -> Hsla {
    let [r, g, b, a] = x.0;
    c(u32::from_be_bytes([r, g, b, a]))
}
pub fn rgb_to_hsv([r, g, b]: [u8; 3]) -> [f32; 3] {
    let (r, g, b) = (r as f32 / 255., g as f32 / 255., b as f32 / 255.);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0. {
        0.
    } else if max == r {
        ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        (b - r) / d + 2.
    } else {
        (r - g) / d + 4.
    };
    [h / 6., if max == 0. { 0. } else { d / max }, max]
}
pub fn hsv_to_rgb([h, s, v]: [f32; 3]) -> [u8; 3] {
    [5., 3., 1.].map(|n| {
        let k = (n + h * 6.).rem_euclid(6.);
        ((v - v * s * k.min(4. - k).clamp(0., 1.)) * 255.).round() as u8
    })
}

/// Name on the left, controls on the right.
pub fn row(label: impl Into<SharedString>, controls: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_h(px(30.))
        .child(div().flex_none().w(px(82.)).text_size(px(12.5)).text_color(pal::dim()).truncate().child(label.into()))
        .child(div().flex_1().min_w_0().flex().items_center().gap(px(6.)).children(controls))
}
pub fn small(text: impl Into<SharedString>) -> AnyElement {
    div().flex_none().text_size(px(12.)).text_color(pal::faint()).child(text.into()).into_any_element()
}

impl Editor {
    // ---------- drags ----------
    pub fn grab(&mut self, e: &MouseDownEvent, drag: impl Fn(&mut Editor, Point<Pixels>, Modifiers, &mut Context<Editor>) + 'static) -> &mut Grab {
        self.grab.insert(Grab { button: e.button, start: e.position, moved: false, drag: Rc::new(drag), click: None, done: None })
    }
    /// Listens to the whole window while something is being dragged.
    pub fn grab_layer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        canvas(
            |_, _, _| (),
            move |_, _, w, _| {
                let e = me.clone();
                w.on_mouse_event(move |m: &MouseMoveEvent, phase, w, cx| {
                    if !phase.capture() || e.read(cx).grab.is_none() {
                        return;
                    }
                    e.update(cx, |e, cx| {
                        let Some(g) = &mut e.grab else { return };
                        // released where the window could not see it
                        if m.pressed_button != Some(g.button) {
                            return e.release(w, cx);
                        }
                        let d = m.position - g.start;
                        g.moved |= d.x.as_f32().abs().max(d.y.as_f32().abs()) >= 3.;
                        if g.moved {
                            let f = g.drag.clone();
                            f(e, m.position, m.modifiers, cx);
                        }
                    });
                    cx.stop_propagation();
                });
                let e = me.clone();
                w.on_mouse_event(move |m: &MouseUpEvent, phase, w, cx| {
                    if phase.capture() && e.read(cx).grab.as_ref().is_some_and(|g| g.button == m.button) {
                        e.update(cx, |e, cx| e.release(w, cx));
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }
    fn release(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(g) = self.grab.take() else { return };
        if let Some(f) = if g.moved { g.done } else { g.click } {
            f(self, w, cx);
        }
        cx.notify();
    }

    // ---------- pop-ups ----------
    pub fn is_open(&self, id: &str) -> bool {
        self.popup.as_ref().is_some_and(|p| p.id == id)
    }
    /// Opens a pop-up, or closes it when its own button is pressed again.
    pub fn toggle_popup(&mut self, id: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        let just_closed = self.popup_closed.take().is_some_and(|(x, t)| x == id && t.elapsed().as_millis() < 400);
        self.popup = (!just_closed && !self.is_open(id)).then(|| Popup { id: id.into(), at });
        self.filter.clear();
        cx.notify();
    }
    pub fn close_popup(&mut self, cx: &mut Context<Self>) {
        self.popup = None;
        cx.notify();
    }
    /// The floating box of an open pop-up, placed under the element that holds it, or at `at`.
    pub fn popover(&self, width: f32, at: Option<Point<Pixels>>, children: Vec<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        let body = div()
            .id("popover")
            .occlude()
            .flex()
            .flex_col()
            .mt(px(5.))
            .w(px(width))
            .p(px(6.))
            .rounded(px(14.))
            .bg(pal::popup())
            .border_1()
            .border_color(pal::line())
            .shadow(look::shadow())
            .children(children)
            .on_mouse_down_out(cx.listener(|e, _, _, cx| {
                e.popup_closed = e.popup.take().map(|p| (p.id, Instant::now()));
                cx.notify();
            }));
        deferred(anchored().when_some(at, |a, p| a.position(p)).snap_to_window_with_margin(px(8.)).child(body)).with_priority(5).into_any_element()
    }

    // ---------- text ----------
    /// The text box `id`, made on first use and kept in step with `value` while not in use.
    /// Ids that start with "w:" belong to the selected widget.
    pub fn text(&mut self, id: &str, value: &str, hint: &str, lines: usize, set: Set<String>, w: &mut Window, cx: &mut Context<Self>) -> Entity<Field> {
        if let Some(s) = self.fields.get_mut(id) {
            s.set = set;
            let f = s.field.clone();
            if f.read(cx).text != value && !f.read(cx).focus.is_focused(w) {
                f.update(cx, |f, cx| f.set(value, cx));
            }
            return f;
        }
        let field = cx.new(|cx| Field::new(value, hint.to_string(), lines, cx));
        let key = id.to_string();
        let sub = cx.subscribe_in(&field, w, move |e, f, ev: &FieldEvent, w, cx| match ev {
            FieldEvent::Changed => {
                let Some(set) = e.fields.get(&key).map(|s| s.set.clone()) else { return };
                let t = f.read(cx).text.clone();
                set(e, t, cx);
                cx.notify();
            }
            FieldEvent::Enter => e.field_enter(&key, w, cx),
            FieldEvent::Escape => e.field_escape(&key, w, cx),
        });
        let key = id.to_string();
        let focus = field.read(cx).focus.clone();
        let blur = cx.on_blur(&focus, w, move |e, _, cx| {
            if e.editing.as_ref() == Some(&key) {
                e.editing = None;
            }
            if e.rename_layer.is_some() && key == "layer-name" {
                e.rename_layer = None;
            }
            cx.notify();
        });
        self.fields.insert(id.into(), Slot { field: field.clone(), set, _subs: vec![sub, blur] });
        field
    }
    fn field_enter(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if id == "dialog-name" {
            self.confirm_modal(cx);
        }
        w.focus(&self.focus, cx);
    }
    fn field_escape(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if id == "dialog-name" {
            self.modal = None;
        }
        self.popup = None;
        w.focus(&self.focus, cx);
        cx.notify();
    }
    /// Is a text box taking the keyboard?
    pub fn typing(&self, w: &Window, cx: &App) -> bool {
        self.fields.values().any(|s| s.field.read(cx).focus.is_focused(w))
    }

    // ---------- numbers ----------
    pub fn number(&mut self, id: &str, v: f32, o: Num, set_to: Set<f32>, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let key = format!("{id}#");
        let shell = div().flex_1().min_w(px(44.)).h(px(30.)).rounded(px(9.)).bg(pal::field()).border_1().border_color(pal::line());
        if self.editing.as_deref() == Some(id) {
            let (o2, s2) = (o.clone(), set_to);
            let first = !self.fields.contains_key(&key);
            let f = self.text(&key, &o.text(v), "", 1, set(move |e, x: String, cx| if let Some(v) = o2.parse(&x) { s2(e, v, cx) }), w, cx);
            if first {
                f.update(cx, |f, cx| {
                    f.bare = true;
                    f.select_all(cx)
                });
                let h = f.read(cx).focus.clone();
                w.focus(&h, cx);
                // its blur handler ends the edit under this name
                self.editing = Some(key.clone());
            }
            return shell.border_color(pal::accent().opacity(0.7)).overflow_hidden().child(f).into_any_element();
        }
        if self.editing.as_deref() == Some(&key) {
            if let Some(f) = self.fields.get(&key).map(|s| s.field.clone()) {
                return shell.border_color(pal::accent().opacity(0.7)).overflow_hidden().child(f).into_any_element();
            }
        }
        self.fields.remove(&key);
        let text = format!("{}{}{}", o.prefix, o.text(v), o.suffix);
        let id_owned = id.to_string();
        shell
            .id(SharedString::from(id.to_string()))
            .flex()
            .items_center()
            .justify_center()
            .px(px(4.))
            .text_size(px(12.5))
            .cursor(CursorStyle::ResizeLeftRight)
            .hover(|s| s.bg(pal::hover()))
            .child(div().truncate().child(text))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |e, m: &MouseDownEvent, _, _| {
                    let (x0, o, s) = (m.position.x, o.clone(), set_to.clone());
                    let id = id_owned.clone();
                    e.grab(m, move |e, p, mods, cx| {
                        let k = if mods.shift { 0.1 } else { 1. };
                        s(e, o.fix(v + (p.x - x0).as_f32() * o.step * k), cx)
                    })
                    .click = Some(Rc::new(move |e, _, cx| {
                        e.editing = Some(id.clone());
                        cx.notify();
                    }));
                }),
            )
            .into_any_element()
    }

    /// A track that gives the pointer's place on it, from 0 to 1 on each axis.
    pub fn track(&self, id: &str, body: Div, cx: &mut Context<Self>, set_to: impl Fn(&mut Editor, f32, f32, &mut Context<Editor>) + 'static) -> AnyElement {
        let area = Rc::new(Cell::new(Bounds::default()));
        let (a, set_to) = (area.clone(), Rc::new(set_to));
        body.id(SharedString::from(id.to_string()))
            .cursor_pointer()
            .child(canvas(move |b, _, _| a.set(b), |_, _, _, _| ()).absolute().inset_0())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |e, m: &MouseDownEvent, _, cx| {
                    let (b, f) = (area.get(), set_to.clone());
                    let go = move |e: &mut Editor, p: Point<Pixels>, _: Modifiers, cx: &mut Context<Editor>| {
                        let at = |v: Pixels, from: Pixels, len: Pixels| ((v - from) / len.max(px(1.))).clamp(0., 1.);
                        f(e, at(p.x, b.left(), b.size.width), at(p.y, b.top(), b.size.height), cx)
                    };
                    go(e, m.position, m.modifiers, cx);
                    e.grab(m, go);
                }),
            )
            .into_any_element()
    }

    /// Bar with a knob. `width` of `None` fills the row.
    pub fn bar(&self, id: &str, v: f32, (min, max): (f32, f32), width: Option<f32>, set_to: Set<f32>, cx: &mut Context<Self>) -> AnyElement {
        let k = ((v - min) / (max - min)).clamp(0., 1.);
        let body = div()
            .relative()
            .h(px(22.))
            .map(|d| if let Some(x) = width { d.flex_none().w(px(x)) } else { d.flex_1().min_w(px(50.)) })
            .child(div().absolute().left_0().right_0().top(px(9.)).h(px(4.)).rounded_full().bg(pal::ink(0x24)))
            .child(div().absolute().left_0().w(relative(k)).top(px(9.)).h(px(4.)).rounded_full().bg(pal::accent()))
            .child(div().absolute().left(relative(k)).ml(px(-14. * k)).top(px(4.)).size(px(14.)).rounded_full().bg(c(0xffffffff)).shadow(vec![BoxShadow { color: c(0x00000080), offset: point(px(0.), px(1.)), blur_radius: px(4.), spread_radius: px(0.), inset: false }]));
        self.track(id, body, cx, move |e, x, _, cx| set_to(e, min + (max - min) * x, cx))
    }
    /// Slider with its number next to it.
    pub fn slider(&mut self, id: &str, v: f32, o: Num, set_to: Set<f32>, w: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (o2, s2) = (o.clone(), set_to.clone());
        let bar = self.bar(&format!("{id}-bar"), v, (o.min, o.max), None, set(move |e, v, cx| s2(e, o2.fix(v), cx)), cx);
        let n = self.number(id, v, o, set_to, w, cx);
        vec![bar, div().flex().flex_none().w(px(66.)).child(n).into_any_element()]
    }

    // ---------- choices ----------
    pub fn toggle(&self, id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool, set_to: Set<bool>, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(30.))
            .min_w_0()
            .cursor_pointer()
            .child(look::switch(on))
            .child(div().min_w_0().truncate().text_size(px(12.5)).text_color(if on { pal::text() } else { pal::dim() }).child(label.into()))
            .on_click(cx.listener(move |e, _, _, cx| {
                set_to(e, !on, cx);
                cx.notify();
            }))
            .into_any_element()
    }

    /// Joined buttons, one of them chosen. An entry is an icon with a hint, or just text.
    pub fn choice(&self, id: &'static str, options: &[(Option<&'static str>, &'static str)], chosen: usize, set_to: Set<usize>, cx: &mut Context<Self>) -> AnyElement {
        let cells = options.iter().enumerate().map(|(i, &(ico, text))| {
            let (on, s) = (i == chosen, set_to.clone());
            let fg = if on { pal::text() } else { pal::dim() };
            div()
                .id((id, i))
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_center()
                .h(px(24.))
                .px(px(6.))
                .rounded(px(7.))
                .text_size(px(12.))
                .text_color(fg)
                .whitespace_nowrap()
                .cursor_pointer()
                .map(|d| if on { d.bg(pal::press()) } else { d.hover(|s| s.bg(pal::field())) })
                .map(|d| match ico {
                    Some(p) => d.child(ic(p, 15., fg)).tooltip(look::tip(text)),
                    None => d.child(text),
                })
                .on_click(cx.listener(move |e, _, _, cx| {
                    s(e, i, cx);
                    cx.notify();
                }))
        });
        div().flex().flex_1().min_w_0().gap(px(2.)).p(px(2.)).rounded(px(9.)).bg(pal::field()).border_1().border_color(pal::line()).children(cells).into_any_element()
    }

    /// Button that opens a list. Lists with many entries get a search box.
    pub fn list(&mut self, id: &str, shown: String, items: impl FnOnce(&Editor) -> Vec<Item>, chosen: &str, set_to: Set<String>, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.is_open(id);
        let key = id.to_string();
        let button = div()
            .id(SharedString::from(id.to_string()))
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(30.))
            .pl(px(10.))
            .pr(px(8.))
            .rounded(px(9.))
            .bg(pal::field())
            .border_1()
            .border_color(if open { pal::accent().opacity(0.7) } else { pal::line() })
            .text_size(px(12.5))
            .cursor_pointer()
            .hover(|s| s.bg(pal::hover()))
            .child(div().flex_1().min_w_0().truncate().child(shown))
            .child(ic(icon::DOWN, 13., pal::faint()))
            .on_click(cx.listener(move |e, ev: &ClickEvent, _, cx| e.toggle_popup(&key, ev.position(), cx)));
        let pop = open.then(|| {
            let all = items(self);
            let searchable = all.len() > 12;
            let needle = self.filter.to_lowercase();
            let mut body = vec![];
            if searchable {
                let filter = self.filter.clone();
                let fresh = !self.fields.contains_key("filter");
                let f = self.text("filter", &filter, t("filter…"), 1, set(|e, x: String, _| e.filter = x), w, cx);
                if fresh || !f.read(cx).focus.is_focused(w) {
                    let h = f.read(cx).focus.clone();
                    w.focus(&h, cx);
                }
                body.push(div().pb(px(5.)).child(f).into_any_element());
            }
            let found: Vec<Item> = all.into_iter().filter(|i| needle.is_empty() || i.text.to_lowercase().contains(&needle) || i.value.to_lowercase().contains(&needle)).take(300).collect();
            let mut rows = vec![];
            let mut group = String::new();
            for (k, i) in found.into_iter().enumerate() {
                if i.group != group {
                    group = i.group.clone();
                    rows.push(div().px(px(10.)).pt(px(8.)).pb(px(3.)).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(pal::faint()).child(group.clone()).into_any_element());
                }
                let (on, s, v) = (i.value == chosen, set_to.clone(), i.value.clone());
                rows.push(
                    look::menu_row(("item", k), None, i.text, &i.extra, true)
                        .flex_none()
                        .when(on, |d| d.bg(pal::accent().opacity(0.14)).text_color(pal::accent()))
                        .on_click(cx.listener(move |e, _, w, cx| {
                            s(e, v.clone(), cx);
                            w.focus(&e.focus, cx);
                            e.close_popup(cx);
                        }))
                        .into_any_element(),
                );
            }
            body.push(div().id("items").flex().flex_col().max_h(px(330.)).overflow_y_scroll().children(rows).into_any_element());
            self.popover(if searchable { 300. } else { 220. }, None, body, cx)
        });
        div().relative().flex_1().min_w_0().child(button).children(pop).into_any_element()
    }

    // ---------- colours ----------
    pub fn color(&mut self, id: &str, v: Color, set_to: Set<Color>, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.is_open(id);
        let key = id.to_string();
        let shown = to_hsla(v);
        let button = div()
            .id(SharedString::from(id.to_string()))
            .relative()
            .flex_none()
            .w(px(40.))
            .h(px(30.))
            .rounded(px(9.))
            .overflow_hidden()
            .bg(checker())
            .cursor_pointer()
            .child(div().absolute().inset_0().rounded(px(9.)).bg(shown))
            .child(div().absolute().top_0().bottom_0().left_0().w(px(20.)).rounded_l(px(9.)).bg(shown.alpha(1.)))
            .child(div().absolute().inset_0().rounded(px(9.)).border_1().border_color(if open { pal::accent() } else { pal::ink(0x33) }))
            .on_click(cx.listener(move |e, ev: &ClickEvent, _, cx| {
                e.hsv = rgb_to_hsv([v.0[0], v.0[1], v.0[2]]);
                e.fields.remove("hex");
                e.toggle_popup(&key, ev.position(), cx)
            }));
        // the window's own colors are always solid
        let solid = id.starts_with("gui-");
        let pop = open.then(|| self.color_popup(v, !solid, set_to, w, cx));
        div().relative().flex_none().child(button).children(pop).into_any_element()
    }

    fn color_popup(&mut self, v: Color, with_alpha: bool, set_to: Set<Color>, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let [h, s, b] = self.hsv;
        let a = v.0[3];
        let pure = |h: f32| {
            let [r, g, b] = hsv_to_rgb([h, 1., 1.]);
            c(u32::from_be_bytes([r, g, b, 255]))
        };
        let knob = |x: f32, y: f32, fill: Hsla| div().absolute().left(relative(x)).top(relative(y)).ml(px(-7.)).mt(px(-7.)).size(px(14.)).rounded_full().border_2().border_color(c(0xffffffff)).bg(fill).shadow(vec![BoxShadow { color: c(0x000000aa), offset: point(px(0.), px(0.)), blur_radius: px(3.), spread_radius: px(0.), inset: false }]);
        let solid = to_hsla(v.with_alpha(255));
        let put = move |e: &mut Editor, hsv: [f32; 3], a: u8, set_to: &Set<Color>, cx: &mut Context<Editor>| {
            e.hsv = hsv;
            let [r, g, b] = hsv_to_rgb(hsv);
            set_to(e, Color([r, g, b, a]), cx)
        };
        let (s1, s2, s3, s4) = (set_to.clone(), set_to.clone(), set_to.clone(), set_to);
        let field = div()
            .relative()
            .h(px(150.))
            .rounded(px(9.))
            .bg(pure(h))
            .child(div().absolute().inset_0().rounded(px(9.)).bg(linear_gradient(90., linear_color_stop(c(0xffffffff), 0.), linear_color_stop(c(0xffffff00), 1.))))
            .child(div().absolute().inset_0().rounded(px(9.)).bg(linear_gradient(180., linear_color_stop(c(0x00000000), 0.), linear_color_stop(c(0x000000ff), 1.))))
            .child(knob(s, 1. - b, solid));
        let area = self.track("sv", field, cx, move |e, x, y, cx| put(e, [e.hsv[0], x, 1. - y], a, &s1, cx));
        let strip = div()
            .relative()
            .flex()
            .h(px(14.))
            .children((0..6).map(|i| {
                let f = i as f32 / 6.;
                div().flex_1().when(i == 0, |d| d.rounded_l_full()).when(i == 5, |d| d.rounded_r_full()).bg(linear_gradient(90., linear_color_stop(pure(f), 0.), linear_color_stop(pure(f + 1. / 6.), 1.)))
            }))
            .child(knob(h, 0.5, pure(h)));
        let hue = self.track("hue", strip, cx, move |e, x, _, cx| put(e, [x * 0.999, e.hsv[1], e.hsv[2]], a, &s2, cx));
        let strip = div()
            .relative()
            .h(px(14.))
            .rounded_full()
            .bg(checker())
            .child(div().absolute().inset_0().rounded_full().bg(linear_gradient(90., linear_color_stop(solid.alpha(0.), 0.), linear_color_stop(solid, 1.))))
            .child(knob(a as f32 / 255., 0.5, solid.alpha(1.)));
        let alpha = self.track("alpha", strip, cx, move |e, x, _, cx| s3(e, v.with_alpha((x * 255.).round() as u8), cx));
        let hex = self.text(
            "hex",
            &String::from(v),
            "#rrggbb",
            1,
            set(move |e, x: String, cx| {
                if let Some(v) = Color::hex(&x) {
                    e.hsv = rgb_to_hsv([v.0[0], v.0[1], v.0[2]]);
                    s4(e, v, cx)
                }
            }),
            w,
            cx,
        );
        let body = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(7.))
            .child(area)
            .child(hue)
            .when(with_alpha, |d| d.child(alpha))
            .child(div().flex().items_center().gap_2().child(div().flex_1().child(hex)).when(with_alpha, |d| d.child(small(format!("{:.0}%", a as f32 / 2.55)))))
            .into_any_element();
        self.popover(236., None, vec![body], cx)
    }

    /// Switch for an optional colour, with the colour next to it when on.
    pub fn opt_color(&mut self, id: &str, label: &'static str, v: Option<Color>, default: Color, set_to: Set<Option<Color>>, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (s1, s2) = (set_to.clone(), set_to);
        let sw = self.toggle(SharedString::from(format!("{id}-on")), label, v.is_some(), set(move |e, on: bool, cx| s1(e, on.then_some(default), cx)), cx);
        let col = v.map(|v| self.color(id, v, set(move |e, x, cx| s2(e, Some(x), cx)), w, cx));
        div().flex().items_center().justify_between().gap(px(8.)).min_h(px(30.)).child(sw).children(col).into_any_element()
    }

    /// A card whose content folds away under its title.
    pub fn section(&self, name: &'static str, body: Vec<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        let shut = self.closed_sections.contains(&name);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .rounded(px(13.))
            .bg(pal::ink(0x08))
            .child(
                div()
                    .id(name)
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(36.))
                    .px(px(12.))
                    .rounded(px(13.))
                    .cursor_pointer()
                    .hover(|s| s.bg(pal::field()))
                    .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(t(name)))
                    .child(ic(if shut { icon::RIGHT } else { icon::DOWN }, 13., pal::faint()))
                    .on_click(cx.listener(move |e, _, _, cx| {
                        match e.closed_sections.iter().position(|s| *s == name) {
                            Some(i) => drop(e.closed_sections.remove(i)),
                            None => e.closed_sections.push(name),
                        }
                        cx.notify();
                    })),
            )
            .when(!shut, |d| d.child(div().flex().flex_col().gap(px(6.)).px(px(12.)).pb(px(12.)).children(body)))
            .into_any_element()
    }

    /// Icon button that runs `f`.
    pub fn tool(&self, id: impl Into<ElementId>, path: &str, hint: &'static str, on: bool, cx: &mut Context<Self>, f: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static) -> AnyElement {
        icon_btn(id, path, 28., on)
            .when(self.popup.is_none() && self.modal.is_none(), |d| d.tooltip(look::tip(hint)))
            .on_click(cx.listener(move |e, _, w, cx| {
                f(e, w, cx);
                cx.notify();
            }))
            .into_any_element()
    }
}

/// Shows through colours with transparency.
fn checker() -> Background {
    checkerboard(c(0x6b6f7aff), 5.)
}

#[cfg(test)]
mod tests {
    use super::{hsv_to_rgb, rgb_to_hsv, Num};

    #[test]
    fn numbers_read_what_they_write() {
        let n = Num::new(-10., 100., 1.).dec(2).suf("°");
        assert_eq!(n.text(1.5), "1.5");
        assert_eq!(n.text(20.), "20");
        assert_eq!(n.text(-0.001), "0");
        assert_eq!(n.parse("1,25"), Some(1.25));
        assert_eq!(n.parse(" 45° "), Some(45.));
        assert_eq!(n.parse("900"), Some(100.));
        assert_eq!(n.parse("abc"), None);
        assert_eq!(n.parse("nan"), None);
    }

    #[test]
    fn colours_survive_the_picker() {
        for c in [[41, 211, 255], [255, 255, 255], [0, 0, 0], [161, 111, 255], [255, 70, 70], [10, 200, 30]] {
            assert_eq!(hsv_to_rgb(rgb_to_hsv(c)), c);
        }
    }
}
