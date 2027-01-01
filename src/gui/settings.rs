//! Settings, in pages by subject.

use super::controls::{set, Item, Num, Set};
use super::editor::{open_path, open_url, Editor, Modal};
use super::facevideo;
use super::look::{self, btn, ic, icon, pal, Tone};
use crate::device::{Cmd, State};
use crate::i18n::{self, t, tf};
use crate::store::GuiColors;
use crate::theme::Color;
use crate::updater::{self, Status};
use crate::{autostart, store};
use gpui::{prelude::*, *};
use std::sync::atomic::Ordering;

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    General,
    Look,
    Lcd,
    Sensors,
    Editor,
    Video,
    Keys,
    About,
}
const PAGES: [(Page, &str, &str); 8] = [
    (Page::General, "General", icon::GEAR),
    (Page::Look, "Appearance", icon::PALETTE),
    (Page::Lcd, "LCD", icon::SCREEN),
    (Page::Sensors, "Sensors", icon::PULSE),
    (Page::Editor, "Editor", icon::GRID),
    (Page::Video, "Video", icon::FILM),
    (Page::Keys, "Shortcuts", icon::KEYS),
    (Page::About, "About", icon::INFO),
];
/// Ready-made colors of the window.
pub const LOOKS: [(&str, GuiColors); 8] = [
    ("Night blue", GuiColors::new(0x08090c, 0x111217, 0xf1f3f8, 0x29d3ff)),
    ("Violet", GuiColors::new(0x0b0910, 0x15121d, 0xf3f0fa, 0xa98bff)),
    ("Green", GuiColors::new(0x070b09, 0x101613, 0xeef6f1, 0x4ade80)),
    ("Red", GuiColors::new(0x0c0808, 0x181112, 0xf8f0f0, 0xff6b6b)),
    ("Orange", GuiColors::new(0x0c0a07, 0x17130e, 0xf8f4ee, 0xffa033)),
    ("Gray", GuiColors::new(0x1b1c1f, 0x26282c, 0xf0f1f3, 0xd5d9e0)),
    ("Black", GuiColors::new(0x000000, 0x0a0a0a, 0xffffff, 0xffffff)),
    ("Light", GuiColors::new(0xe6e9ef, 0xffffff, 0x1b1e26, 0x0068b8)),
];
const DATES: [&str; 8] = ["en_US", "en_GB", "pt_BR", "pt_PT", "es_ES", "fr_FR", "de_DE", "it_IT"];

type Cx<'a, 'b> = &'a mut Context<'b, Editor>;

/// One setting: its name and what it does on the left, the control on the right.
fn item(name: &'static str, about: &str, control: AnyElement) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(24.))
        .min_h(px(54.))
        .py(px(9.))
        .px(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(13.5)).child(name))
                .when(!about.is_empty(), |d| d.child(look::note(about.to_string()))),
        )
        .child(div().flex().flex_none().items_center().gap(px(8.)).child(control))
        .into_any_element()
}
/// Settings that belong together, in one box.
pub fn group(items: Vec<AnyElement>) -> AnyElement {
    let rows = items.into_iter().enumerate().map(|(i, x)| div().when(i > 0, |d| d.border_t_1().border_color(pal::line())).child(x));
    div().flex().flex_col().flex_none().rounded(px(14.)).bg(pal::raised()).border_1().border_color(pal::line()).children(rows).into_any_element()
}
fn wide(x: AnyElement, width: f32) -> AnyElement {
    div().flex().items_center().gap(px(8.)).w(px(width)).child(x).into_any_element()
}
fn wides(x: Vec<AnyElement>, width: f32) -> AnyElement {
    div().flex().items_center().gap(px(8.)).w(px(width)).children(x).into_any_element()
}

impl Editor {
    fn on_off(&self, id: &'static str, on: bool, set_to: Set<bool>, cx: Cx) -> AnyElement {
        div()
            .id(id)
            .cursor_pointer()
            .child(look::switch(on))
            .on_click(cx.listener(move |e, _, _, cx| {
                set_to(e, !on, cx);
                cx.notify();
            }))
            .into_any_element()
    }

