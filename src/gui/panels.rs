//! Title bar and left panel: faces, panel status, themes and layers.

use super::controls::{set, Item};
use super::editor::{open_path, Editor, Modal};
use super::look::{self, btn, c, ic, icon, icon_btn, pal, Tone};
use super::settings::Page;
use crate::device::{Cmd, State};
use crate::faces;
use crate::i18n::{t, tf};
use crate::store;
use gpui::{prelude::*, *};
use std::sync::atomic::Ordering;

type Cx<'a, 'b> = &'a mut Context<'b, Editor>;

impl Editor {
    // ---------- title bar ----------
    pub fn draw_top(&mut self, w: &mut Window, cx: Cx) -> AnyElement {
        let sep = || div().flex_none().w(px(1.)).h(px(18.)).mx(px(4.)).bg(pal::line());
        let file = div().relative().child(self.tool("file", icon::DOTS, t("Menu"), self.is_open("file"), cx, |e, w, cx| e.toggle_popup("file", w.mouse_position(), cx))).children(self.is_open("file").then(|| self.file_menu(cx)));
        let left = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(img(super::logo()).size(px(24.)).flex_none())
            .child(div().ml(px(6.)).mr(px(4.)).text_size(px(15.)).font_weight(FontWeight::BOLD).child("ttlcd"))
            .child(file)
            .child(sep())
            .child(self.tool("undo", icon::UNDO, t("Undo (Ctrl+Z)"), false, cx, |e, _, cx| e.undo(cx)).dim(!self.can_undo()))
            .child(self.tool("redo", icon::REDO, t("Redo (Ctrl+Y)"), false, cx, |e, _, cx| e.redo(cx)).dim(!self.can_redo()));
        // its own button: nobody looks for the videos kept in the cooler inside the settings
        let roomy = w.viewport_size().width >= px(1280.);
        let calm = self.popup.is_none() && self.modal.is_none();
        let videos = self.lcd_videos().map(|(name, ready)| {
            div()
                .id("lcd-videos")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(7.))
                .h(px(30.))
                .px(px(9.))
                .rounded(px(9.))
                .text_size(px(12.5))
                .whitespace_nowrap()
                .text_color(pal::dim())
                .when(calm, |d| d.tooltip(look::tip(t("The boot and standby videos stored in the cooler"))))
                .child(ic(icon::FILM, 16., pal::dim()))
                .when(roomy, |d| d.child(name))
                .when(!ready, |d| d.opacity(0.4))
                .when(ready, |d| {
                    d.cursor_pointer().hover(|s| s.bg(pal::hover())).on_click(cx.listener(|e, _, _, cx| {
                        e.modal = Some(Modal::Videos);
                        cx.notify()
                    }))
                })
        });
        let left = left.when_some(videos, |d, v| d.child(sep()).child(v));
        let tabs = self.cube_present().then(|| self.face_tabs(cx));
        let bright = div()
            .id("brightness")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .tooltip(look::tip(tf("Brightness: {}%", &[&self.s.brightness])))
            .child(ic(icon::SUN, 16., pal::dim()))
            .child(self.bar("bright-bar", self.s.brightness as f32, (0., 100.), Some(104.), set(|e, v: f32, cx| {
                e.s.brightness = v.round() as u8;
                cx.notify()
            }), cx));
        let off = self.suspended;
        let right = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .children(self.update_offer().map(|text| btn("update", Some(icon::IMPORT), text, Tone::Main).on_click(cx.listener(|e, _, _, cx| e.update_now(cx)))))
            .child(self.status_pill(cx))
            .child(sep())
            .child(bright)
            .child(self.tool("screen", icon::MOON, if off { t("Turn screen on") } else { t("Turn screen off") }, off, cx, move |e, _, cx| e.set_suspended(!off, cx)))
            .child(self.tool("gear", icon::GEAR, t("Settings"), false, cx, |e, _, _| e.modal = Some(Modal::Settings(Page::General))));
        div()
            .flex()
            .items_center()
            .size_full()
            .pl(px(16.))
            .gap(px(10.))
            .child(left)
            .child(drag_area("drag-l"))
            .children(tabs)
            .child(drag_area("drag-r"))
            .child(right)
            .child(self.window_buttons(w, cx))
            .into_any_element()
    }

    fn file_menu(&mut self, cx: Cx) -> AnyElement {
        let row = |id: &'static str, icon: &'static str, text: &'static str, keys: &str, f: fn(&mut Editor, &mut Context<Editor>)| {
            look::menu_row(id, Some(icon), text, keys, true)
                .on_click(cx.listener(move |e, _, _, cx| {
                    e.close_popup(cx);
                    f(e, cx)
                }))
                .into_any_element()
        };
        let mut rows = vec![
            row("m-new", icon::PLUS, t("New theme…"), "", |e, _| e.ask_name(Modal::NewTheme)),
            row("m-in", icon::IMPORT, t("Import theme…"), "", |e, cx| e.ask_import(cx)),
            row("m-out", icon::EXPORT, t("Export theme…"), "", |e, cx| e.ask_export(cx)),
            row("m-dir", icon::FOLDER, t("Open themes folder"), "", |_, _| open_path(&store::themes_dir())),
            look::menu_line().into_any_element(),
            row("m-save", icon::CHECK, t("Save"), "Ctrl+S", |e, _| e.save_and_say()),
            row("m-set", icon::GEAR, t("Settings"), "", |e, _| e.modal = Some(Modal::Settings(Page::General))),
            row("m-keys", icon::KEYS, t("Shortcuts and tips"), "", |e, _| e.modal = Some(Modal::Settings(Page::Keys))),
            look::menu_line().into_any_element(),
            row("m-quit", icon::CLOSE, t("Quit"), "", |e, cx| e.quit(false, cx)),
        ];
        if let Some((name, true)) = self.lcd_videos() {
            rows.insert(6, row("m-videos", icon::FILM, name, "", |e, _| e.modal = Some(Modal::Videos)));
        }
        self.popover(240., None, rows, cx)
    }

    fn face_tabs(&mut self, cx: Cx) -> Div {
        let n = self.faces.len();
        let names = (0..=n).map(|i| match self.faces.get(i) {
            Some(f) => (f.title(), f.dev.status().state == State::Ready),
            None => (t("All").to_string(), true),
        });
        let cells = names.enumerate().map(|(i, (name, ready))| {
            let on = i == self.cur;
            div()
                .id(("face", i))
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(26.))
                .px(px(12.))
                .rounded(px(8.))
                .text_size(px(12.5))
                .whitespace_nowrap()
                .text_color(if on { pal::text() } else { pal::dim() })
                .cursor_pointer()
                .map(|d| if on { d.bg(pal::press()) } else { d.hover(|s| s.bg(pal::field())) })
                .when(i < n, |d| d.child(div().size(px(6.)).rounded_full().bg(if ready { pal::ok() } else { pal::faint() })))
                .child(name)
                .on_click(cx.listener(move |e, _, _, cx| e.select_face(i, cx)))
        });
        div().flex().flex_none().gap(px(2.)).p(px(3.)).rounded(px(11.)).bg(pal::field()).children(cells)
    }

    fn status_pill(&mut self, cx: Cx) -> Div {
        let (color, text) = self.status_line();
        let open = self.is_open("status");
        let pill = div()
            .id("status")
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(28.))
            .px(px(12.))
            .max_w(px(260.))
            .rounded_full()
            .bg(color.opacity(if open { 0.22 } else { 0.12 }))
            .text_size(px(12.5))
            .text_color(color)
            .cursor_pointer()
            .hover(|s| s.bg(color.opacity(0.2)))
            .child(div().flex_none().size(px(7.)).rounded_full().bg(color))
            .child(div().min_w_0().truncate().child(text))
            .on_click(cx.listener(|e, ev: &ClickEvent, _, cx| e.toggle_popup("status", ev.position(), cx)));
        let pop = open.then(|| self.status_popup(cx));
        div().relative().flex_none().child(pill).children(pop)
    }

    fn status_popup(&mut self, cx: Cx) -> AnyElement {
        let (st, d, snap) = (*self.engine.stats.lock().unwrap(), self.dev.status(), self.hub.snapshot());
        let line = |name: &'static str, v: String| {
            div()
                .flex()
                .justify_between()
                .gap(px(12.))
                .text_size(px(12.5))
                .child(div().flex_none().text_color(pal::faint()).child(name))
                .child(div().min_w_0().truncate().child(v))
        };
        let mut rows = vec![
            line(t("Drawing"), format!("{:.1} fps · {:.1} ms", st.fps, st.render_ms)),
            line("JPEG", format!("{:.0} KB · {:.1} ms · q{}", st.jpeg_kb, st.encode_ms, st.quality)),
            line(t("Sending"), format!("{:.1} fps · {:.1} ms", d.fps, d.send_ms)),
            line(t("Sensors"), if snap.sources.is_empty() { snap.order.len().to_string() } else { format!("{} · {}", snap.order.len(), snap.sources.join(", ")) }),
        ];
        if d.state == State::Ready && !self.s.hide_device_id {
            rows.push(line(t("Serial number"), d.serial.clone()));
            rows.push(line("Firmware", d.firmware.clone()));
        }
        let body = div().flex().flex_col().gap(px(9.)).p(px(8.)).children(rows).into_any_element();
        self.popover(290., None, vec![body], cx)
    }

    fn window_buttons(&mut self, w: &mut Window, cx: Cx) -> AnyElement {
        // the desktop draws its own title bar
        if cfg!(target_os = "linux") && matches!(w.window_decorations(), Decorations::Server) || cfg!(target_os = "macos") {
            return div().w(px(8.)).into_any_element();
        }
        let b = |id: &'static str, path: &str, area: WindowControlArea, over: Hsla| {
            div().id(id).flex().items_center().justify_center().w(px(44.)).h_full().hover(move |s| s.bg(over)).window_control_area(area).child(ic(path, 15., pal::dim()))
        };
        let max = if w.is_maximized() { "M8 8V5h11v11h-3M5 8h11v11H5z" } else { "M5.5 5.5h13v13h-13z" };
        // on Windows the system handles these areas by itself
        let linux = cfg!(not(windows));
        div()
            .flex()
            .flex_none()
            .h_full()
            .child(b("min", icon::MINUS, WindowControlArea::Min, pal::hover()).when(linux, |d| d.on_click(cx.listener(|e, _, w, cx| e.minimize(w, cx)))))
            .child(b("max", max, WindowControlArea::Max, pal::hover()).when(linux, |d| d.on_click(|_, w, _| w.zoom_window())))
            .child(b("close", icon::CLOSE, WindowControlArea::Close, c(0xe5484dff)).when(linux, |d| d.on_click(|_, w, _| w.remove_window())))
            .into_any_element()
    }

    // ---------- left panel ----------
    pub fn draw_left(&mut self, w: &mut Window, cx: Cx) -> AnyElement {
        let cube = self.cube_present().then(|| look::card().flex_none().child(self.draw_cube(cx)));
        let (themes, layers) = (self.themes_card(cx), self.layers_card(w, cx));
        div().size_full().flex().flex_col().gap(px(10.)).children(cube).child(themes).child(layers).into_any_element()
    }

    fn head(&self, name: &'static str, tools: Vec<AnyElement>) -> Div {
        div().flex().flex_none().items_center().justify_between().h(px(42.)).pl(px(14.)).pr(px(8.)).child(look::title(name)).child(div().flex().gap(px(1.)).children(tools))
    }

    fn themes_card(&mut self, cx: Cx) -> Div {
        let dots = div().relative().child(self.tool("theme-menu", icon::DOTS, t("This theme"), self.is_open("theme"), cx, |e, w, cx| e.toggle_popup("theme", w.mouse_position(), cx))).children(self.is_open("theme").then(|| self.theme_menu(cx)));
        let plus = self.tool("new-theme", icon::PLUS, t("New theme"), false, cx, |e, _, _| e.ask_name(Modal::NewTheme));
        let head = self.head(t("Themes"), vec![plus, dots.into_any_element()]);
        // on a MineCube: plain themes plus this tab's own copies
        let (tab, multi) = (self.cur_label(), self.multi());
        let shown = self.themes.iter().filter(|e| !multi || faces::split_tab(&e.name).is_none_or(|(_, l)| l == tab) || e.id == self.theme_id);
        let cells = shown.enumerate().map(|(i, e)| {
            let on = e.id == self.theme_id;
            let id = e.id.clone();
            let picture = match self.thumbs.get(&e.id) {
                Some(p) => img(p).size_full().rounded(px(9.)).into_any_element(),
                None => div().size_full().flex().items_center().justify_center().child(ic(icon::IMAGE, 20., pal::faint())).into_any_element(),
            };
            div()
                .id(("theme", i))
                .flex()
                .flex_col()
                .flex_none()
                .w(px(108.))
                .gap(px(5.))
                .cursor_pointer()
                .group("theme")
                .child(
                    div()
                        .relative()
                        .size(px(108.))
                        .rounded(px(12.))
                        .p(px(3.))
                        .border_2()
                        .border_color(if on { pal::accent() } else { pal::line() })
                        .bg(c(0x07080cff))
                        .group_hover("theme", |s| if on { s } else { s.border_color(pal::ink(0x40)) })
                        .child(picture),
                )
                .child(div().px(px(3.)).truncate().text_size(px(11.5)).text_color(if on { pal::text() } else { pal::dim() }).child(if multi { faces::theme_title(&e.name) } else { e.name.clone() }))
                .on_click(cx.listener(move |e, _, _, cx| {
                    if e.theme_id != id {
                        e.switch_theme(&id, cx)
                    }
                }))
        });
        let grid = div().id("themes").flex_1().min_h_0().overflow_y_scroll().child(div().flex().flex_wrap().gap(px(8.)).px(px(11.)).pb(px(11.)).children(cells));
        look::card().flex_1().min_h(px(190.)).child(head).child(grid)
    }

    fn theme_menu(&mut self, cx: Cx) -> AnyElement {
        let row = |id: &'static str, icon: &'static str, text: &'static str, f: fn(&mut Editor, &mut Context<Editor>)| {
            look::menu_row(id, Some(icon), text, "", true)
                .on_click(cx.listener(move |e, _, _, cx| {
                    e.close_popup(cx);
                    f(e, cx)
                }))
                .into_any_element()
        };
        let rows = vec![
            row("t-ren", icon::PENCIL, t("Rename…"), |e, _| e.ask_name(Modal::Rename)),
            row("t-dup", icon::COPY, t("Duplicate"), |e, cx| e.duplicate_current(cx)),
            row("t-out", icon::EXPORT, t("Export theme…"), |e, cx| e.ask_export(cx)),
            row("t-in", icon::IMPORT, t("Import theme…"), |e, cx| e.ask_import(cx)),
            row("t-dir", icon::FOLDER, t("Open themes folder"), |_, _| open_path(&store::themes_dir())),
            look::menu_line().into_any_element(),
            row("t-del", icon::TRASH, t("Delete…"), |e, _| e.modal = Some(Modal::Delete)),
        ];
        self.popover(210., None, rows, cx)
    }

    fn layers_card(&mut self, w: &mut Window, cx: Cx) -> Div {
        use super::canvas::Action;
        let has = !self.sel.is_empty();
        let up = self.tool("fwd", icon::UP_ARROW, t("Bring forward"), false, cx, |e, _, cx| e.act(Action::Forward, cx)).dim(!has);
        let down = self.tool("bwd", icon::DOWN_ARROW, t("Send backward"), false, cx, |e, _, cx| e.act(Action::Backward, cx)).dim(!has);
        let head = self.head(t("Layers"), vec![up, down]);
        let bad: Vec<u64> = self.engine.errors.lock().unwrap().keys().copied().collect();
        let layers: Vec<_> = self.theme.widgets.iter().rev().map(|w| (w.id, w.name.clone(), w.visible, w.locked, w.kind.type_name())).collect();
        let empty = layers.is_empty();
        let mut rows = vec![];
        for (id, name, visible, locked, kind) in layers {
            let on = self.sel.contains(&id);
            let fg = if bad.contains(&id) {
                pal::bad()
            } else if !visible {
                pal::faint()
            } else {
                pal::text()
            };
            let label = if self.rename_layer == Some(id) {
                let first = !self.fields.contains_key("layer-name");
                let f = self.text("layer-name", &name, "", 1, set(move |e, v, cx| e.edit_widget(id, cx, |w| w.name = v)), w, cx);
                if first {
                    f.update(cx, |f, cx| {
                        f.bare = true;
                        f.select_all(cx)
                    });
                    let h = f.read(cx).focus.clone();
                    w.focus(&h, cx);
                }
                div().flex_1().min_w_0().child(f)
            } else {
                div().flex_1().min_w_0().truncate().child(name)
            };
            let small = |id: (&'static str, u64), path: &str, strong: bool| icon_btn(ElementId::from((id.0, id.1 as usize)), path, 24., false).when(!strong, |d| d.opacity(0.).group_hover("layer", |s| s.opacity(0.7)));
            rows.push(
                div()
                    .id(("layer", id as usize))
                    .group("layer")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(32.))
                    .pl(px(9.))
                    .pr(px(4.))
                    .rounded(px(9.))
                    .text_size(px(12.5))
                    .text_color(fg)
                    .cursor_pointer()
                    .map(|d| if on { d.bg(pal::accent().opacity(0.16)) } else { d.hover(|s| s.bg(pal::hover())) })
                    .child(ic(look::kind_icon(kind), 15., if on { pal::accent() } else { pal::dim() }))
                    .child(label)
                    .child(small(("lock", id), if locked { icon::LOCK } else { icon::UNLOCK }, locked).tooltip(look::tip(t("Lock"))).on_click(cx.listener(move |e, _, _, cx| {
                        cx.stop_propagation();
                        e.edit_widget(id, cx, |w| w.locked = !w.locked)
                    })))
                    .child(small(("eye", id), if visible { icon::EYE } else { icon::EYE_OFF }, !visible).tooltip(look::tip(t("Show/hide"))).on_click(cx.listener(move |e, _, _, cx| {
                        cx.stop_propagation();
                        e.edit_widget(id, cx, |w| w.visible = !w.visible)
                    })))
                    .on_click(cx.listener(move |e, ev: &ClickEvent, _, cx| {
                        let m = ev.modifiers();
                        if ev.click_count() == 2 {
                            e.fields.remove("layer-name");
                            e.rename_layer = Some(id);
                        } else if m.shift || m.control || m.platform {
                            let mut sel = e.sel.clone();
                            match sel.iter().position(|x| *x == id) {
                                Some(i) => drop(sel.remove(i)),
                                None => sel.push(id),
                            }
                            e.select(sel);
                        } else if e.rename_layer != Some(id) {
                            e.select(vec![id]);
                        }
                        cx.notify();
                    })),
            );
        }
        let list = div()
            .id("layers")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(1.))
            .px(px(7.))
            .pb(px(8.))
            .overflow_y_scroll()
            .children(rows)
            .when(empty, |d| d.child(div().p(px(8.)).child(look::note(t("Nothing here yet. Add something with the bar under the screen.")))));
        look::card().flex_1().min_h(px(140.)).child(head).child(list)
    }

    // ---------- shared actions ----------
    pub fn save_and_say(&mut self) {
        self.save_now();
        self.toast(t("Theme saved"));
    }
    /// Opens a dialog that asks for a name.
    pub fn ask_name(&mut self, m: Modal) {
        self.fields.remove("dialog-name");
        self.modal = Some(m);
    }
    /// Does what the open dialog proposes.
    pub fn confirm_modal(&mut self, cx: &mut Context<Self>) {
        let name = self.fields.get("dialog-name").map(|s| s.field.read(cx).text.trim().to_string()).unwrap_or_default();
        match self.modal {
            Some(Modal::NewTheme) if !name.is_empty() => self.create_theme(&name, cx),
            Some(Modal::Rename) if !name.is_empty() => self.rename_theme(&name, cx),
            Some(Modal::Delete) => self.delete_theme(cx),
            _ => return,
        }
        self.modal = None;
        cx.notify();
    }

    /// Rotation in use: the chosen one, or the one the panel reports.
    pub fn rotation(&self) -> u16 {
        self.s.rotation.or_else(|| self.dev.status().props.and_then(|p| p["degree"].as_u64()).map(|d| d as u16)).unwrap_or(0)
    }
    pub fn set_rotation(&mut self, deg: u16, cx: &mut Context<Self>) {
        if deg != self.rotation() {
            self.s.rotation = Some(deg);
            self.dev.send(Cmd::Rotate(deg));
            cx.notify();
        }
    }
    pub fn set_output(&mut self, on: bool, cx: &mut Context<Self>) {
        for f in self.faces.iter() {
            f.engine.output_enabled.store(on, Ordering::Relaxed);
        }
        self.s.output_enabled = on;
        cx.notify();
    }
    pub fn languages() -> Vec<Item> {
        crate::i18n::LANGUAGES.iter().map(|(c, n)| Item::new(*c, *n)).collect()
    }
}

/// Fades a control that would do nothing now.
trait Dim {
    fn dim(self, yes: bool) -> AnyElement;
}
impl Dim for AnyElement {
    fn dim(self, yes: bool) -> AnyElement {
        div().when(yes, |d| d.opacity(0.35)).child(self).into_any_element()
    }
}

/// Empty stretch of the title bar that moves the window.
fn drag_area(id: &'static str) -> impl IntoElement {
    div().id(id).flex_1().h_full().min_w(px(12.)).window_control_area(WindowControlArea::Drag).when(cfg!(not(windows)), |d| {
        // moving starts with the first movement, so that a plain click never leaves it stuck
        d.on_mouse_down(MouseButton::Left, |m, w, _| if m.click_count == 2 { w.zoom_window() }).on_mouse_move(|m, w, _| if m.dragging() { w.start_window_move() })
    })
}
