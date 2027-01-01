//! Text field: one line or several, with selection, clipboard and input methods.

use super::look::pal;
use gpui::{prelude::*, *};
use std::ops::Range;

actions!(field, [Backspace, Delete, Left, Right, SelLeft, SelRight, WordLeft, WordRight, WordBack, All, Home, End, SelHome, SelEnd, Paste, Copy, Cut, Enter, Escape, Up, Down]);

pub fn bind(cx: &mut App) {
    let k = Some("Field");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, k),
        KeyBinding::new("shift-backspace", Backspace, k),
        KeyBinding::new("delete", Delete, k),
        KeyBinding::new("left", Left, k),
        KeyBinding::new("right", Right, k),
        KeyBinding::new("shift-left", SelLeft, k),
        KeyBinding::new("shift-right", SelRight, k),
        KeyBinding::new("ctrl-left", WordLeft, k),
        KeyBinding::new("ctrl-right", WordRight, k),
        KeyBinding::new("ctrl-backspace", WordBack, k),
        KeyBinding::new("home", Home, k),
        KeyBinding::new("end", End, k),
        KeyBinding::new("shift-home", SelHome, k),
        KeyBinding::new("shift-end", SelEnd, k),
        KeyBinding::new("up", Up, k),
        KeyBinding::new("down", Down, k),
        KeyBinding::new("ctrl-a", All, k),
        KeyBinding::new("ctrl-v", Paste, k),
        KeyBinding::new("ctrl-c", Copy, k),
        KeyBinding::new("ctrl-x", Cut, k),
        KeyBinding::new("enter", Enter, k),
        KeyBinding::new("escape", Escape, k),
    ]);
}

pub enum FieldEvent {
    Changed,
    Enter,
    Escape,
}

/// A paragraph as laid out: its first byte in the text, its height offset and its shape.
struct Para {
    start: usize,
    y: Pixels,
    line: WrappedLine,
}

pub struct Field {
    pub focus: FocusHandle,
    pub text: String,
    pub hint: SharedString,
    /// Height in lines; 1 is a single-line field.
    pub lines: usize,
    /// Centred and without a box, for editing a value in place.
    pub bare: bool,
    sel: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    paras: Vec<Para>,
    area: Bounds<Pixels>,
    scroll: Point<Pixels>,
    dragging: bool,
}

const LINE: f32 = 20.;