    pub fn settings_dialog(&mut self, page: Page, w: &mut Window, cx: Cx) -> AnyElement {
        let nav = PAGES.iter().map(|&(p, name, icon)| {
            let on = p == page;
            div()
                .id(name)
                .flex()
                .items_center()
                .gap(px(10.))
                .h(px(36.))
                .px(px(12.))
                .rounded(px(10.))
                .text_size(px(13.5))
                .text_color(if on { pal::text() } else { pal::dim() })
                .cursor_pointer()
                .map(|d| if on { d.bg(pal::accent().opacity(0.16)) } else { d.hover(|s| s.bg(pal::hover())) })
                .child(ic(icon, 16., if on { pal::accent() } else { pal::dim() }))
                .child(t(name))
                .on_click(cx.listener(move |e, _, _, cx| {
                    e.popup = None;
                    e.modal = Some(Modal::Settings(p));
                    cx.notify();
                }))
        });
        let nav = div().flex().flex_col().flex_none().gap(px(2.)).w(px(190.)).p(px(12.)).rounded_l(px(19.)).bg(pal::bg()).child(div().px(px(12.)).pt(px(6.)).pb(px(12.)).text_size(px(17.)).font_weight(FontWeight::BOLD).child(t("Settings"))).children(nav);
        let body = match page {
            Page::General => self.page_general(w, cx),
            Page::Look => self.page_look(w, cx),
            Page::Lcd => self.page_lcd(w, cx),
            Page::Sensors => self.page_sensors(w, cx),
            Page::Editor => self.page_editor(w, cx),
            Page::Video => self.page_video(w, cx),
            Page::Keys => page_keys(),
            Page::About => self.page_about(cx),
        };
        let name = PAGES.iter().find(|p| p.0 == page).map_or("", |p| t(p.1));
        let right = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(div().flex().flex_none().items_center().justify_between().h(px(54.)).pl(px(22.)).pr(px(12.)).child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(name)).child(self.close_button(cx)))
            .child(div().id(("page", page as usize)).flex().flex_col().flex_1().min_h_0().gap(px(12.)).px(px(20.)).pb(px(20.)).overflow_y_scroll().children(body));
        self.dialog(860., Some(600.), div().flex().size_full().child(nav).child(right).into_any_element(), cx)
    }

    fn page_general(&mut self, w: &mut Window, cx: Cx) -> Vec<AnyElement> {
        let lang = self.s.language.clone();
        let shown = i18n::LANGUAGES.iter().find(|l| l.0 == lang).map_or("English", |l| l.1).to_string();
        let set_lang = set(|e: &mut Editor, v: String, cx| {
            i18n::set_lang(&v);
            e.s.language = v;
            e.fields.clear();
            e.fonts = super::fonts::scan_fonts();
            cx.notify()
        });
        let lang = self.list("s-lang", shown, |_| Editor::languages(), &lang, set_lang, w, cx);
        let code = self.s.locale_code().to_string();
        let set_date = set(|e: &mut Editor, v: String, cx| {
            e.s.locale = v;
            for f in e.faces.iter() {
                *f.engine.locale.lock().unwrap() = e.s.locale();
                f.engine.poke();
            }
            cx.notify()
        });
        let date = self.list("s-date", code.clone(), |_| DATES.iter().map(|d| Item::new(*d, *d)).collect(), &code, set_date, w, cx);
        let auto = self.on_off("s-auto", self.autostart, set(|e, on, _| match autostart::set(on) {
            Ok(()) => e.autostart = on,
            Err(err) => e.toast(tf("Failed: {}", &[&err])),
        }), cx);
        let keep = self.on_off("s-keep", self.s.keep_running_on_close, set(|e, on, _| e.s.keep_running_on_close = on), cx);
        let tray = self.on_off("s-tray", self.s.minimize_to_tray, set(|e, on, _| e.s.minimize_to_tray = on), cx);
        let light = self.on_off("s-light", self.s.tray_saves_memory, set(|e, on, _| e.s.tray_saves_memory = on), cx);
        let mut start = vec![
            item(t("Start with the system"), t("the theme shows on the LCD without opening this window"), auto),
            item(t("Keep running when the window closes"), t("the theme stays on the LCD, in the background"), keep),
            item(t("Minimize to the tray"), t("the minimize button hides the window next to the clock"), tray),
        ];
        if self.s.minimize_to_tray {
            start.push(item(t("Save memory when minimized"), t("closes the editor and leaves only the theme running; the LCD may blink when minimizing and reopening"), light));
        }
        vec![
            group(vec![item(t("Language"), "", wide(lang, 200.)), item(t("Date language"), t("names of days and months on the LCD"), wide(date, 200.))]),
            group(start),
            self.updates(cx),
        ]
    }

    fn updates(&mut self, cx: Cx) -> AnyElement {
        let auto = self.on_off("s-update", self.s.auto_update, set(|e, on, _| {
            e.s.auto_update = on;
            updater::AUTO.store(on, Ordering::Relaxed);
        }), cx);
        let st = updater::status();
        let about = match &st {
            Status::Idle => String::new(),
            Status::Checking => t("looking for a new version…").into(),
            Status::UpToDate => t("this is the newest version").into(),
            Status::Available(v) => tf("version {} is available", &[v]),
            Status::Manual(v) => tf("version {} is available; download it from the project page", &[v]),
            Status::Downloading(v, p) => tf("downloading version {}: {}%", &[v, p]),
            Status::Ready(v) => tf("version {} is ready and will be installed when you close ttlcd", &[v]),
            Status::Installing => t("Updating…").into(),
            Status::Failed(e) => tf("Failed: {}", &[e]),
        };
        let button = match &st {
            Status::Checking | Status::Downloading(..) | Status::Installing => btn("s-check", None, t("Check now"), Tone::Plain).opacity(0.4),
            Status::Available(_) | Status::Ready(_) => btn("s-check", None, t("Update now"), Tone::Main).on_click(cx.listener(|e, _, _, cx| e.update_now(cx))),
            Status::Manual(_) => btn("s-check", None, t("Open"), Tone::Main).on_click(cx.listener(|e, _, _, cx| e.update_now(cx))),
            _ => btn("s-check", None, t("Check now"), Tone::Plain).on_click(cx.listener(|_, _, _, cx| {
                updater::check(false);
                cx.notify()
            })),
        };
        group(vec![
            item(t("Update automatically"), t("looks for a new version on GitHub once a day and installs it when you close ttlcd"), auto),
            item(t("Installed version"), &[env!("CARGO_PKG_VERSION"), &about].join(if about.is_empty() { "" } else { " · " }), button.into_any_element()),
        ])
    }

    fn page_look(&mut self, w: &mut Window, cx: Cx) -> Vec<AnyElement> {
        let now = self.s.gui_colors;
        let cards: Vec<AnyElement> = LOOKS.iter().enumerate().map(|(i, &(name, g))| {
            let on = g == now;
            let col = super::controls::to_hsla;
            let bar = |x: Color, width: f32| div().h(px(5.)).w(px(width)).rounded_full().bg(col(x));
            div()
                .id(("look", i))
                .flex()
                .flex_col()
                .gap(px(7.))
                .w(px(139.))
                .cursor_pointer()
                .child(
                    div()
                        .p(px(9.))
                        .rounded(px(11.))
                        .border_2()
                        .border_color(if on { pal::accent() } else { pal::line() })
                        .bg(col(g.background))
                        .child(div().flex().flex_col().gap(px(7.)).p(px(9.)).rounded(px(7.)).bg(col(g.panels)).child(bar(g.text, 54.)).child(bar(g.text, 34.).opacity(0.6)).child(bar(g.accent, 70.))),
                )
                .child(div().text_size(px(12.5)).text_color(if on { pal::text() } else { pal::dim() }).child(t(name)))
                .on_click(cx.listener(move |e, _, _, cx| e.set_colors(g, cx)))
                .into_any_element()
        }).collect();
        let ready = div().flex().flex_wrap().gap(px(12.)).p(px(16.)).children(cards).into_any_element();
        type Part = fn(&mut GuiColors) -> &mut Color;
        let parts: [(&str, &'static str, &str, Part); 4] = [
            ("gui-accent", "Accent", "buttons, switches and what is selected", |g| &mut g.accent),
            ("gui-bg", "Window background", "behind the panels", |g| &mut g.background),
            ("gui-card", "Panels", "the cards, menus and this window", |g| &mut g.panels),
            ("gui-text", "Text", "if it cannot be read on the panels, black or white is used", |g| &mut g.text),
        ];
        let mut rows = vec![];
        for (id, name, about, part) in parts {
            let mut g = now;
            let v = *part(&mut g);
            let pick = self.color(id, v, set(move |e: &mut Editor, v: Color, cx| {
                let mut g = e.s.gui_colors;
                *part(&mut g) = v.with_alpha(255);
                e.set_colors(g, cx)
            }), w, cx);
            rows.push(item(t(name), t(about), pick));
        }
        vec![look::note(t("Colors of this window only; the themes on the LCD do not change.")).px(px(4.)).into_any_element(), group(vec![ready]), group(rows)]
    }

    fn set_colors(&mut self, g: GuiColors, cx: &mut Context<Self>) {
        self.s.gui_colors = g;
        pal::set(&g);
        cx.notify();
    }

    fn page_lcd(&mut self, w: &mut Window, cx: Cx) -> Vec<AnyElement> {
        let stream = self.on_off("s-out", self.engine.output_enabled.load(Ordering::Relaxed), set(|e, on, cx| e.set_output(on, cx)), cx);
        let bright = self.slider("s-bright", self.s.brightness as f32, Num::new(0., 100., 1.).suf("%"), set(|e, v: f32, cx| {
            e.s.brightness = v as u8;
            cx.notify()
        }), w, cx);
        let on = self.on_off("s-screen", !self.suspended, set(|e, on: bool, cx| e.set_suspended(!on, cx)), cx);
        let mut image = vec![item(t("Brightness"), "", wides(bright, 260.))];
        // MineCube faces keep the rotation they report; only single panels offer it
        if !self.multi() && self.faces[0].label.is_empty() {
            let now = [0u16, 90, 180, 270].iter().position(|d| *d == self.rotation()).unwrap_or(0);
            let r = self.choice("s-rot", &[(None, "0°"), (None, "90°"), (None, "180°"), (None, "270°")], now, set(|e, i: usize, cx| e.set_rotation(i as u16 * 90, cx)), cx);
            image.push(item(t("Rotation"), t("turns the picture to match how the pump was mounted"), wide(r, 260.)));
        }
        let q = self.slider("s-jpeg", self.s.jpeg_quality as f32, Num::new(40., 100., 0.4), set(|e, v: f32, cx| {
            e.s.jpeg_quality = v as u8;
            for f in e.faces.iter() {
                f.engine.quality.store(v as u32, Ordering::Relaxed);
            }
            cx.notify()
        }), w, cx);
        image.push(item(t("JPEG quality"), t("higher is sharper and sends more data"), wides(q, 260.)));
        let mut power = vec![item(t("Stream to the LCD"), t("sends the theme to the cooler"), stream), item(t("Screen on"), t("turns the LCD on and off; themes are kept"), on)];
        power.extend(self.idle_item(cx));
        let mut more = vec![];
        more.extend(self.lcd_videos_item(cx));
        let hide = self.on_off("s-hide", self.s.hide_device_id, set(|e, on, _| e.s.hide_device_id = on), cx);
        more.push(item(t("Hide the serial number"), t("also the firmware version; useful for screenshots"), hide));
        vec![group(power), group(image), group(more)]
    }

    /// Name of the boot and standby videos window, and whether it can open now. None when the
    /// connected panel does not store videos.
    pub fn lcd_videos(&self) -> Option<(&'static str, bool)> {
        if facevideo::is_th360(&self.faces) {
            return Some((t("Screen videos"), self.dev.status().state == State::Ready));
        }
        self.cube_present().then(|| (t("Face videos"), true))
    }

    /// What the panel shows with nothing streaming; None when it does not have the setting.
    pub fn idle_item(&self, cx: Cx) -> Option<AnyElement> {
        let now = self.faces.iter().find_map(|f| f.dev.status().idle_standby)?;
        let cur = self.s.idle_standby.unwrap_or(now);
        let c = self.choice("s-idle", &[(None, t("Standby video")), (None, t("Screen off"))], !cur as usize, set(move |e, i: usize, cx| {
            let v = i == 0;
            if v != cur {
                e.s.idle_standby = Some(v);
                for f in e.faces.iter() {
                    f.dev.send(Cmd::IdleStandby(v));
                }
            }
            cx.notify()
        }), cx);
        Some(item(t("When nothing is streaming"), t("what the LCD shows with this app closed"), wide(c, 260.)))
    }

    fn lcd_videos_item(&self, cx: Cx) -> Option<AnyElement> {
        let (name, ready) = self.lcd_videos()?;
        let b = btn("s-videos", Some(icon::FILM), t("Open"), Tone::Plain).when(!ready, |d| d.opacity(0.4)).when(ready, |d| {
            d.on_click(cx.listener(|e, _, _, cx| {
                e.modal = Some(Modal::Videos);
                cx.notify()
            }))
        });
        Some(item(name, t("the boot and standby videos stored in the cooler"), b.into_any_element()))
    }

    fn page_sensors(&mut self, w: &mut Window, cx: Cx) -> Vec<AnyElement> {
        let apply = |e: &Editor| *e.hub.cfg.lock().unwrap() = crate::sensor_config(&e.s);
        let ms = self.slider("s-ms", self.s.sensor_interval_ms as f32, Num::new(250., 5000., 10.).suf(" ms"), set(move |e, v: f32, cx| {
            e.s.sensor_interval_ms = (v / 50.).round() as u64 * 50;
            apply(e);
            cx.notify()
        }), w, cx);
        let url = self.s.lhm_url.clone();
        let url = self.text("s-lhm", &url, "http://127.0.0.1:8085", 1, set(move |e, v: String, _| {
            e.s.lhm_url = v;
            apply(e)
        }), w, cx);
        let snap = self.hub.snapshot();
        let sources = if snap.sources.is_empty() { t("none").to_string() } else { snap.sources.join(", ") };
        let mut b = vec![
            group(vec![item(t("Sensor interval"), t("how often temperatures and usage are read"), wides(ms, 280.))]),
            group(vec![
                item(t("Active sources"), &tf("{} sensors found", &[&snap.order.len()]), div().max_w(px(280.)).text_size(px(13.)).text_color(pal::accent()).child(sources).into_any_element()),
                item("LibreHardwareMonitor", t("address of its web server; only needed when it is not the standard one"), wide(div().w_full().child(url).into_any_element(), 280.)),
            ]),
        ];
        if cfg!(windows) {
            let x = btn("s-cpu", Some(icon::PULSE), t("How to enable"), Tone::Plain).on_click(cx.listener(|e, _, _, cx| {
                e.modal = Some(Modal::CpuHelp);
                cx.notify()
            }));
            b.push(group(vec![item(t("CPU temperature"), t("Windows needs a helper program for it"), x.into_any_element())]));
        }
        b
    }

    fn page_editor(&mut self, w: &mut Window, cx: Cx) -> Vec<AnyElement> {
        let grid = self.on_off("s-grid", self.canvas.grid, set(|e, on, _| e.canvas.grid = on), cx);
        let snap = self.on_off("s-snap", self.canvas.snap, set(|e, on, _| e.canvas.snap = on), cx);
        let guides = self.on_off("s-guides", self.canvas.guides_on, set(|e, on, _| e.canvas.guides_on = on), cx);
        let size = self.slider("s-gsize", self.s.snap_grid, Num::new(2., 100., 0.3).suf(" px"), set(|e, v, cx| {
            e.s.snap_grid = v;
            cx.notify()
        }), w, cx);
        vec![group(vec![
            item(t("Show the grid"), "Ctrl+G", grid),
            item(t("Snap to grid"), t("items move in steps of the grid"), snap),
            item(t("Grid size"), "", wides(size, 260.)),
            item(t("Smart guides"), t("lines items up with each other; hold Alt to turn off while moving"), guides),
        ])]
    }

    fn page_video(&mut self, w: &mut Window, cx: Cx) -> Vec<AnyElement> {
        let set_path = |e: &mut Editor, v: String, cx: &mut Context<Editor>| {
            e.s.ffmpeg = v;
            for f in e.faces.iter() {
                *f.engine.ffmpeg.lock().unwrap() = crate::ffmpeg_of(&e.s);
                f.engine.poke();
            }
            cx.notify()
        };
        let path = self.s.ffmpeg.clone();
        let f = self.text("s-ffmpeg", &path, t("automatic"), 1, set(set_path), w, cx);
        let pick = self.tool("s-pick", icon::FOLDER, t("Choose…"), false, cx, move |e, _, cx| e.pick_file(|| rfd::FileDialog::new().pick_file(), cx, move |e, p, cx| set_path(e, p.to_string_lossy().to_string(), cx)));
        let found = crate::ffmpeg_of(&self.s);
        let about = found.map(|p| tf("using {}", &[&p.display()])).unwrap_or(t("not found: videos will not play").into());
        let mut page: Vec<AnyElement> = self.lcd_videos_item(cx).map(|i| group(vec![i])).into_iter().collect();
        page.extend([
            group(vec![item("ffmpeg", &about, wides(vec![div().flex_1().min_w_0().child(f).into_any_element(), pick], 300.))]),
            look::note(t("ffmpeg plays the videos in themes. GIFs work without it.")).px(px(4.)).into_any_element(),
        ]);
        page
    }

    fn page_about(&mut self, cx: Cx) -> Vec<AnyElement> {
        let open = btn("s-data", Some(icon::FOLDER), t("Open"), Tone::Plain).on_click(|_, _, _| open_path(&store::config_dir()));
        let site = btn("s-site", None, t("Open"), Tone::Plain).on_click(|_, _, _| open_url("https://github.com/madebybit/ttlcd"));
        let _ = cx;
        vec![
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .p(px(6.))
                .child(img(super::logo()).size(px(52.)))
                .child(div().flex().flex_col().gap(px(2.)).child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child("ttlcd")).child(look::note(tf("version {}", &[&env!("CARGO_PKG_VERSION")]))))
                .into_any_element(),
            group(vec![item(t("Data folder"), &store::config_dir().display().to_string(), open.into_any_element()), item(t("Project page"), "github.com/madebybit/ttlcd", site.into_any_element())]),
            look::note(t("Close the original TT LCD Screen: only one program can use the panel.")).px(px(4.)).into_any_element(),
        ]
    }
}

