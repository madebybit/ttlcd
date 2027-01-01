//! Editor window (GPUI).

mod canvas;
mod controls;
mod cube;
mod dialogs;
mod editor;
mod facevideo;
mod field;
mod fonts;
mod look;
mod panels;
mod props;
mod settings;
mod thumbs;

use crate::faces::{self, Face};
use crate::ipc;
use crate::sensors::SensorHub;
use crate::store::Settings;
use crate::updater::{self, After};
use canvas::{v, Action};
use editor::{Editor, Modal};
use gpui::{prelude::*, *};
use look::pal;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

pub type IpcRx = Receiver<(ipc::Msg, Sender<String>)>;

/// Tray clicks, queued for the window's clockwork.
static TRAY_EVENTS: Mutex<Vec<crate::tray::TrayEvent>> = Mutex::new(Vec::new());
/// Tells the command listener whether the editor still runs.
static RUNNING: OnceLock<Arc<AtomicBool>> = OnceLock::new();

/// The editor draws in pieces, so that a new frame or reading only redraws its own piece.
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Top,
    Left,
    Canvas,
    Right,
}
impl Side {
    const ALL: [Side; 4] = [Side::Top, Side::Left, Side::Canvas, Side::Right];
}
pub struct Panel {
    editor: WeakEntity<Editor>,
    side: Side,
}
impl Render for Panel {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let side = self.side;
        let draw = |e: &mut Editor, cx: &mut Context<Editor>| match side {
            Side::Top => e.draw_top(w, cx),
            Side::Left => e.draw_left(w, cx),
            Side::Canvas => e.draw_canvas(w, cx),
            Side::Right => e.draw_right(w, cx),
        };
        self.editor.update(cx, draw).unwrap_or_else(|_| div().into_any_element())
    }
}

pub fn run(settings: Settings, debug: bool) {
    // single instance: focus an existing editor, or take the panel over from a background instance
    match ipc::send("show").as_deref() {
        Some("ok") => return,
        Some(_) => ipc::take_over(),
        None => {}
    }
    let gui_flag = RUNNING.get_or_init(|| Arc::new(AtomicBool::new(true)));
    let rx = Arc::new(Mutex::new(ipc::listen(gui_flag.clone())));
    let hub = SensorHub::start(crate::sensor_config(&settings));
    crate::ensure_cpu_sensor(hub.clone());
    updater::watch();
    let labels = crate::device::face_labels();
    if !labels.is_empty() {
        let used: Vec<String> = labels.iter().map(|l| settings.theme_for(l)).collect();
        faces::drop_identical_copies(&used);
    }
    let faces = Arc::new(faces::start(&settings, &hub, debug, None, labels));
    for f in faces.iter() {
        f.engine.output_enabled.store(settings.output_enabled, Ordering::Relaxed);
    }
    let (theme, dir, id) = faces::load_or_default(&settings.theme_for(&faces[0].label));
    let tray_ok = crate::tray::start(|e| {
        if e == crate::tray::TrayEvent::Open {
            crate::tray::show_main_window();
        }
        TRAY_EVENTS.lock().unwrap().push(e);
    });
    gpui_platform::application().run(move |cx: &mut App| {
        // the program goes on without a window while it is in the tray
        cx.set_quit_mode(QuitMode::Explicit);
        field::bind(cx);
        look::pal::set(&settings.gui_colors);
        look::pick_font(&cx.text_system().all_font_names());
        let editor = cx.new(|cx| Editor::new(settings, hub, faces, theme, dir, id, rx, tray_ok, cx));
        let e = editor.clone();
        cx.on_window_closed(move |cx, _| e.update(cx, |e, cx| e.window_closed(cx))).detach();
        open_window(&editor, cx);
        cx.activate(true);
    });
}

fn open_window(editor: &Entity<Editor>, cx: &mut App) {
    let editor = editor.clone();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1360.), px(860.)), cx))),
        window_min_size: Some(size(px(1060.), px(660.))),
        // tray::main_window finds the window by this title
        titlebar: Some(TitlebarOptions { title: Some("TT LCD — ttlcd".into()), appears_transparent: true, traffic_light_position: None }),
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some("ttlcd".into()),
        ..Default::default()
    };
    cx.open_window(options, |w, cx| {
        editor.update(cx, |e, cx| e.attach(w, cx));
        editor
    })
    .detach_and_log_err(cx);
}