impl EventEmitter<FieldEvent> for Field {}
impl Focusable for Field {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Field {
    pub fn new(text: &str, hint: impl Into<SharedString>, lines: usize, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: text.into(),
            hint: hint.into(),
            lines,
            bare: false,
            sel: text.len()..text.len(),
            reversed: false,
            marked: None,
            paras: vec![],
            area: Bounds::default(),
            scroll: Point::default(),
            dragging: false,
        }
    }
    pub fn set(&mut self, t: &str, cx: &mut Context<Self>) {
        self.text = t.into();
        self.sel = t.len()..t.len();
        self.marked = None;
        cx.notify();
    }
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.sel = 0..self.text.len();
        self.reversed = false;
        cx.notify();
    }
    fn cursor(&self) -> usize {
        if self.reversed { self.sel.start } else { self.sel.end }
    }
    fn go(&mut self, i: usize, cx: &mut Context<Self>) {
        self.sel = i..i;
        self.reversed = false;
        cx.notify();
    }
    fn extend(&mut self, i: usize, cx: &mut Context<Self>) {
        let anchor = if self.reversed { self.sel.end } else { self.sel.start };
        self.reversed = i < anchor;
        self.sel = i.min(anchor)..i.max(anchor);
        cx.notify();
    }
    fn prev(&self, i: usize) -> usize {
        prev_char(&self.text, i)
    }
    fn next(&self, i: usize) -> usize {
        next_char(&self.text, i)
    }
    fn index_at(&self, p: Point<Pixels>) -> usize {
        if self.text.is_empty() {
            return 0;
        }
        let p = p - self.area.origin + self.scroll;
        let Some(l) = self.paras.iter().rev().find(|l| l.y <= p.y).or(self.paras.first()) else { return 0 };
        let (Ok(i) | Err(i)) = l.line.closest_index_for_position(point(p.x.max(px(0.)), (p.y - l.y).max(px(0.))), px(LINE));
        (l.start + i).min(self.text.len())
    }
    fn place_of(&self, i: usize) -> Point<Pixels> {
        let l = self.paras.iter().rev().find(|l| l.start <= i);
        l.and_then(|l| Some(l.line.position_for_index(i - l.start, px(LINE))? + point(px(0.), l.y))).unwrap_or_default()
    }
    fn vertical(&mut self, dir: f32, cx: &mut Context<Self>) {
        let p = self.place_of(self.cursor());
        let y = p.y + px(dir * LINE + 1.);
        let i = if y < px(0.) { 0 } else { self.index_at(point(p.x, y) + self.area.origin - self.scroll) };
        self.go(i, cx);
    }
    fn replace(&mut self, r: Range<usize>, t: &str, cx: &mut Context<Self>) {
        let t: String = t.chars().filter(|ch| !ch.is_control() || (*ch == '\n' && self.lines > 1)).collect();
        self.text.replace_range(r.clone(), &t);
        let i = r.start + t.len();
        self.sel = i..i;
        self.reversed = false;
        cx.emit(FieldEvent::Changed);
        cx.notify();
    }
    fn copy(&self, cx: &mut Context<Self>) {
        if !self.sel.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.text[self.sel.clone()].into()));
        }
    }
    fn to16(&self, i: usize) -> usize {
        self.text[..i].encode_utf16().count()
    }
    fn from16(&self, r: &Range<usize>) -> Range<usize> {
        byte_of_utf16(&self.text, r.start)..byte_of_utf16(&self.text, r.end)
    }
    fn target(&mut self, r: Option<Range<usize>>) -> Range<usize> {
        r.map(|r| self.from16(&r)).or(self.marked.take()).unwrap_or(self.sel.clone())
    }
}

/// Accents written as separate characters stay with their letter.
fn joins(ch: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&ch) || ch == '\u{200d}' || ch == '\u{fe0f}'
}
fn prev_char(s: &str, i: usize) -> usize {
    s[..i].char_indices().rev().find(|(_, ch)| !joins(*ch)).map_or(0, |x| x.0)
}
fn next_char(s: &str, i: usize) -> usize {
    s[i..].char_indices().skip(1).find(|(_, ch)| !joins(*ch)).map_or(s.len(), |x| i + x.0)
}
fn prev_word(s: &str, i: usize) -> usize {
    let t = s[..i].trim_end();
    t.char_indices().rev().find(|(_, ch)| ch.is_whitespace()).map_or(0, |(k, ch)| k + ch.len_utf8())
}
fn next_word(s: &str, i: usize) -> usize {
    let r = &s[i..];
    let end = r.find(char::is_whitespace).unwrap_or(r.len());
    i + r.len() - r[end..].trim_start().len()
}
fn byte_of_utf16(s: &str, n: usize) -> usize {
    let mut seen = 0;
    for (i, ch) in s.char_indices() {
        if seen >= n {
            return i;
        }
        seen += ch.len_utf16();
    }
    s.len()
}

impl EntityInputHandler for Field {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let r = self.from16(&r);
        actual.replace(self.to16(r.start)..self.to16(r.end));
        Some(self.text[r].into())
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.to16(self.sel.start)..self.to16(self.sel.end), reversed: self.reversed })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.to16(r.start)..self.to16(r.end))
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, _: &mut Window, cx: &mut Context<Self>) {
        let r = self.target(r);
        self.marked = None;
        self.replace(r, t, cx);
    }
    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, _: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let r = self.target(r);
        let start = r.start;
        self.replace(r, t, cx);
        self.marked = (self.sel.end > start).then_some(start..self.sel.end);
    }
    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let p = self.place_of(self.from16(&r).start);
        Some(Bounds::new(b.origin + p - self.scroll, size(px(2.), px(LINE))))
    }
    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.to16(self.index_at(p)))
    }
}

