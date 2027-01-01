//! "Face videos" dialog: set each MineCube face's boot and standby video, and restart faces.
//! On a TH360 V3 Ultra the same dialog is "Screen videos", with one row.
//!
//! Videos come from a file or from the 720x720 videos TT's own app installs. TT's four-part
//! sets (one video per face, named ..._Left/_Mid/_Right/_Top or left/center/right/top) can be
//! sent to all faces at once, each face getting its own part.
//!
//! A face is paused (its connection closed) while a file goes to it, because nothing else may
//! write to a face during a transfer, then reconnected.

use crate::device::{Cmd, DeviceHandle, TH360_PID};
use crate::faces::{face_name, face_title, Face};
use crate::i18n::{t, t_dyn, tf};
use crate::logo::{self, Slot};
use super::editor::Editor;
use super::look::{self, btn, icon, pal, Tone};
use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
pub struct FaceVideos {
    busy: Arc<AtomicBool>,
    log: Arc<Mutex<Vec<String>>>,
    library: Option<Library>,
    /// Faces left paused (label, handle) after a standby upload or sync, so their standby video
    /// stays on screen.
    paused: Arc<Mutex<Vec<(String, DeviceHandle)>>>,
}

#[derive(Clone, Copy)]
enum Action {
    Upload(Slot),
    Restart,
    Sync,
}

/// TT's installed 720x720 videos: every file, and the complete four-face sets among them.
#[derive(Default)]
struct Library {
    files: Vec<PathBuf>,
    sets: Vec<(String, [PathBuf; 4])>,
}

/// One face's part of a job: which face, and which file goes to it (none for a restart).
struct Task {
    label: String,
    dev: DeviceHandle,
    file: Option<PathBuf>,
}

/// Folder holding the videos TT's app installs for these faces.
fn tt_video_dir() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramFiles")?;
    let d = Path::new(&base).join("TT LCD Screen").join("resources").join("static").join("default").join("720X720");
    d.is_dir().then_some(d)
}

/// Face label a TT set file belongs to, from the end of its name.
fn set_part(stem: &str) -> Option<(String, usize)> {
    let lower = stem.to_ascii_lowercase();
    let (prefix, tail) = match lower.rfind('_') {
        Some(i) => (&stem[..i], &lower[i + 1..]),
        None => ("", lower.as_str()),
    };
    let idx = match tail {
        "mid" | "center" => 0,
        "right" => 1,
        "top" => 2,
        "left" => 3,
        _ => return None,
    };
    Some((prefix.to_string(), idx))
}

fn load_library() -> Library {
    let Some(dir) = tt_video_dir() else { return Library::default() };
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mp4"))).collect())
        .unwrap_or_default();
    files.sort();
    let mut groups: std::collections::BTreeMap<String, [Option<PathBuf>; 4]> = Default::default();
    for f in &files {
        let stem = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if let Some((prefix, idx)) = set_part(&stem) {
            groups.entry(prefix).or_default()[idx] = Some(f.clone());
        }
    }
    let sets = groups
        .into_iter()
        .filter_map(|(name, parts)| {
            let [a, b, c, d] = parts;
            let name = if name.is_empty() { t("Positions (left, center, right, top)").to_string() } else { name };
            Some((name, [a?, b?, c?, d?]))
        })
        .collect();
    Library { files, sets }
}