/// Ends the program. With `keep`, a light background process goes on showing the theme.
/// `new` is the program to start instead, after an update put a new version in place.
fn finish(faces: &[Face], keep: bool, new: Option<(PathBuf, After)>) -> ! {
    if let Some(f) = RUNNING.get() {
        f.store(false, Ordering::Relaxed);
    }
    // the background process (if any) shows its own tray icon
    crate::tray::remove();
    if let Some((exe, after)) = new {
        faces::shutdown_all(faces, Duration::from_millis(1500));
        match after {
            After::Editor => updater::restart(&exe, &[]),
            After::Background => updater::restart(&exe, &["--headless".into()]),
            After::Nothing => {}
        }
    } else if keep {
        faces::release_all(faces, Duration::from_millis(300));
        crate::no_fd_leaks();
        let spawned = crate::self_exe().and_then(|exe| {
            let mut c = std::process::Command::new(exe);
            c.args(["--headless", "--after-gui"]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x0000_0008 | 0x0000_0200); // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
            }
            c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn()
        });
        if let Err(e) = spawned {
            say_err!("could not continue in the background: {e}");
            faces::shutdown_all(faces, Duration::from_millis(1500));
        }
    } else {
        faces::shutdown_all(faces, Duration::from_millis(1500));
    }
    // Everything is saved and the LCD is released. `exit` would still run the cleanup code of the
    // graphics driver while its threads are alive, which can hang with the window on the screen.
    #[cfg(unix)]
    unsafe {
        libc::_exit(0)
    }
    #[cfg(not(unix))]
    std::process::exit(0);
}

/// A picture for the window out of RGBA pixels.
fn to_image(rgba: &[u8], w: u32, h: u32) -> Option<Arc<RenderImage>> {
    // the GPU takes BGRA
    let mut px = rgba.to_vec();
    px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(w, h, px)?)])))
}

fn logo() -> Arc<RenderImage> {
    static LOGO: OnceLock<Arc<RenderImage>> = OnceLock::new();
    LOGO.get_or_init(|| {
        let i = icon_sized(128);
        to_image(&i.rgba, i.width, i.height).expect("icon size")
    })
    .clone()
}

pub struct Icon {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub fn icon() -> Icon {
    icon_sized(64)
}

/// The app icon drawn at `n` x `n` pixels (the design is laid out on a 64-pixel grid).
pub fn icon_sized(n: usize) -> Icon {
    let k = n as f32 / 64.0;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = ((x as f32 + 0.5) / k - 32.0, (y as f32 + 0.5) / k - 32.0);
            let d = (dx * dx + dy * dy).sqrt();
            let i = (y * n + x) * 4;
            let ang = dy.atan2(dx).to_degrees();
            let ring = (20.0..29.0).contains(&d) && !(45.0..135.0).contains(&ang);
            let dot = d < 9.0;
            if ring || dot {
                let t = x as f32 / n as f32;
                rgba[i..i + 4].copy_from_slice(&[(41.0 + 120.0 * t) as u8, (211.0 - 100.0 * t) as u8, 255, 255]);
            } else if d < 31.0 {
                rgba[i..i + 4].copy_from_slice(&[12, 16, 28, 255]);
            }
        }
    }
    Icon { rgba, width: n as u32, height: n as u32 }
}

