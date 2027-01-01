//! Editor state and everything it can do to themes, settings and the panel. The screens
//! (`panels`, `props`, `settings`...) only read this state and call these methods.

use super::canvas::{Action, Canvas, V};
use super::controls::{Grab, Popup, Slot};
use super::{cube, facevideo, fonts, look, props, thumbs, IpcRx, Panel, Side, TRAY_EVENTS};
use crate::device::{Cmd, DeviceHandle, State};
use crate::engine::Engine;
use crate::faces::{self, Face};
use crate::i18n::{t, tf};
use crate::sensors::SensorHub;
use crate::store::{self, Settings, ThemeEntry};
use crate::theme::*;
use crate::updater::{self, After, Status};
use crate::usb_access::Access;
use crate::{autostart, ipc};
use gpui::{prelude::*, *};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Dialogs drawn over the editor.
#[derive(Clone, PartialEq)]
pub enum Modal {
    Rename,
    Delete,
    NewTheme,
    Settings(super::settings::Page),
    Videos,
    Usb,
    CpuHelp,
}

pub struct Editor {
    pub s: Settings,
    saved_settings: Settings,
    pub hub: Arc<SensorHub>,
    pub faces: Arc<Vec<Face>>,
    /// index of the face being edited (`faces.len()` = the "All" tab); `dev` and `engine`
    /// belong to it, or to the first face on the "All" tab
    pub cur: usize,
    pub dev: DeviceHandle,
    pub engine: Arc<Engine>,
    pub themes: Vec<ThemeEntry>,
    pub theme_id: String,
    pub theme: Theme,
    pub dir: PathBuf,
    committed: Theme,
    pub saved: Theme,
    last_change: Instant,
    undo: Vec<Theme>,
    redo: Vec<Theme>,
    pub sel: Vec<u64>,
    clip: Vec<Widget>,
    pub canvas: Canvas,
    /// Last frame of the render engine, as shown on the canvas.
    pub frame: Option<Arc<RenderImage>>,
    frame_seq: u64,
    frame_raw: Vec<u8>,
    pub thumbs: thumbs::Thumbs,
    pub fonts: Vec<fonts::FontEntry>,
    pub toast: Option<(String, Instant)>,
    started: Instant,
    pub modal: Option<Modal>,
    pub rename_layer: Option<u64>,
    ipc: Arc<Mutex<Option<IpcRx>>>,
    pub autostart: bool,
    pub suspended: bool,
    pub tray_ok: bool,
    /// When a MineCube face was last seen connected.
    cube_seen: Option<Instant>,
    /// The window is in the tray (on Linux it does not exist meanwhile).
    hidden: bool,
    /// The window's frames reach the screen: not minimized nor fully covered.
    visible: bool,
    pub usb: Access,
    usb_checked: Instant,
    usb_prompted: bool,
    usb_result: Arc<Mutex<Option<Result<(), String>>>>,
    pub usb_busy: bool,
    cpu_busy: bool,
    pub face_videos: facevideo::FaceVideos,
    pub cube: cube::CubeView,
    // ---- window
    pub focus: FocusHandle,
    pub win: Option<AnyWindowHandle>,
    views: Vec<Entity<Panel>>,
    pub fields: HashMap<String, Slot>,
    /// Number being typed in, by control id.
    pub editing: Option<String>,
    pub grab: Option<Grab>,
    pub popup: Option<Popup>,
    pub popup_closed: Option<(String, Instant)>,
    /// What is typed in the open list's search box.
    pub filter: String,
    pub sensor_filter: String,
    /// Hue, saturation and value shown by the open colour picker (kept while the colour is grey).
    pub hsv: [f32; 3],
    pub closed_sections: Vec<&'static str>,
    pub sensors_tab: bool,
    seen: (u64, String),
    seen_update: Status,
    /// The update button was clicked: install as soon as the download ends.
    update_now: bool,
    /// Brightness last sent to the panel.
    sent_brightness: u8,
}