impl Field {
    /// The text itself: laid out, scrolled so the cursor shows, with selection and cursor.
    fn body(&self, focused: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (me, focus, multi) = (cx.entity(), self.focus.clone(), self.lines > 1);
        let empty = self.text.is_empty();
        let shown: SharedString = if empty { self.hint.clone() } else { self.text.clone().into() };
        let color = if empty { pal::faint() } else { pal::text() };
        canvas(
            |_, _, _| (),
            move |b, _, w, cx| {
                w.handle_input(&focus, ElementInputHandler::new(b, me.clone()), cx);
                let st = w.text_style();
                let run = TextRun { len: shown.len(), font: st.font(), color, background_color: None, underline: None, strikethrough: None };
                let wrap = multi.then_some(b.size.width);
                let shaped = w.text_system().shape_text(shown.clone(), st.font_size.to_pixels(w.rem_size()), &[run], wrap, None).unwrap_or_default();
                let (mut paras, mut start, mut y) = (vec![], 0, px(0.));
                for line in shaped {
                    let (n, h) = (line.len() + 1, line.size(px(LINE)).height);
                    paras.push(Para { start, y, line });
                    start += n;
                    y += h;
                }
                let (scroll, marks, caret, paras) = me.update(cx, |s, _| {
                    s.area = b;
                    s.paras = paras;
                    let caret = if empty { Point::default() } else { s.place_of(s.cursor()) };
                    if focused {
                        let (w1, h1) = (b.size.width - px(3.), b.size.height);
                        s.scroll.x = s.scroll.x.min(caret.x).max(caret.x - w1).max(px(0.));
                        s.scroll.y = s.scroll.y.min(caret.y).max(caret.y + px(LINE) - h1).max(px(0.));
                    } else {
                        s.scroll = Point::default();
                    }
                    let mut marks: Vec<Bounds<Pixels>> = vec![];
                    if focused && !empty {
                        for (i, ch) in s.text[s.sel.clone()].char_indices() {
                            let i = s.sel.start + i;
                            let (p, q) = (s.place_of(i), s.place_of(i + ch.len_utf8()));
                            let right = if q.y == p.y { q.x } else { p.x + px(6.) };
                            match marks.last_mut() {
                                Some(m) if m.top() == p.y => m.size.width = right - m.left(),
                                _ => marks.push(Bounds::new(p, size(right - p.x, px(LINE)))),
                            }
                        }
                    }
                    (s.scroll, marks, (focused && s.sel.is_empty()).then_some(caret), std::mem::take(&mut s.paras))
                });
                w.with_content_mask(Some(ContentMask { bounds: b }), |w| {
                    let o = b.origin - scroll;
                    for m in marks {
                        w.paint_quad(fill(Bounds::new(o + m.origin, m.size), pal::accent().opacity(0.3)));
                    }
                    for p in &paras {
                        let _ = p.line.paint(o + point(px(0.), p.y), px(LINE), TextAlign::Left, None, w, cx);
                    }
                    if let Some(p) = caret {
                        w.paint_quad(fill(Bounds::new(o + p + point(px(0.), px(2.)), size(px(1.5), px(LINE - 4.))), pal::accent()));
                    }
                });
                me.update(cx, |s, _| s.paras = paras);
            },
        )
        .w_full()
        .h(px(LINE * self.lines as f32))
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        div()
            .key_context("Field")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|s, _: &Backspace, _, cx| {
                let r = if s.sel.is_empty() { s.prev(s.sel.start)..s.sel.start } else { s.sel.clone() };
                s.replace(r, "", cx)
            }))
            .on_action(cx.listener(|s, _: &Delete, _, cx| {
                let r = if s.sel.is_empty() { s.sel.start..s.next(s.sel.start) } else { s.sel.clone() };
                s.replace(r, "", cx)
            }))
            .on_action(cx.listener(|s, _: &WordBack, _, cx| {
                let r = if s.sel.is_empty() { prev_word(&s.text, s.sel.start)..s.sel.start } else { s.sel.clone() };
                s.replace(r, "", cx)
            }))
            .on_action(cx.listener(|s, _: &Left, _, cx| {
                let i = if s.sel.is_empty() { s.prev(s.cursor()) } else { s.sel.start };
                s.go(i, cx)
            }))
            .on_action(cx.listener(|s, _: &Right, _, cx| {
                let i = if s.sel.is_empty() { s.next(s.cursor()) } else { s.sel.end };
                s.go(i, cx)
            }))
            .on_action(cx.listener(|s, _: &SelLeft, _, cx| s.extend(s.prev(s.cursor()), cx)))
            .on_action(cx.listener(|s, _: &SelRight, _, cx| s.extend(s.next(s.cursor()), cx)))
            .on_action(cx.listener(|s, _: &WordLeft, _, cx| s.go(prev_word(&s.text, s.cursor()), cx)))
            .on_action(cx.listener(|s, _: &WordRight, _, cx| s.go(next_word(&s.text, s.cursor()), cx)))
            .on_action(cx.listener(|s, _: &Home, _, cx| s.go(0, cx)))
            .on_action(cx.listener(|s, _: &End, _, cx| s.go(s.text.len(), cx)))
            .on_action(cx.listener(|s, _: &SelHome, _, cx| s.extend(0, cx)))
            .on_action(cx.listener(|s, _: &SelEnd, _, cx| s.extend(s.text.len(), cx)))
            .on_action(cx.listener(|s, _: &All, _, cx| s.select_all(cx)))
            .on_action(cx.listener(|s, _: &Up, _, cx| s.vertical(-1., cx)))
            .on_action(cx.listener(|s, _: &Down, _, cx| s.vertical(1., cx)))
            .on_action(cx.listener(|s, _: &Copy, _, cx| s.copy(cx)))
            .on_action(cx.listener(|s, _: &Cut, _, cx| {
                s.copy(cx);
                s.replace(s.sel.clone(), "", cx)
            }))
            .on_action(cx.listener(|s, _: &Paste, _, cx| {
                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    let t = t.replace('\r', "");
                    let t = if s.lines > 1 { t } else { t.replace('\n', " ") };
                    s.replace(s.sel.clone(), &t, cx)
                }
            }))
            .on_action(cx.listener(|s, _: &Enter, _, cx| if s.lines > 1 { s.replace(s.sel.clone(), "\n", cx) } else { cx.emit(FieldEvent::Enter) }))
            .on_action(cx.listener(|_, _: &Escape, _, cx| cx.emit(FieldEvent::Escape)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, w, cx| {
                    w.focus(&s.focus, cx);
                    cx.stop_propagation();
                    s.dragging = true;
                    let i = s.index_at(e.position);
                    if e.click_count > 1 {
                        s.select_all(cx)
                    } else if e.modifiers.shift {
                        s.extend(i, cx)
                    } else {
                        s.go(i, cx)
                    }
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.dragging = false))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.dragging = false))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if s.dragging {
                    let i = s.index_at(e.position);
                    s.extend(i, cx)
                }
            }))
            .w_full()
            .text_size(px(13.))
            .map(|d| if self.bare { d.px(px(8.)) } else { d.px(px(10.)).rounded(px(9.)).bg(pal::field()).border_1().border_color(if focused { pal::accent().opacity(0.7) } else { pal::line() }) })
            .map(|d| if self.lines > 1 { d.py(px(7.)) } else { d.h(px(30.)).flex().items_center() })
            .child(self.body(focused, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{byte_of_utf16, next_char, next_word, prev_char, prev_word};

    #[test]
    fn moves_by_letter_and_word() {
        let s = "olá a\u{301}b  fim";
        assert_eq!(prev_char(s, 4), 2); // the accented letter takes two bytes
        assert_eq!(next_char(s, 5), 8); // a + combining accent move together
        assert_eq!(prev_word(s, s.len()), s.len() - 3);
        assert_eq!(next_word(s, 0), 5);
        assert_eq!(byte_of_utf16(s, 3), 4);
    }
}