fn page_keys() -> Vec<AnyElement> {
    let part = |title: &'static str, rows: &[(&'static str, &'static str)]| {
        let rows = rows.iter().map(|(k, what)| {
            let cap = div().flex_none().w(px(190.)).child(div().flex().child(div().px(px(8.)).py(px(3.)).rounded(px(7.)).bg(pal::field()).border_1().border_color(pal::line()).text_size(px(12.)).child(*k)));
            div().flex().items_center().gap(px(12.)).px(px(16.)).py(px(5.)).child(cap).child(div().flex_1().text_size(px(13.)).text_color(pal::dim()).child(*what))
        });
        div().flex().flex_col().flex_none().py(px(10.)).rounded(px(14.)).bg(pal::raised()).border_1().border_color(pal::line()).child(div().px(px(16.)).pb(px(6.)).child(look::title(title))).children(rows).into_any_element()
    };
    vec![
        part(
            t("On the screen"),
            &[
                (t("Click"), t("select; with Shift, add to the selection")),
                (t("Drag an empty area"), t("select everything in the box")),
                (t("Drag a handle"), t("resize; Shift keeps the proportions")),
                (t("Round handle"), t("rotate; Shift goes in 15° steps")),
                (t("Alt while moving"), t("turns the smart guides off")),
                (t("Arrows"), t("move 1 px; with Shift, 10 px")),
                (t("Ctrl + wheel"), t("zoom")),
                (t("Middle button"), t("move the view")),
                (t("Right click"), t("order, duplicate, lock, delete")),
            ],
        ),
        part(
            t("Editing"),
            &[
                ("Ctrl+Z / Ctrl+Y", t("undo and redo")),
                ("Ctrl+C / X / V", t("copy, cut and paste")),
                ("Ctrl+D", t("duplicate")),
                ("Ctrl+A", t("select all")),
                ("Del", t("delete")),
                ("Ctrl+S", t("save")),
                ("Ctrl+G", t("show the grid")),
                ("Ctrl+0", t("fit to the window")),
            ],
        ),
        part(t("Text with live values"), &[("{cpu.temp}", t("value, no decimals")), ("{cpu.temp:1}", t("1 decimal")), ("{gpu.usage:u}", t("with unit")), ("{time:%H:%M}", t("time")), ("{date:%d/%m}", t("date"))]),
        look::note(t("Drop images, GIFs and videos on the window to add them; drop a theme.json to import a theme.")).px(px(4.)).into_any_element(),
    ]
}