impl Editor {
    #[allow(clippy::too_many_arguments)]
    pub fn new(mut s: Settings, hub: Arc<SensorHub>, faces: Arc<Vec<Face>>, theme: Theme, dir: PathBuf, id: String, ipc: Arc<Mutex<Option<IpcRx>>>, tray_ok: bool, cx: &mut Context<Self>) -> Self {
        let (dev, engine) = (faces[0].dev.clone(), faces[0].engine.clone());
        let me = cx.entity();
        let views = Side::ALL.iter().map(|&side| cx.new(|_| Panel { editor: me.downgrade(), side })).collect();
        // any change to the editor draws every panel again; frames and readings only draw theirs
        cx.observe_self(|e, cx| e.redraw(&Side::ALL, cx)).detach();
        cx.spawn(async move |e, cx| loop {
            let Ok(wait) = e.update(cx, |e, cx| e.tick(cx)) else { break };
            cx.background_executor().timer(wait).await;
        })
        .detach();
        let sent_brightness = s.brightness;
        let saved_settings = s.clone();
        s.pin_faces(faces.iter().map(|f| f.label.as_str()));
        Self {
            saved_settings,
            s,
            hub,
            faces,
            cur: 0,
            dev,
            engine,
            themes: store::list_themes(),
            theme_id: id,
            committed: theme.clone(),
            saved: theme.clone(),
            theme,
            dir,
            last_change: Instant::now(),
            undo: vec![],
            redo: vec![],
            sel: vec![],
            clip: vec![],
            canvas: Canvas::default(),
            frame: None,
            frame_seq: 0,
            frame_raw: vec![],
            thumbs: Default::default(),
            fonts: fonts::scan_fonts(),
            toast: None,
            started: Instant::now(),
            modal: None,
            rename_layer: None,
            ipc,
            autostart: autostart::enabled(),
            suspended: false,
            tray_ok,
            cube_seen: None,
            hidden: false,
            visible: true,
            usb: Access::Ok,
            usb_checked: Instant::now() - Duration::from_secs(10),
            usb_prompted: false,
            usb_result: Default::default(),
            usb_busy: false,
            cpu_busy: false,
            face_videos: Default::default(),
            cube: Default::default(),
            focus: cx.focus_handle(),
            win: None,
            views,
            fields: HashMap::new(),
            editing: None,
            grab: None,
            popup: None,
            popup_closed: None,
            filter: String::new(),
            sensor_filter: String::new(),
            hsv: [0.; 3],
            closed_sections: vec!["Effects"],
            sensors_tab: false,
            seen: (0, String::new()),
            seen_update: Status::Idle,
            update_now: false,
            sent_brightness,
        }
    }

    pub fn view(&self, side: Side) -> Entity<Panel> {
        self.views[side as usize].clone()
    }
    pub fn redraw(&self, sides: &[Side], cx: &mut Context<Self>) {
        for &s in sides {
            self.views[s as usize].update(cx, |_, cx| cx.notify());
        }
    }

    // ---------- faces ----------
    pub fn set_suspended(&mut self, off: bool, cx: &mut Context<Self>) {
        self.suspended = off;
        crate::tray::SCREEN_OFF.store(off, Ordering::Relaxed);
        for f in self.faces.iter() {
            f.dev.send(if off { Cmd::Suspend } else { Cmd::Resume });
        }
        cx.notify();
    }

    pub fn multi(&self) -> bool {
        self.faces.len() > 1
    }