fn file_label(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// A log line in the interface language. Lines are stored in English ("Front: restarting")
/// because `run` matches on them; text that is not known stays as it is.
fn log_text(line: &str) -> String {
    let Some((face, msg)) = line.split_once(": ") else { return line.to_string() };
    let Some(label) = ["USB1", "USB2", "USB3", "USB4", logo::PANEL].into_iter().find(|l| face_name(l) == face) else { return line.to_string() };
    let msg = if let Some(e) = msg.strip_prefix("failed: ") {
        tf("failed: {}", &[&t_dyn(e)])
    } else if let Some(s) = msg.strip_prefix("back online after ") {
        tf("back online after {}", &[&s])
    } else if let Some(s) = msg.strip_prefix("file stored in ") {
        tf("file stored in {}", &[&s])
    } else if let Some(n) = msg.strip_prefix("sent ").and_then(|m| m.strip_suffix(" blocks")) {
        tf("sent {} blocks", &[&n])
    } else {
        t_dyn(msg)
    };
    format!("{}: {msg}", face_title(label))
}

/// Is `faces` a lone TH360 V3 Ultra? Only its videos can be replaced.
pub fn is_th360(faces: &[Face]) -> bool {
    matches!(faces, [f] if f.label.is_empty() && f.dev.status().pid == TH360_PID)
}

impl FaceVideos {
    /// True while a video is being sent or a face waits paused: both need this process.
    pub fn in_use(&self) -> bool {
        self.busy.load(Ordering::Relaxed) || !self.paused.lock().unwrap().is_empty()
    }

    /// Labels of the faces paused to show their standby video.
    pub fn paused_labels(&self) -> Vec<String> {
        self.paused.lock().unwrap().iter().map(|(l, _)| l.clone()).collect()
    }

    /// Changes when something the dialog or the cube shows changes.
    pub fn signature(&self) -> String {
        format!("{}{:?}{:?}", self.busy.load(Ordering::Relaxed), self.paused_labels(), self.log.lock().unwrap().last())
    }

    fn resume(&mut self) {
        for (_, dev) in self.paused.lock().unwrap().drain(..) {
            dev.send(Cmd::Unhold);
        }
    }

    fn run(&mut self, action: Action, tasks: Vec<Task>) {
        let log = self.log.clone();
        // a face's "back online" line replaces its "restarting" line
        let say = move |m: &str| {
            let mut l = log.lock().unwrap();
            if m.contains(": back online after") || m.contains(": failed: did not come back") {
                let face = m.split(':').next().unwrap_or("");
                if let Some(last) = l.iter().rposition(|x| x.starts_with(face) && x.ends_with(": restarting")) {
                    l[last] = m.to_string();
                    return;
                }
            }
            l.push(m.to_string());
        };
        self.log.lock().unwrap().clear();
        // read and check every file before touching any face
        let mut jobs = Vec::new();
        for task in tasks {
            let data = match &task.file {
                None => None,
                Some(p) => match std::fs::read(p) {
                    Ok(d) => {
                        let problems = crate::mp4spec::check(&d);
                        if !problems.is_empty() {
                            say(&tf("refused: {} does not match the face format: {}", &[&file_label(p), &problems.join("; ")]));
                            return;
                        }
                        Some(d)
                    }
                    Err(e) => {
                        say(&tf("refused: {}: {}", &[&p.display(), &e]));
                        return;
                    }
                },
            };
            jobs.push((task, data));
        }
        if let Some(app) = logo::streaming_app_running() {
            say(&tf("refused: {} is running and streams to the faces; exit it from the tray first", &[&app]));
            return;
        }
        self.busy.store(true, Ordering::Relaxed);
        let busy = self.busy.clone();
        let paused = self.paused.clone();
        std::thread::spawn(move || {
            if let Action::Restart | Action::Sync = action {
                // restarts and syncs: pause every face, then act on all of them together
                let mut held = Vec::new();
                for (task, _) in &jobs {
                    let (tx, rx) = mpsc::channel();
                    task.dev.send(Cmd::Hold(tx));
                    if rx.recv_timeout(Duration::from_secs(10)).is_ok() {
                        held.push(task);
                    } else {
                        say(&format!("{}: failed: the face did not pause", face_name(&task.label)));
                    }
                }
                let labels: Vec<&str> = held.iter().map(|t| t.label.as_str()).collect();
                let report = |label: &str, m: &str| say(&format!("{}: {m}", face_name(label)));
                if let Action::Sync = action {
                    logo::sync(&labels, false, &report);
                    paused.lock().unwrap().extend(held.iter().map(|t| (t.label.clone(), t.dev.clone())));
                } else {
                    logo::reboot(&labels, false, &report);
                    for task in held {
                        task.dev.send(Cmd::Unhold);
                    }
                }
                busy.store(false, Ordering::Relaxed);
                return;
            }
            let was_paused: Vec<String> = paused.lock().unwrap().iter().map(|(l, _)| l.clone()).collect();
            let keep_paused = |task: &Task| was_paused.contains(&task.label);
            let mut shown = Vec::new();
            let mut booted = Vec::new();
            for (task, data) in &jobs {
                let name = face_name(&task.label);
                let (tx, rx) = mpsc::channel();
                task.dev.send(Cmd::Hold(tx));
                if rx.recv_timeout(Duration::from_secs(10)).is_err() {
                    say(&format!("{name}: failed: the face did not pause"));
                    continue;
                }
                if let Some(p) = &task.file {
                    say(&format!("{name}: {}", file_label(p)));
                }
                let mut stored = false;
                if let (Action::Upload(slot), Some(d)) = (action, data) {
                    match logo::upload(&task.label, slot, d, false, &|m| say(&format!("{name}: {m}"))) {
                        Ok(()) => stored = true,
                        Err(e) => say(&format!("{name}: failed: {e}")),
                    }
                }
                match action {
                    // stay paused so the new standby video shows
                    Action::Upload(Slot::Standby) if stored && task.label != logo::PANEL => shown.push(task),
                    // restarted below so the new video plays once (on the TH360, either one)
                    Action::Upload(_) if stored => booted.push(task),
                    _ if keep_paused(task) => {}
                    _ => task.dev.send(Cmd::Unhold),
                }
            }
            let report = |label: &str, m: &str| say(&format!("{}: {m}", face_name(label)));
            if !shown.is_empty() {
                let labels: Vec<&str> = shown.iter().map(|t| t.label.as_str()).collect();
                logo::sync(&labels, false, &report);
                let mut p = paused.lock().unwrap();
                for task in &shown {
                    if !p.iter().any(|(l, _)| l == &task.label) {
                        p.push((task.label.clone(), task.dev.clone()));
                    }
                }
            }
            if !booted.is_empty() {
                let labels: Vec<&str> = booted.iter().map(|t| t.label.as_str()).collect();
                logo::reboot(&labels, false, &report);
                // back to what each face was doing: paused faces show standby, the rest stream again
                for task in &booted {
                    if !keep_paused(task) {
                        task.dev.send(Cmd::Unhold);
                    }
                }
            }
            busy.store(false, Ordering::Relaxed);
        });
    }
}

/// What a menu entry sends: one file to every face of the row, or each face's own part.
#[derive(Clone)]
enum Pick {
    Ask,
    Same(PathBuf),
    Parts([PathBuf; 4]),
}

impl Editor {
    fn start_videos(&mut self, action: Action, faces: &[(String, DeviceHandle)], pick: Option<&Pick>) {
        let file = |label: &str| match pick {
            Some(Pick::Same(p)) => Some(p.clone()),
            Some(Pick::Parts(p)) => ["USB1", "USB2", "USB3", "USB4"].iter().position(|x| *x == label).map(|i| p[i].clone()),
            _ => None,
        };
        let tasks = faces.iter().map(|(l, d)| Task { label: l.clone(), dev: d.clone(), file: file(l) }).filter(|t| pick.is_none() || t.file.is_some()).collect();
        self.face_videos.run(action, tasks);
    }

    /// Button with the list of videos that can go to the faces of one row.
    fn video_menu(&mut self, id: &str, title: &'static str, slot: Slot, faces: Vec<(String, DeviceHandle)>, sets: bool, cx: &mut Context<Self>) -> AnyElement {
        // also off while the cooler is unplugged or restarting
        let working = self.face_videos.busy.load(Ordering::Relaxed) || !self.lcd_videos().is_some_and(|v| v.1);
        let key = id.to_string();
        let button = btn(gpui::SharedString::from(key.clone()), Some(icon::FILM), title, Tone::Plain).when(working, |d| d.opacity(0.4)).when(!working, |d| d.on_click(cx.listener(move |e, ev: &ClickEvent, _, cx| e.toggle_popup(&key, ev.position(), cx))));
        let pop = self.is_open(id).then(|| {
            let lib = self.face_videos.library.get_or_insert_with(load_library);
            let mut entries: Vec<(&'static str, String, Pick)> = vec![("", t("From a file...").into(), Pick::Ask)];
            if sets {
                entries.extend(lib.sets.iter().map(|(n, p)| (t("TT four-face sets"), n.clone(), Pick::Parts(p.clone()))));
            }
            entries.extend(lib.files.iter().map(|f| (t("TT videos"), file_label(f), Pick::Same(f.clone()))));
            let mut rows = vec![];
            let mut group = "";
            for (i, (g, name, pick)) in entries.into_iter().enumerate() {
                if g != group {
                    group = g;
                    rows.push(look::note(g).px(px(10.)).pt(px(8.)).pb(px(3.)).into_any_element());
                }
                let faces = faces.clone();
                let r = look::menu_row(("video", i), None, name, "", true).flex_none().on_click(cx.listener(move |e, _, _, cx| {
                    e.close_popup(cx);
                    if !matches!(pick, Pick::Ask) {
                        return e.start_videos(Action::Upload(slot), &faces, Some(&pick));
                    }
                    let faces = faces.clone();
                    e.pick_file(|| rfd::FileDialog::new().add_filter(t("MP4 video"), &["mp4"]).pick_file(), cx, move |e, p, _| e.start_videos(Action::Upload(slot), &faces, Some(&Pick::Same(p))));
                }));
                rows.push(r.into_any_element());
            }
            let list = div().id("videos").flex().flex_col().max_h(px(330.)).overflow_y_scroll().children(rows).into_any_element();
            self.popover(260., None, vec![list], cx)
        });
        div().relative().flex_none().child(button).children(pop).into_any_element()
    }

    pub fn videos_dialog(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let panel = is_th360(&self.faces);
        let targets: Vec<(String, DeviceHandle)> =
            if panel { vec![(logo::PANEL.to_string(), self.faces[0].dev.clone())] } else { self.faces.iter().filter(|f| !f.label.is_empty()).map(|f| (f.label.clone(), f.dev.clone())).collect() };
        let paused = !self.face_videos.paused.lock().unwrap().is_empty();
        let working = self.face_videos.busy.load(Ordering::Relaxed);
        let away = !self.lcd_videos().is_some_and(|v| v.1);
        let busy = working || paused || away;
        let mut b = vec![
            look::note(if panel { t("The boot video plays once when the screen turns on. The standby video comes after it, until the screen turns off or something streams to it. Sending one replaces the current one and restarts the screen.") } else { t("Boot plays once at power-on. Standby plays whenever nothing is streaming to the face: after the boot video, when this app or another one stops, and while the computer sleeps.") }).into_any_element(),
            look::note(t("Accepted: MP4, H.264 Main or High, 720x720 or 1920x1920, 30 fps or lower, AAC or no audio.")).into_any_element(),
        ];
        if self.face_videos.library.get_or_insert_with(load_library).files.is_empty() {
            b.push(look::note(t("TT's own videos were not found, so only files can be chosen.")).into_any_element());
        }
        let all = targets.len() > 1;
        let mut rows: Vec<(String, Vec<(String, DeviceHandle)>)> = targets.iter().map(|x| (face_title(&x.0), vec![x.clone()])).collect();
        if all {
            rows.push((t("All faces").to_string(), targets.clone()));
        }
        for (i, (name, faces)) in rows.into_iter().enumerate() {
            let is_all = all && i == targets.len();
            let boot = self.video_menu(&format!("boot{i}"), t("Boot video"), Slot::Boot, faces.clone(), is_all, cx);
            let standby = self.video_menu(&format!("standby{i}"), t("Standby video"), Slot::Standby, faces.clone(), is_all, cx);
            let act = |id: &'static str, label: &'static str, action: Action, faces: Vec<(String, DeviceHandle)>| {
                btn((id, i), None, label, Tone::Plain).when(busy, |d| d.opacity(0.4)).when(!busy, |d| {
                    d.on_click(cx.listener(move |e, _, _, cx| {
                        e.start_videos(action, &faces, None);
                        cx.notify();
                    }))
                })
            };
            let restart = act("restart", t("Restart"), Action::Restart, faces.clone());
            let sync = is_all.then(|| act("sync", t("Sync standby"), Action::Sync, faces).tooltip(look::tip(t("Restart the standby video on every face at the same moment and keep the faces paused so it stays on screen."))));
            b.push(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(boot)
                    .child(standby)
                    .child(restart)
                    .children(sync)
                    .into_any_element(),
            );
        }
        if paused && !working {
            let resume = btn("resume", None, t("Resume streaming"), Tone::Main).on_click(cx.listener(|e, _, _, cx| {
                e.face_videos.resume();
                cx.notify();
            }));
            b.push(div().flex().items_center().justify_between().gap(px(10.)).child(look::note(t("The faces are paused and show their standby video."))).child(resume).into_any_element());
        } else if working {
            b.push(look::note(if panel { t("Working; the LCD is paused meanwhile.") } else { t("Working; a face is paused while its file goes to it.") }).text_color(pal::accent()).into_any_element());
        }
        if let Some(i) = self.idle_item(cx) {
            b.push(super::settings::group(vec![i]));
        }
        let lines = self.face_videos.log.lock().unwrap().clone();
        if !lines.is_empty() {
            let rows = lines.iter().rev().take(10).rev().map(|l| {
                let bad = l.contains("failed") || l.contains("refused") || l.starts_with("recusado");
                div().text_color(if bad { pal::bad() } else { pal::dim() }).child(log_text(l))
            });
            b.push(div().flex().flex_col().gap(px(3.)).p(px(12.)).rounded(px(11.)).bg(pal::bg()).text_size(px(12.)).children(rows).into_any_element());
        }
        self.titled(if panel { t("Screen videos") } else { t("Face videos") }, 700., b, cx)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn english_log_lines_stay_the_same() {
        for l in ["Front: failed: no answer", "Top: back online after 9s", "Left: sent 500/900 blocks", "Right: clip", "refused: x"] {
            assert_eq!(super::log_text(l), l);
        }
    }

    #[test]
    fn maps_tt_set_names_to_faces() {
        use super::set_part;
        assert_eq!(set_part("Cube_Mid"), Some(("Cube".into(), 0)));
        assert_eq!(set_part("Pixel Game_Right"), Some(("Pixel Game".into(), 1)));
        assert_eq!(set_part("Boot_TOP"), Some(("Boot".into(), 2)));
        assert_eq!(set_part("left"), Some(("".into(), 3)));
        assert_eq!(set_part("center"), Some(("".into(), 0)));
        assert_eq!(set_part("Minimalist"), None);
        assert_eq!(set_part("VaporPunk_720x720"), None);
    }
}
