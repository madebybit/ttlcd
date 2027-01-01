//! Pictures of the themes for the list, drawn once in the background and again after a change.

use crate::render::Renderer;
use crate::sensors::SensorHub;
use crate::store::{self, ThemeEntry};
use gpui::RenderImage;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

/// Side of a picture in pixels: sharp on a 2x screen at the size it is shown.
const SIDE: u32 = 208;

type Stamp = Option<SystemTime>;

#[derive(Default)]
pub struct Thumbs {
    pub busy: bool,
    done: HashMap<String, (Stamp, Option<Arc<RenderImage>>)>,
}
/// A theme to draw: id, folder and when its file changed.
pub type Job = (String, Stamp);
pub type Done = Vec<(Job, Option<Vec<u8>>)>;

fn stamp(e: &ThemeEntry) -> Stamp {
    std::fs::metadata(e.dir.join("theme.json")).and_then(|m| m.modified()).ok()
}

impl Thumbs {
    pub fn get(&self, id: &str) -> Option<Arc<RenderImage>> {
        self.done.get(id)?.1.clone()
    }
    /// Themes without a picture of their current content.
    pub fn missing(&self, themes: &[ThemeEntry]) -> Vec<Job> {
        themes.iter().map(|e| (e.id.clone(), stamp(e))).filter(|(id, s)| self.done.get(id).is_none_or(|d| d.0 != *s)).collect()
    }
    /// Keeps the finished pictures and returns the ones they replace.
    pub fn store(&mut self, done: Done) -> Vec<Arc<RenderImage>> {
        self.busy = false;
        let put = |((id, s), px): (Job, Option<Vec<u8>>)| self.done.insert(id, (s, px.and_then(|p| super::to_image(&p, SIDE, SIDE)))).and_then(|old| old.1);
        done.into_iter().filter_map(put).collect()
    }
}

pub fn draw(jobs: Vec<Job>, hub: Arc<SensorHub>, ffmpeg: Option<PathBuf>, locale: chrono::Locale) -> Done {
    let mut r = Renderer::new(ffmpeg);
    r.locale = locale;
    let done = jobs
        .into_iter()
        .map(|j| {
            let px = store::load_theme(&j.0).map(|(t, dir)| {
                let snap = hub.snapshot();
                let mut pm = r.render(&t, &dir, &snap, &hub);
                // videos start in the background: give them a moment for their first frame
                for _ in 0..if t.animated() { 12 } else { 0 } {
                    std::thread::sleep(Duration::from_millis(70));
                    pm = r.render(&t, &dir, &snap, &hub);
                }
                shrink(&pm)
            });
            (j, px)
        })
        .collect();
    drop(r);
    // the full-size pictures are gone: give their memory back to the system
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
    done
}

fn shrink(pm: &Pixmap) -> Vec<u8> {
    let mut out = Pixmap::new(SIDE, SIDE).expect("size");
    // halving first keeps thin lines and small text
    let half = {
        let mut h = Pixmap::new((pm.width() / 2).max(1), (pm.height() / 2).max(1)).expect("size");
        h.draw_pixmap(0, 0, pm.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() }, Transform::from_scale(0.5, 0.5), None);
        h
    };
    let k = SIDE as f32 / half.width().max(half.height()) as f32;
    let (x, y) = ((SIDE as f32 - half.width() as f32 * k) / 2., (SIDE as f32 - half.height() as f32 * k) / 2.);
    out.draw_pixmap(0, 0, half.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() }, Transform::from_row(k, 0., 0., k, x, y), None);
    out.take()
}