    /// True while a MineCube is attached: more than one face, and one of them connected within
    /// the last few seconds (faces briefly reconnect after a pause or restart). The cube pane,
    /// the face tabs and the Face videos window show only then.
    pub fn cube_present(&self) -> bool {
        self.faces.iter().filter(|f| !f.label.is_empty()).count() > 1 && self.cube_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(5))
    }

    pub fn all_tab(&self) -> bool {
        self.cur >= self.faces.len()
    }

    /// Label of the tab being edited: a face label, `faces::ALL`, or "" on single panels.
    pub fn cur_label(&self) -> String {
        if self.all_tab() { faces::ALL.to_string() } else { self.faces[self.cur].label.clone() }
    }

    /// Theme ids shown on the faces other than the one being edited (none on the "All" tab).
    fn other_theme_ids(&self) -> Vec<String> {
        if self.all_tab() {
            return vec![];
        }
        let me = &self.faces[self.cur].label;
        self.faces.iter().filter(|f| &f.label != me).map(|f| self.s.theme_for(&f.label)).collect()
    }

    /// Makes face `i` (or the "All" tab when `i == faces.len()`) the one being edited.
    pub fn select_face(&mut self, i: usize, cx: &mut Context<Self>) {
        if i == self.cur || i > self.faces.len() || (i == self.faces.len() && !self.multi()) {
            return;
        }
        self.save_now();
        self.cur = i;
        if i < self.faces.len() {
            self.cube.show(&self.faces[i].label);
        } else {
            self.cube.show_all();
        }
        let f = &self.faces[i.min(self.faces.len() - 1)];
        self.dev = f.dev.clone();
        self.engine = f.engine.clone();
        self.frame_seq = u64::MAX;
        let ids: Vec<String> = self.faces.iter().map(|f| self.s.theme_for(&f.label)).collect();
        if self.all_tab() && ids.windows(2).any(|w| w[0] != w[1]) {
            self.toast(t("The faces show different themes: pick a theme to put it on all four"));
        }
        let id = faces::load_or_default(&ids[i.min(ids.len() - 1)]).2;
        self.refresh_themes();
        self.theme_id.clear();
        self.switch_theme(&id, cx);
    }

    /// First edit on a MineCube of a plain theme (no face suffix), or of a theme that faces
    /// outside the tab also show: the tab moves to its own copy ("<theme> (Front)", or
    /// "<theme> (All)" on every face), so plain themes and the other faces stay unchanged.
    fn copy_on_write(&mut self) {
        if !self.multi() {
            return;
        }
        let plain = faces::base_name(&self.saved.name) == self.saved.name;
        let shared = !self.all_tab() && self.other_theme_ids().contains(&self.theme_id);
        if !plain && !shared {
            return;
        }
        let label = self.cur_label();
        let want = faces::unique_name(faces::base_name(&self.saved.name), &label);
        match store::duplicate_theme(&self.theme_id, &want) {
            Ok(nid) => {
                let Some((saved, dir)) = store::load_theme(&nid) else { return };
                let old = self.saved.name.clone();
                for t in self.undo.iter_mut().chain(self.redo.iter_mut()).chain([&mut self.theme, &mut self.committed]) {
                    if t.name == old {
                        t.name = want.clone();
                    }
                }
                self.saved = saved;
                self.dir = dir;
                self.theme_id = nid.clone();
                self.s.active_theme = nid.clone();
                let labels: Vec<String> = if self.all_tab() { self.faces.iter().map(|f| f.label.clone()).collect() } else { vec![label] };
                for l in labels {
                    self.s.face_themes.insert(l, nid.clone());
                }
                self.refresh_themes();
            }
            Err(e) => self.toast(tf("Failed: {}", &[&e])),
        }
    }

    pub fn toast(&mut self, m: impl Into<String>) {
        self.toast = Some((m.into(), Instant::now()));
    }

    // ---------- theme state ----------
    /// Changes the theme as one edit: shown on the panel at once, undoable and saved shortly after.
    pub fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Theme)) {
        let before = self.theme.clone();
        f(&mut self.theme);
        self.edited(before, cx);
    }
    pub fn edit_widget(&mut self, id: u64, cx: &mut Context<Self>, f: impl FnOnce(&mut Widget)) {
        self.edit(cx, |t| {
            if let Some(w) = t.get_mut(id) {
                f(w)
            }
        });
    }
    fn edited(&mut self, before: Theme, cx: &mut Context<Self>) {
        if self.theme != before {
            self.last_change = Instant::now();
            // a rename is not an edit of the theme's content
            let mut renamed = before;
            renamed.name = self.theme.name.clone();
            if renamed != self.theme {
                self.copy_on_write();
            }
            self.push_engine();
        }
        cx.notify();
    }

    /// Sends the edited theme to every face showing it.
    fn push_engine(&self) {
        for f in self.faces.iter().filter(|f| self.s.theme_for(&f.label) == self.theme_id || Arc::ptr_eq(&f.engine, &self.engine)) {
            f.engine.set_theme(self.theme.clone(), self.dir.clone());
        }
    }

    pub fn save_now(&mut self) {
        if self.theme != self.saved {
            match store::save_theme(&self.dir, &self.theme) {
                Ok(()) => {
                    if self.theme.name != self.saved.name {
                        self.refresh_themes();
                    }
                    self.saved = self.theme.clone()
                }
                Err(e) => self.toast(tf("Error saving: {}", &[&e])),
            }
        }
        if self.s != self.saved_settings {
            let _ = self.s.save();
            self.saved_settings = self.s.clone();
        }
    }

    /// Theme list click: the tab shows the picked theme; a copy is made only on the first edit.
    pub fn switch_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        self.save_now();
        if let Some((t, d)) = store::load_theme(id) {
            self.theme = t;
            self.dir = d;
            self.theme_id = id.to_string();
            self.committed = self.theme.clone();
            self.saved = self.theme.clone();
            self.undo.clear();
            self.redo.clear();
            self.select(vec![]);
            self.s.active_theme = id.to_string();
            if self.all_tab() {
                for f in self.faces.iter() {
                    self.s.face_themes.insert(f.label.clone(), id.to_string());
                }
            } else if self.multi() {
                let label = self.faces[self.cur].label.clone();
                self.s.face_themes.insert(label, id.to_string());
            }
            self.push_engine();
        }
        cx.notify();
    }

    pub fn refresh_themes(&mut self) {
        self.themes = store::list_themes();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.theme != self.committed
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.commit();
        if let Some(t) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.theme, t));
            self.restored(cx);
        }
    }
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.commit();
        if let Some(t) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.theme, t));
            self.restored(cx);
        }
    }
    fn restored(&mut self, cx: &mut Context<Self>) {
        self.committed = self.theme.clone();
        self.last_change = Instant::now();
        self.sel.retain(|id| self.theme.get(*id).is_some());
        self.push_engine();
        cx.notify();
    }
    /// Closes the undo step in progress.
    fn commit(&mut self) {
        if self.theme != self.committed {
            self.undo.push(std::mem::replace(&mut self.committed, self.theme.clone()));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    // ---------- widgets ----------
    /// Changes the selection. Text boxes of the widget left behind are dropped.
    pub fn select(&mut self, ids: Vec<u64>) {
        if self.sel != ids {
            self.sel = ids;
            self.fields.retain(|k, _| !k.starts_with("w:"));
            self.editing = None;
        }
    }

    pub fn add_widget(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        let (x, y) = (self.theme.width as f32 / 2.0, self.theme.height as f32 / 2.0);
        let mut w = props::new_widget(kind, x, y);
        if !matches!(kind, "image" | "media") {
            return self.insert(w, cx);
        }
        self.pick_media(kind == "image", cx, move |e, name, cx| {
            if let WidgetKind::Image { path, .. } | WidgetKind::Media { path, .. } = &mut w.kind {
                *path = name;
            }
            e.insert(w, cx);
        });
    }
    pub fn insert(&mut self, w: Widget, cx: &mut Context<Self>) {
        let mut id = 0;
        self.edit(cx, |t| id = t.add(w));
        self.select(vec![id]);
    }

    /// Asks for a file without blocking the window; `done` gets the chosen path.
    pub fn pick_file(&mut self, dialog: impl FnOnce() -> Option<PathBuf> + Send + 'static, cx: &mut Context<Self>, done: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static) {
        let picked = cx.background_executor().spawn(async move { dialog() });
        cx.spawn(async move |e, cx| {
            if let Some(p) = picked.await {
                let _ = e.update(cx, |e, cx| {
                    done(e, p, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Picks a media file and copies it into the theme folder; `done` gets the stored name.
    pub fn pick_media(&mut self, only_images: bool, cx: &mut Context<Self>, done: impl FnOnce(&mut Self, String, &mut Context<Self>) + 'static) {
        let theme = self.theme_id.clone();
        self.pick_file(
            move || rfd::FileDialog::new().add_filter(t("Media"), if only_images { props::IMAGE_EXT } else { props::MEDIA_EXT }).pick_file(),
            cx,
            move |e, p, cx| {
                // another theme was opened while the dialog was up
                if e.theme_id != theme {
                    return;
                }
                match store::import_media(&e.dir, &p) {
                    Ok(n) => done(e, n, cx),
                    Err(err) => e.toast(tf("Failed to import: {}", &[&err])),
                }
            },
        );
    }

    pub fn act(&mut self, a: Action, cx: &mut Context<Self>) {
        use super::canvas::Action::*;
        let before = self.theme.clone();
        match a {
            Delete => {
                let sel = self.sel.clone();
                self.theme.widgets.retain(|w| !sel.contains(&w.id) || w.locked);
                self.select(vec![]);
            }
            Duplicate => {
                let copies: Vec<Widget> = self.theme.widgets.iter().filter(|w| self.sel.contains(&w.id)).cloned().collect();
                let mut ids = vec![];
                for mut w in copies {
                    w.x += 20.0;
                    w.y += 20.0;
                    w.name = tf("{} copy", &[&w.name]);
                    w.locked = false;
                    ids.push(self.theme.add(w));
                }
                self.select(ids);
            }
            Copy => {
                self.clip = self.theme.widgets.iter().filter(|w| self.sel.contains(&w.id)).cloned().collect();
                self.toast(tf("{} item(s) copied", &[&self.clip.len()]));
            }
            Paste(at) => {
                let x0 = self.clip.iter().map(|w| w.x).fold(f32::MAX, f32::min);
                let y0 = self.clip.iter().map(|w| w.y).fold(f32::MAX, f32::min);
                let mut ids = vec![];
                for mut w in self.clip.clone() {
                    w.x = (at.x + w.x - x0).round();
                    w.y = (at.y + w.y - y0).round();
                    ids.push(self.theme.add(w));
                }
                if !ids.is_empty() {
                    self.select(ids);
                }
            }
            Lock => {
                let all_locked = self.theme.widgets.iter().filter(|w| self.sel.contains(&w.id)).all(|w| w.locked);
                for w in self.theme.widgets.iter_mut().filter(|w| self.sel.contains(&w.id)) {
                    w.locked = !all_locked;
                }
            }
            Front | Back | Forward | Backward => {
                let ws = std::mem::take(&mut self.theme.widgets);
                self.theme.widgets = reorder(ws, &self.sel, a);
            }
            Nudge(d) => {
                for w in self.theme.widgets.iter_mut().filter(|w| self.sel.contains(&w.id) && !w.locked) {
                    w.x += d.x;
                    w.y += d.y;
                }
            }
        }
        self.edited(before, cx);
    }

    /// Lines the selected widgets up with each other.
    pub fn align_selection(&mut self, how: usize, cx: &mut Context<Self>) {
        let sel = self.sel.clone();
        self.edit(cx, |t| {
            let of: Vec<&Widget> = t.widgets.iter().filter(|w| sel.contains(&w.id)).collect();
            let l = of.iter().map(|w| w.x).fold(f32::MAX, f32::min);
            let r = of.iter().map(|w| w.x + w.w).fold(f32::MIN, f32::max);
            let top = of.iter().map(|w| w.y).fold(f32::MAX, f32::min);
            let b = of.iter().map(|w| w.y + w.h).fold(f32::MIN, f32::max);
            for w in t.widgets.iter_mut().filter(|w| sel.contains(&w.id) && !w.locked) {
                align(w, how, (l, top, r, b));
            }
        });
    }

    pub fn drop_files(&mut self, files: &[PathBuf], at: V, cx: &mut Context<Self>) {
        let mut ids = vec![];
        for f in files {
            let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ext == "json" || f.is_dir() {
                self.import_theme(f, cx);
                ids.clear();
                continue;
            }
            match store::import_media(&self.dir, f) {
                Ok(name) => {
                    let anim = is_gif(&name) || is_video(&name);
                    let mut w = props::new_widget(if anim { "media" } else { "image" }, at.x, at.y);
                    if let WidgetKind::Image { path, .. } | WidgetKind::Media { path, .. } = &mut w.kind {
                        *path = name;
                    }
                    self.edit(cx, |t| ids.push(t.add(w)));
                }
                Err(e) => self.toast(tf("Failed to import {}: {}", &[&f.display(), &e])),
            }
        }
        self.select(ids);
        cx.notify();
    }

    // ---------- theme files ----------
    pub fn import_theme(&mut self, p: &Path, cx: &mut Context<Self>) {
        match store::import_theme(p) {
            Ok(id) => {
                self.refresh_themes();
                self.switch_theme(&id, cx);
                self.toast(t("Theme imported"));
            }
            Err(e) => self.toast(tf("Failed to import theme: {}", &[&e])),
        }
    }
    pub fn ask_import(&mut self, cx: &mut Context<Self>) {
        self.pick_file(|| rfd::FileDialog::new().add_filter(t("Theme"), &["json"]).pick_file(), cx, |e, p, cx| e.import_theme(&p, cx));
    }
    pub fn ask_export(&mut self, cx: &mut Context<Self>) {
        self.save_now();
        let id = self.theme_id.clone();
        self.pick_file(
            || rfd::FileDialog::new().pick_folder(),
            cx,
            move |e, d, _| match store::export_theme(&id, &d) {
                Ok(p) => e.toast(tf("Exported to {}", &[&p.display()])),
                Err(err) => e.toast(tf("Failed: {}", &[&err])),
            },
        );
    }
    pub fn duplicate_current(&mut self, cx: &mut Context<Self>) {
        self.save_now();
        match store::duplicate_theme(&self.theme_id, &tf("{} (copy)", &[&self.theme.name])) {
            Ok(id) => {
                self.refresh_themes();
                self.switch_theme(&id, cx);
            }
            Err(e) => self.toast(tf("Failed: {}", &[&e])),
        }
    }
    pub fn create_theme(&mut self, name: &str, cx: &mut Context<Self>) {
        match store::create_theme(&Theme { name: name.to_string(), ..Default::default() }) {
            Ok(id) => {
                self.refresh_themes();
                self.switch_theme(&id, cx);
            }
            Err(e) => self.toast(tf("Failed: {}", &[&e])),
        }
    }
    pub fn rename_theme(&mut self, name: &str, cx: &mut Context<Self>) {
        self.edit(cx, |t| t.name = name.to_string());
        self.save_now();
    }
    pub fn delete_theme(&mut self, cx: &mut Context<Self>) {
        let id = self.theme_id.clone();
        if self.themes.len() <= 1 {
            self.toast(t("Cannot delete the only theme"));
        } else if let Err(e) = store::delete_theme(&id) {
            self.toast(tf("Failed: {}", &[&e]));
        } else {
            self.saved = self.theme.clone(); // avoid re-saving the deleted theme
            self.refresh_themes();
            if let Some(e) = self.themes.first().cloned() {
                self.theme_id.clear();
                self.switch_theme(&e.id, cx);
            }
        }
    }

    // ---------- clockwork ----------
    /// Runs all the time, more often while something moves. Returns when to run again.
    fn tick(&mut self, cx: &mut Context<Self>) -> Duration {
        if self.faces.iter().any(|f| !f.label.is_empty() && !matches!(f.dev.status().state, State::Searching | State::Error)) {
            self.cube_seen = Some(Instant::now());
        }
        self.poll_ipc(cx);
        self.poll_tray(cx);
        self.check_usb(cx);
        self.poll_update(cx);
        self.first_run_prompt(cx);
        // group continuous edits (drags, sliders, typing) into single undo steps
        let idle = self.last_change.elapsed();
        if self.grab.is_none() && idle > Duration::from_millis(600) && self.theme != self.committed {
            self.commit();
            cx.notify();
        }
        // autosave shortly after the last edit
        if self.grab.is_none() && idle > Duration::from_millis(1200) && (self.theme != self.saved || self.s != self.saved_settings) {
            self.save_now();
            cx.notify();
        }
        if self.toast.as_ref().is_some_and(|t| t.1.elapsed() > Duration::from_secs(5)) {
            self.toast = None;
            cx.notify();
        }
        // sent once the slider is let go
        if self.grab.is_none() && self.s.brightness != self.sent_brightness {
            self.sent_brightness = self.s.brightness;
            for f in self.faces.iter() {
                f.dev.send(Cmd::Brightness(self.s.brightness));
            }
        }
        let showing = self.visible && !self.hidden;
        for f in self.faces.iter() {
            f.engine.preview_enabled.store(showing, Ordering::Relaxed);
        }
        if !showing {
            return Duration::from_millis(250);
        }
        self.take_frame(cx);
        self.load_thumbs(cx);
        // readings and status
        let ver = self.hub.version.load(Ordering::Relaxed);
        if ver != self.seen.0 {
            self.seen.0 = ver;
            self.redraw(&[Side::Right], cx);
            if matches!(self.modal, Some(Modal::Settings(_) | Modal::CpuHelp)) {
                cx.notify();
            }
        }
        let st = self.status_line();
        let st = format!("{st:?}{}{}", self.cube_present(), self.face_videos.signature());
        if st != self.seen.1 {
            self.seen.1 = st;
            self.redraw(&[Side::Top, Side::Left], cx);
            if self.modal.is_some() {
                cx.notify();
            }
        }
        if self.cube_present() && self.cube.refresh(&self.faces, &self.face_videos.paused_labels(), cx) {
            self.redraw(&[Side::Left], cx);
        }
        let moving = self.grab.is_some() || idle < Duration::from_millis(400) || self.cube.turning();
        Duration::from_millis(if moving { 16 } else if self.theme.animated() { 33 } else { 100 })
    }

    /// Takes the render engine's newest frame (the same one that goes to the LCD).
    fn take_frame(&mut self, cx: &mut Context<Self>) {
        let (w, h) = {
            let p = self.engine.preview.lock().unwrap();
            if p.seq == self.frame_seq || p.w == 0 {
                return;
            }
            self.frame_seq = p.seq;
            // clocks and sensors re-render every second, mostly to the same picture
            if self.frame.is_some() && self.frame_raw == p.rgba {
                return;
            }
            self.frame_raw.clone_from(&p.rgba);
            (p.w as u32, p.h as u32)
        };
        let old = std::mem::replace(&mut self.frame, super::to_image(&self.frame_raw, w, h));
        if let Some(i) = old {
            cx.drop_image(i, None);
        }
        self.redraw(&[Side::Canvas], cx);
    }

    /// Draws the pictures missing from the theme list, off the UI thread.
    fn load_thumbs(&mut self, cx: &mut Context<Self>) {
        // first readings in, so that they do not show as "--"
        if self.thumbs.busy || self.started.elapsed() < Duration::from_millis(2500) && self.hub.version.load(Ordering::Relaxed) == 0 {
            return;
        }
        let missing = self.thumbs.missing(&self.themes);
        if missing.is_empty() {
            return;
        }
        self.thumbs.busy = true;
        let (hub, ffmpeg, locale) = (self.hub.clone(), crate::ffmpeg_of(&self.s), self.s.locale());
        let job = cx.background_executor().spawn(async move { thumbs::draw(missing, hub, ffmpeg, locale) });
        cx.spawn(async move |e, cx| {
            let done = job.await;
            let _ = e.update(cx, |e, cx| {
                for old in e.thumbs.store(done) {
                    cx.drop_image(old, None);
                }
                e.redraw(&[Side::Left], cx);
            });
        })
        .detach();
    }

    /// First run on Windows: offer the CPU temperature setup once.
    fn first_run_prompt(&mut self, cx: &mut Context<Self>) {
        if self.s.cpu_sensor_asked || !cfg!(windows) || self.started.elapsed() < Duration::from_secs(8) || self.modal.is_some() {
            return;
        }
        let snap = self.hub.snapshot();
        if !snap.order.is_empty() && snap.get("cpu.temp").is_none() && crate::cpu_sensor::bundled_lhm().is_some() {
            self.modal = Some(Modal::CpuHelp);
            cx.notify();
        }
        self.s.cpu_sensor_asked = true;
    }

    fn poll_ipc(&mut self, cx: &mut Context<Self>) {
        let msgs: Vec<_> = self.ipc.lock().unwrap().as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for (m, reply) in msgs {
            let _ = reply.send("ok".into());
            match m {
                ipc::Msg::Show => self.show(cx),
                ipc::Msg::Quit => self.quit_now(false),
                ipc::Msg::Suspend => self.set_suspended(true, cx),
                ipc::Msg::Resume => self.set_suspended(false, cx),
                ipc::Msg::Reload => {
                    let id = self.theme_id.clone();
                    self.refresh_themes();
                    self.switch_theme(&id, cx);
                    for (i, f) in self.faces.iter().enumerate() {
                        if i != self.cur {
                            if let Some((t, d)) = store::load_theme(&self.s.theme_for(&f.label)) {
                                f.engine.set_theme(t, d);
                            }
                        }
                    }
                }
            }
        }
    }

    // ---------- window and tray ----------
    fn poll_tray(&mut self, cx: &mut Context<Self>) {
        let events: Vec<_> = std::mem::take(&mut *TRAY_EVENTS.lock().unwrap());
        for e in events {
            match e {
                crate::tray::TrayEvent::Open => self.show(cx),
                crate::tray::TrayEvent::ToggleScreen => self.set_suspended(!self.suspended, cx),
                crate::tray::TrayEvent::Quit => self.quit(false, cx),
            }
        }
        // Windows minimizes by itself (title bar, taskbar, Win+D); on Linux our button calls `minimize`
        if cfg!(windows) && !self.hidden && self.to_tray() && crate::tray::main_window_minimized() {
            if self.tray_is_light() {
                self.quit(true, cx);
            }
            self.hidden = crate::tray::hide_main_window();
        }
    }
    fn to_tray(&self) -> bool {
        self.tray_ok && self.s.minimize_to_tray
    }
    /// True when going to the tray hands the panel to the background process. A screen turned
    /// off, streaming turned off and videos being sent live in this process, so it stays then.
    fn tray_is_light(&self) -> bool {
        self.s.tray_saves_memory && !self.suspended && self.s.output_enabled && !self.face_videos.in_use()
    }

    pub fn minimize(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if cfg!(windows) || !self.to_tray() {
            return w.minimize_window();
        }
        if self.tray_is_light() {
            return self.quit(true, cx);
        }
        // no way to hide a window on Linux: close it and open another one when asked to
        self.save_now();
        self.hidden = true;
        self.forget_window();
        w.remove_window();
    }
    fn forget_window(&mut self) {
        self.win = None;
        self.fields.clear();
        self.editing = None;
        self.grab = None;
        self.popup = None;
    }

    fn show(&mut self, cx: &mut Context<Self>) {
        self.hidden = false;
        if cfg!(windows) {
            crate::tray::show_main_window();
        }
        match self.win {
            Some(h) => cx.defer(move |cx| {
                let _ = h.update(cx, |_, w, _| w.activate_window());
            }),
            None => {
                let me = cx.entity();
                cx.defer(move |cx| super::open_window(&me, cx));
            }
        }
    }

    /// Called once for each window the editor gets.
    pub fn attach(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.win = Some(w.window_handle());
        if updater::just_updated() {
            self.toast(tf("ttlcd was updated to version {}", &[&env!("CARGO_PKG_VERSION")]));
        }
        self.visible = true;
        w.focus(&self.focus, cx);
        cx.observe_window_visibility(w, |e, v, _, _| e.visible = v.is_visible()).detach();
    }

    pub fn window_closed(&mut self, cx: &mut Context<Self>) {
        if !self.hidden {
            self.quit(self.s.keep_running_on_close, cx);
        }
    }

    /// Ends the program, handing the panel over to a background process when `keep` is set.
    /// A new version that was downloaded meanwhile is installed on the way out.
    pub fn quit(&mut self, keep: bool, _: &mut Context<Self>) {
        if updater::can_install_alone() {
            self.save_now();
            let after = if keep { After::Background } else { After::Nothing };
            match updater::install(after) {
                Ok(Some(exe)) => super::finish(&self.faces, false, Some((exe, after))),
                // the installer starts the background process once it is done
                Ok(None) => self.quit_now(false),
                Err(_) => {}
            }
        }
        self.quit_now(keep)
    }
    fn quit_now(&mut self, keep: bool) {
        self.save_now();
        super::finish(&self.faces, keep, None)
    }

    // ---------- updates ----------
    /// The update button: downloads the new version if it has to, installs it and opens it.
    pub fn update_now(&mut self, cx: &mut Context<Self>) {
        match updater::status() {
            Status::Manual(_) => open_url(updater::PAGE),
            Status::Ready(_) => self.update_now = true,
            Status::Available(_) => {
                self.update_now = true;
                updater::check(true);
            }
            _ => {}
        }
        cx.notify();
    }
    fn poll_update(&mut self, cx: &mut Context<Self>) {
        let now = updater::status();
        if now != self.seen_update {
            if let (Status::Failed(e), true) = (&now, self.update_now) {
                self.update_now = false;
                self.toast(tf("Not updated: {}", &[e]));
            }
            self.seen_update = now.clone();
            cx.notify();
        }
        // videos being sent to the cooler must not be cut short
        if self.update_now && matches!(now, Status::Ready(_)) && !self.face_videos.in_use() {
            self.update_now = false;
            self.save_now();
            match updater::install(After::Editor) {
                Ok(Some(exe)) => super::finish(&self.faces, false, Some((exe, After::Editor))),
                Ok(None) => self.toast(t("Updating… ttlcd closes and opens again by itself")),
                Err(e) => self.toast(tf("Not updated: {}", &[&e])),
            }
            cx.notify();
        }
    }
    /// The new version offered in the top bar, with the text of its button.
    pub fn update_offer(&self) -> Option<String> {
        match &self.seen_update {
            Status::Available(v) | Status::Manual(v) | Status::Ready(v) => Some(tf("Update to {}", &[v])),
            Status::Downloading(_, p) if self.update_now => Some(tf("Downloading… {}%", &[p])),
            Status::Installing => Some(t("Updating…").into()),
            _ => None,
        }
    }

    // ---------- USB permission and CPU temperature ----------
    /// Linux: detect a panel the user cannot open (missing udev rule) every few seconds.
    fn check_usb(&mut self, cx: &mut Context<Self>) {
        let granted = self.usb_result.lock().unwrap().take();
        if let Some(r) = granted {
            self.usb_busy = false;
            match r {
                Ok(()) => {
                    self.usb = crate::usb_access::status();
                    self.toast(t("USB access granted"));
                    if self.usb == Access::Ok && self.modal == Some(Modal::Usb) {
                        self.modal = None;
                    }
                }
                Err(e) => self.toast(tf("Not granted: {}", &[&e])),
            }
            cx.notify();
        }
        if !cfg!(target_os = "linux") || self.usb_checked.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.usb_checked = Instant::now();
        let now = crate::usb_access::status();
        if now != self.usb {
            self.usb = now;
            cx.notify();
        }
        if matches!(self.usb, Access::Denied(_)) && !self.usb_prompted && self.modal.is_none() {
            self.usb_prompted = true;
            self.modal = Some(Modal::Usb);
            cx.notify();
        }
    }
    pub fn grant_usb(&mut self, cx: &mut Context<Self>) {
        self.usb_busy = true;
        let res = self.usb_result.clone();
        std::thread::spawn(move || {
            let r = crate::usb_access::grant();
            *res.lock().unwrap() = Some(r);
        });
        cx.notify();
    }
    pub fn enable_cpu_sensor(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.cpu_busy, true) {
            return;
        }
        // Never on this thread: while Windows shows the administrator prompt it delivers window
        // messages to the caller, and the editor is already in use here (it would panic).
        let job = cx.background_executor().spawn(async { crate::cpu_sensor::enable() });
        cx.spawn(async move |e, cx| {
            let r = job.await;
            let _ = e.update(cx, |e, cx| {
                e.cpu_busy = false;
                match r {
                    Ok(()) => e.toast(t("Enabling… the temperature shows up in a few seconds")),
                    Err(err) => e.toast(tf("Not enabled: {}", &[&err])),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// State of the panel for the top bar: colour and text.
    pub fn status_line(&self) -> (Hsla, String) {
        use look::pal;
        let st = self.dev.status();
        match st.state {
            State::Ready => (pal::ok(), format!("{:.0} fps", st.fps)),
            State::Waking | State::Connecting => (pal::warn(), st.message_text()),
            State::Suspended if !self.suspended && self.face_videos.in_use() => (pal::faint(), t("standby").into()),
            State::Suspended => (pal::faint(), t("screen off").into()),
            State::Searching => (pal::faint(), t("looking for the LCD…").into()),
            State::Error => (pal::bad(), st.message_text()),
        }
    }
}

/// Moves a widget inside the box `(left, top, right, bottom)`: 0-2 are left, centre, right and
/// 3-5 are top, middle, bottom.
pub fn align(w: &mut Widget, how: usize, (l, t, r, b): (f32, f32, f32, f32)) {
    match how {
        0 => w.x = l,
        1 => w.x = ((l + r - w.w) / 2.0).round(),
        2 => w.x = r - w.w,
        3 => w.y = t,
        4 => w.y = ((t + b - w.h) / 2.0).round(),
        _ => w.y = b - w.h,
    }
}

/// New drawing order after moving the selected widgets (the last one is drawn on top).
fn reorder(mut ws: Vec<Widget>, sel: &[u64], a: Action) -> Vec<Widget> {
    let picked = |w: &Widget| sel.contains(&w.id);
    match a {
        Action::Front | Action::Back => {
            let (p, rest): (Vec<_>, Vec<_>) = ws.into_iter().partition(picked);
            if matches!(a, Action::Front) { [rest, p].concat() } else { [p, rest].concat() }
        }
        Action::Forward => {
            for i in (0..ws.len().saturating_sub(1)).rev() {
                if picked(&ws[i]) && !picked(&ws[i + 1]) {
                    ws.swap(i, i + 1)
                }
            }
            ws
        }
        _ => {
            for i in 1..ws.len() {
                if picked(&ws[i]) && !picked(&ws[i - 1]) {
                    ws.swap(i, i - 1)
                }
            }
            ws
        }
    }
}

pub fn open_url(u: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", u]).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(u).spawn();
}
pub fn open_path(p: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

#[cfg(test)]
mod tests {
    use super::{align, reorder, Action};
    use crate::theme::Widget;

    fn order(sel: &[u64], a: Action) -> Vec<u64> {
        let ws = (1..=4).map(|id| Widget { id, ..Default::default() }).collect();
        reorder(ws, sel, a).iter().map(|w| w.id).collect()
    }

    #[test]
    fn layers_move_as_a_block() {
        assert_eq!(order(&[1, 2], Action::Front), [3, 4, 1, 2]);
        assert_eq!(order(&[3, 4], Action::Back), [3, 4, 1, 2]);
        assert_eq!(order(&[1, 2], Action::Forward), [3, 1, 2, 4]);
        assert_eq!(order(&[3, 4], Action::Backward), [1, 3, 4, 2]);
        assert_eq!(order(&[4], Action::Forward), [1, 2, 3, 4]);
    }

    #[test]
    fn aligns_inside_a_box() {
        let mut w = Widget { w: 100.0, h: 50.0, ..Default::default() };
        align(&mut w, 2, (0.0, 0.0, 720.0, 720.0));
        align(&mut w, 4, (0.0, 0.0, 720.0, 720.0));
        assert_eq!((w.x, w.y), (620.0, 335.0));
    }
}