impl Editor {
    fn key(&mut self, k: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let m = k.keystroke.modifiers;
        let ctrl = m.control || m.platform;
        let key = k.keystroke.key.as_str();
        // this one works even while typing
        if ctrl && key == "s" {
            self.save_and_say();
            return cx.notify();
        }
        if self.typing(w, cx) {
            return;
        }
        if key == "escape" {
            if self.popup.take().is_none() && self.modal.take().is_none() {
                self.select(vec![]);
            }
            return cx.notify();
        }
        if self.modal.is_some() {
            if key == "enter" && self.modal == Some(Modal::Delete) {
                self.confirm_modal(cx);
            }
            return;
        }
        let step = if m.shift { 10. } else { 1. };
        match (ctrl, key) {
            (true, "z") if m.shift => self.redo(cx),
            (true, "z") => self.undo(cx),
            (true, "y") => self.redo(cx),
            (true, "c") => self.act(Action::Copy, cx),
            (true, "x") => {
                self.act(Action::Copy, cx);
                self.act(Action::Delete, cx)
            }
            (true, "v") => {
                let (cw, ch) = (self.theme.width as f32, self.theme.height as f32);
                let at = self.canvas.hover.filter(|p| p.x >= 0. && p.y >= 0. && p.x <= cw && p.y <= ch).unwrap_or(v(40., 40.));
                self.act(Action::Paste(at), cx)
            }
            (true, "d") => self.act(Action::Duplicate, cx),
            (true, "a") => self.select_all(),
            (true, "g") => self.canvas.grid = !self.canvas.grid,
            (true, "0") => self.canvas.fit(),
            (false, "delete" | "backspace") => self.act(Action::Delete, cx),
            (false, "left") => self.act(Action::Nudge(v(-step, 0.)), cx),
            (false, "right") => self.act(Action::Nudge(v(step, 0.)), cx),
            (false, "up") => self.act(Action::Nudge(v(0., -step)), cx),
            (false, "down") => self.act(Action::Nudge(v(0., step)), cx),
            _ => return,
        }
        cx.notify();
    }
}

/// Edges that resize the window where the desktop does not draw a frame around it.
fn edges(w: &Window) -> Vec<AnyElement> {
    if cfg!(not(target_os = "linux")) || w.is_maximized() || w.is_fullscreen() || matches!(w.window_decorations(), Decorations::Server) {
        return vec![];
    }
    use ResizeEdge::*;
    let (t, k) = (px(5.), px(12.));
    let strip = |e: ResizeEdge, cursor: CursorStyle| div().absolute().occlude().cursor(cursor).on_mouse_down(MouseButton::Left, move |_, w, _| w.start_window_resize(e));
    let (v, h, a, b) = (CursorStyle::ResizeUpDown, CursorStyle::ResizeLeftRight, CursorStyle::ResizeUpLeftDownRight, CursorStyle::ResizeUpRightDownLeft);
    [
        strip(Top, v).top_0().left(k).right(k).h(t),
        strip(Bottom, v).bottom_0().left(k).right(k).h(t),
        strip(Left, h).left_0().top(k).bottom(k).w(t),
        strip(Right, h).right_0().top(k).bottom(k).w(t),
        strip(TopLeft, a).top_0().left_0().size(t + px(2.)),
        strip(BottomRight, a).bottom_0().right_0().size(t + px(2.)),
        strip(TopRight, b).top_0().right_0().size(t + px(2.)),
        strip(BottomLeft, b).bottom_0().left_0().size(t + px(2.)),
    ]
    .into_iter()
    .map(|d| d.into_any_element())
    .collect()
}

impl Render for Editor {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = |side: Side, style: StyleRefinement| AnyView::from(self.view(side)).cached(style);
        let full = StyleRefinement::default().h_full();
        let top = view(Side::Top, StyleRefinement::default().w_full().h(px(52.)).flex_none());
        let left = view(Side::Left, full.clone().w(px(248.)).flex_none());
        let middle = view(Side::Canvas, full.clone().flex_1().min_w_0());
        let right = view(Side::Right, full.w(px(324.)).flex_none());
        let (modal, toast) = (self.draw_modal(w, cx), self.draw_toast());
        div()
            .id("editor")
            .key_context("Editor")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|e, k: &KeyDownEvent, w, cx| e.key(k, w, cx)))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(pal::bg())
            .text_color(pal::text())
            .text_size(px(13.))
            .font_family(look::font_name())
            .child(top)
            .child(div().flex().flex_1().min_h_0().gap(px(10.)).px(px(10.)).pb(px(10.)).child(left).child(middle).child(right))
            .children(modal)
            .children(toast)
            .child(self.grab_layer(cx))
            .children(edges(w))
    }
}
