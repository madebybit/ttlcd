//! Dialogs over the editor, and the short messages at the bottom.

use super::controls::set;
use super::editor::{open_url, Editor, Modal};
use super::look::{self, btn, c, ic, icon, icon_btn, pal, Tone};
use crate::i18n::{t, tf};
use crate::usb_access::Access;
use gpui::{prelude::*, *};

type Cx<'a, 'b> = &'a mut Context<'b, Editor>;

fn text(s: impl Into<SharedString>) -> Div {
    div().text_size(px(13.)).line_height(relative(1.5)).text_color(pal::dim()).child(s.into())
}
fn strong(s: impl Into<SharedString>) -> Div {
    div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(s.into())
}

impl Editor {
    /// A box in the middle of a dimmed window. A click outside closes it.
    pub fn dialog(&self, width: f32, height: Option<f32>, body: AnyElement, cx: Cx) -> AnyElement {
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(c(0x05060ab3))
            .child(
                div()
                    .id("dialog")
                    .occlude()
                    .flex()
                    .flex_col()
                    .w(px(width))
                    .max_w(relative(0.94))
                    .max_h(relative(0.92))
                    .when_some(height, |d, h| d.h(px(h)))
                    .rounded(px(20.))
                    .overflow_hidden()
                    .bg(pal::card())
                    .border_1()
                    .border_color(pal::line())
                    .shadow(look::shadow())
                    .child(body),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |e, m: &MouseDownEvent, w, cx| {
                    // the dialog is centred: a press on it is not outside
                    let v = w.viewport_size();
                    let h = height.unwrap_or(v.height.as_f32());
                    let out = (m.position.x - v.width / 2.).abs() > px(width / 2.) || (m.position.y - v.height / 2.).abs() > px(h / 2.);
                    if out && e.popup.is_none() {
                        e.close_modal(cx);
                    }
                }),
            )
            .into_any_element()
    }
    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = None;
        self.popup = None;
        cx.notify();
    }
    pub fn close_button(&self, cx: Cx) -> AnyElement {
        icon_btn("x", icon::CLOSE, 30., false).tooltip(look::tip(t("Close (Esc)"))).on_click(cx.listener(|e, _, _, cx| e.close_modal(cx))).into_any_element()
    }
    /// Dialog with a title, a close button and a body that scrolls when it has to.
    pub fn titled(&self, title: &'static str, width: f32, body: Vec<AnyElement>, cx: Cx) -> AnyElement {
        let head = div().flex().flex_none().items_center().justify_between().h(px(54.)).pl(px(22.)).pr(px(12.)).child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(title)).child(self.close_button(cx));
        let body = div().id("dialog-body").flex().flex_col().gap(px(12.)).px(px(22.)).pb(px(22.)).overflow_y_scroll().children(body);
        self.dialog(width, None, div().flex().flex_col().max_h_full().child(head).child(body).into_any_element(), cx)
    }

    pub fn draw_modal(&mut self, w: &mut Window, cx: Cx) -> Option<AnyElement> {
        Some(match self.modal.clone()? {
            Modal::Settings(p) => self.settings_dialog(p, w, cx),
            Modal::Videos => self.videos_dialog(cx),
            Modal::Usb => self.usb_dialog(cx),
            Modal::CpuHelp => self.cpu_dialog(cx),
            m => self.small_dialog(m, w, cx),
        })
    }

    /// New theme, rename and delete.
    fn small_dialog(&mut self, m: Modal, w: &mut Window, cx: Cx) -> AnyElement {
        let (title, ok, tone) = match m {
            Modal::Rename => (t("Rename theme"), t("Rename"), Tone::Main),
            Modal::Delete => (t("Delete theme"), t("Delete"), Tone::Danger),
            _ => (t("New theme"), t("Create"), Tone::Main),
        };
        let body = if m == Modal::Delete {
            text(tf("Delete \"{}\" and its media? This cannot be undone.", &[&self.theme.name])).into_any_element()
        } else {
            let first = !self.fields.contains_key("dialog-name");
            let now = match self.fields.get("dialog-name") {
                Some(s) => s.field.read(cx).text.clone(),
                None if m == Modal::Rename => self.theme.name.clone(),
                None => t("My theme").into(),
            };
            let f = self.text("dialog-name", &now, t("Name"), 1, set(|_, _: String, _| ()), w, cx);
            if first {
                f.update(cx, |f, cx| f.select_all(cx));
                let h = f.read(cx).focus.clone();
                w.focus(&h, cx);
            }
            f.into_any_element()
        };
        let buttons = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .pt(px(6.))
            .child(btn("cancel", None, t("Cancel"), Tone::Plain).on_click(cx.listener(|e, _, _, cx| e.close_modal(cx))))
            .child(btn("ok", None, ok, tone).on_click(cx.listener(|e, _, _, cx| e.confirm_modal(cx))));
        self.titled(title, 400., vec![body, buttons.into_any_element()], cx)
    }

    fn usb_dialog(&mut self, cx: Cx) -> AnyElement {
        let mut b = vec![];
        match &self.usb {
            Access::Ok => b.push(text(t("The LCD is accessible.")).text_color(pal::ok()).into_any_element()),
            Access::NoPanel => b.push(text(t("No Thermaltake LCD is connected.")).into_any_element()),
            Access::Denied(node) => {
                b.push(text(tf("The LCD was found ({}), but your user is not allowed to open it. Linux needs a udev rule for that, installed once with administrator permission.", &[node])).into_any_element());
                let busy = self.usb_busy;
                let label = if busy { t("Waiting for the password…") } else { t("Grant USB access (asks for your password)") };
                let go = btn("grant", Some(icon::UNLOCK), label, Tone::Main).when(busy, |d| d.opacity(0.5)).when(!busy, |d| d.on_click(cx.listener(|e, _, _, cx| e.grant_usb(cx))));
                b.push(div().flex().child(go).into_any_element());
                b.push(look::note(t("Or run these commands in a terminal:")).into_any_element());
                let cmds = crate::usb_access::manual_commands();
                let lines = cmds.lines().map(|l| div().child(l.to_string())).collect::<Vec<_>>();
                let copy = cmds.clone();
                b.push(div().flex().flex_col().p(px(12.)).rounded(px(11.)).bg(pal::bg()).font_family(if cfg!(windows) { "Consolas" } else { "monospace" }).text_size(px(11.5)).line_height(px(18.)).children(lines).into_any_element());
                b.push(
                    div()
                        .flex()
                        .child(btn("copy", Some(icon::COPY), t("Copy"), Tone::Plain).on_click(cx.listener(move |e, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                            e.toast(t("Copied"));
                            cx.notify();
                        })))
                        .into_any_element(),
                );
            }
        }
        self.titled(t("USB permission for the LCD"), 580., b, cx)
    }

    fn cpu_dialog(&mut self, cx: Cx) -> AnyElement {
        let snap = self.hub.snapshot();
        let link = |id: &'static str, label: &'static str, url: &'static str| div().flex().child(btn(id, None, label, Tone::Plain).on_click(move |_, _, _| open_url(url))).into_any_element();
        let mut b = vec![text(t("Windows does not provide the CPU temperature without a hardware driver. The official TT LCD Screen uses a licensed copy of HWiNFO running as administrator for that.")).into_any_element()];
        if crate::cpu_sensor::bundled_lhm().is_some() {
            b.push(strong(t("ttlcd ships LibreHardwareMonitor (open source). Enable it once:")).into_any_element());
            b.push(text(t("Windows asks for administrator permission only once. LibreHardwareMonitor then starts with Windows (minimized); the first time it may ask to install the PawnIO driver: accept it.")).into_any_element());
            b.push(div().flex().child(btn("enable", Some(icon::PULSE), t("Enable CPU temperature now"), Tone::Main).on_click(cx.listener(|e, _, _, cx| e.enable_cpu_sensor(cx)))).into_any_element());
            b.push(look::note(t("Alternatives (if you prefer another program):")).into_any_element());
        } else {
            b.push(text(t("ttlcd reads automatically from one of these free programs while it is running (nothing to configure):")).into_any_element());
        }
        b.push(strong(t("Option 1: HWiNFO")).into_any_element());
        b.push(text(t("Install it, open in \"Sensors only\" mode and, in Settings, check \"Shared Memory Support\". To avoid opening it every time, also check \"Auto Start\" and \"Minimize Sensors on Startup\".")).into_any_element());
        b.push(link("hw", t("Download HWiNFO"), "https://www.hwinfo.com/download/"));
        b.push(strong(t("Option 2: LibreHardwareMonitor (open source)")).into_any_element());
        b.push(text(t("Run it as administrator and enable Options → Remote Web Server → Run (port 8085). To start it with Windows: Options → Run On Windows Startup.")).into_any_element());
        b.push(link("lhm", t("Download LibreHardwareMonitor"), "https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases"));
        b.push(match snap.get("cpu.temp") {
            Some(r) => strong(tf("Working: CPU {} °C", &[&format!("{:.0}", r.value)])).text_color(pal::ok()).into_any_element(),
            None => look::note(tf("Waiting... active sources: {}", &[&if snap.sources.is_empty() { t("none").to_string() } else { snap.sources.join(", ") }])).into_any_element(),
        });
        self.titled(t("CPU temperature on Windows"), 580., b, cx)
    }

    pub fn draw_toast(&self) -> Option<AnyElement> {
        let (m, _) = self.toast.as_ref()?;
        let pill = div()
            .flex()
            .items_center()
            .gap(px(9.))
            .max_w(px(620.))
            .px(px(16.))
            .py(px(10.))
            .rounded(px(13.))
            .bg(pal::popup())
            .border_1()
            .border_color(pal::accent().opacity(0.4))
            .shadow(look::shadow())
            .text_size(px(13.))
            .child(ic(icon::INFO, 16., pal::accent()))
            .child(div().min_w_0().child(m.clone()));
        Some(div().absolute().left_0().right_0().bottom(px(104.)).flex().justify_center().child(pill).into_any_element())
    }
}
