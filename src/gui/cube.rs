//! Rotatable 3D preview of the MineCube: each screen face shows the frame its render engine is
//! sending, placed as seen from the front of the PC (Top's bottom edge touches Front, the side
//! faces stand upright). Drag rotates the cube, double-click resets the view. The back and
//! bottom have no screen and are drawn plain. A face paused for its standby video is drawn dark
//! and labelled, because its video plays on the face itself.

use super::canvas::{v, V};
use super::editor::Editor;
use super::look::pal;
use crate::faces::Face;
use crate::i18n::t;
use gpui::{div, img, px, AnyElement, Context, MouseButton, MouseDownEvent, RenderImage, prelude::*};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiny_skia::{Color, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, PixmapRef, SpreadMode, Stroke, StrokeDash, Transform};

const YAW: f32 = -0.6;
const PITCH: f32 = 0.45;
/// How long the cube takes to turn to a chosen side.
const TURN_SECS: f32 = 0.8;

type V3 = [f32; 3];

/// Corners of a face in 3D (unit cube, x right, y up, z toward the viewer), in the order
/// top-left, top-right, bottom-right, bottom-left of the picture shown on it.
const FRONT: [V3; 4] = [[-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0]];
const RIGHT: [V3; 4] = [[1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [1.0, -1.0, -1.0], [1.0, -1.0, 1.0]];
const TOP: [V3; 4] = [[-1.0, 1.0, -1.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]];
const LEFT: [V3; 4] = [[-1.0, 1.0, -1.0], [-1.0, 1.0, 1.0], [-1.0, -1.0, 1.0], [-1.0, -1.0, -1.0]];
const BACK: [V3; 4] = [[1.0, 1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, -1.0], [1.0, -1.0, -1.0]];
const BOTTOM: [V3; 4] = [[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, -1.0, -1.0], [-1.0, -1.0, -1.0]];

/// Screen face label and its corners.
const SCREENS: [(&str, [V3; 4]); 4] = [("USB1", FRONT), ("USB2", RIGHT), ("USB3", TOP), ("USB4", LEFT)];

/// Side of the cube's picture in the window, and its resolution.
const SIDE: f32 = 224.;
const PX: u32 = 448;

pub struct CubeView {
    yaw: f32,
    pitch: f32,
    /// Screen face last chosen (the editor opens on Front).
    clicked: Option<&'static str>,
    /// Turn in progress after a side was chosen: start view, end view (yaw, pitch), start time.
    target: Option<((f32, f32), (f32, f32), Instant)>,
    /// Every screen face is chosen (the editor's "All" tab).
    all: bool,
    picture: Option<Arc<RenderImage>>,
    /// What the picture was drawn from, and when.
    drawn: Option<(String, Instant)>,
    /// Faces without a picture: where their text goes and what it says.
    notes: Vec<(V, &'static str)>,
    area: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
}

/// View that shows a screen face head-on, turned slightly so the cube still reads as 3D.
fn view_of(label: &str) -> (f32, f32) {
    use std::f32::consts::FRAC_PI_2;
    match label {
        "USB2" => (YAW - FRAC_PI_2 + 0.25, 0.3),
        "USB3" => (YAW + 0.25, 1.2),
        "USB4" => (YAW + FRAC_PI_2 + 0.25, 0.3),
        _ => (YAW + 0.25, 0.3),
    }
}

/// Highlight colour of the chosen face.
const MARK: [u8; 3] = [41, 211, 255];

impl Default for CubeView {
    fn default() -> Self {
        Self { yaw: YAW, pitch: PITCH, clicked: Some("USB1"), target: None, all: false, picture: None, drawn: None, notes: vec![], area: Default::default() }
    }
}

fn rotate(p: V3, yaw: f32, pitch: f32) -> V3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let x = p[0] * cy + p[2] * sy;
    let z = -p[0] * sy + p[2] * cy;
    let y = p[1] * cp - z * sp;
    let z = p[1] * sp + z * cp;
    [x, y, z]
}

/// Whether a face (corners in picture order) points toward the viewer after rotation. A face
/// seen almost edge-on counts as hidden, so it is not drawn as a sliver.
fn facing(c: &[V3; 4], yaw: f32, pitch: f32) -> bool {
    let r: Vec<V3> = c.iter().map(|&p| rotate(p, yaw, pitch)).collect();
    let a = [r[1][0] - r[0][0], r[1][1] - r[0][1]];
    let b = [r[3][0] - r[0][0], r[3][1] - r[0][1]];
    // picture order runs clockwise on screen when the face is seen from the front
    // a face seen straight on gives -4 (two units by two units)
    a[0] * b[1] - a[1] * b[0] < -0.15
}

/// Label of the screen face turned most toward the viewer.
fn most_facing(yaw: f32, pitch: f32) -> &'static str {
    let toward = |c: &[V3; 4]| rotate([0, 1, 2].map(|k| c.iter().map(|p| p[k]).sum::<f32>() / 4.0), yaw, pitch)[2];
    SCREENS.iter().max_by(|a, b| toward(&a.1).total_cmp(&toward(&b.1))).map(|s| s.0).unwrap_or("USB1")
}

/// Whether `p` lies inside the convex quad `q` (screen points in drawing order).
fn inside(q: &[V], p: V) -> bool {
    let side = |a: V, b: V| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let s: Vec<f32> = (0..q.len()).map(|i| side(q[i], q[(i + 1) % q.len()])).collect();
    s.iter().all(|&v| v >= 0.0) || s.iter().all(|&v| v <= 0.0)
}

/// Brightness for a face from how directly it faces the viewer.
fn light(c: &[V3; 4], yaw: f32, pitch: f32) -> f32 {
    let center: V3 = [0, 1, 2].map(|k| c.iter().map(|p| p[k]).sum::<f32>() / 4.0);
    let n = rotate(center, yaw, pitch);
    0.55 + 0.45 * n[2].clamp(0.0, 1.0)
}

impl CubeView {
    /// Marks a screen face as the chosen one and turns the cube to show it.
    pub fn show(&mut self, label: &str) {
        let Some(&(l, _)) = SCREENS.iter().find(|s| s.0 == label) else { return };
        self.clicked = Some(l);
        self.all = false;
        self.turn_to(view_of(l));
    }

    /// Marks every screen face as chosen and turns to the view that shows the most of them.
    pub fn show_all(&mut self) {
        self.clicked = None;
        self.all = true;
        self.turn_to((YAW, PITCH));
    }

    fn turn_to(&mut self, (mut yaw, pitch): (f32, f32)) {
        // turn the short way round
        let full = std::f32::consts::TAU;
        while yaw - self.yaw > full / 2.0 {
            yaw -= full;
        }
        while self.yaw - yaw > full / 2.0 {
            yaw += full;
        }
        self.target = Some(((self.yaw, self.pitch), (yaw, pitch), Instant::now()));
    }

    pub fn turning(&self) -> bool {
        self.target.is_some()
    }

    /// Where a corner lands in a square picture `side` wide.
    fn place(&self, p: V3, side: f32) -> V {
        let r = rotate(p, self.yaw, self.pitch);
        v(side / 2. + r[0] * side / 3.5, side / 2. - r[1] * side / 3.5)
    }

    /// Draws the cube again when a face has a new frame or the cube turned. `paused` lists the
    /// labels of faces showing their standby video. Returns whether the picture changed.
    pub fn refresh(&mut self, faces: &[Face], paused: &[String], cx: &mut Context<Editor>) -> bool {
        if let Some(((fy, fp), (ty, tp), start)) = self.target {
            let t = (start.elapsed().as_secs_f32() / TURN_SECS).min(1.0);
            // ease in and out
            let e = t * t * (3.0 - 2.0 * t);
            self.yaw = fy + (ty - fy) * e;
            self.pitch = fp + (tp - fp) * e;
            if t >= 1.0 {
                self.target = None;
            }
        }
        let view = format!("{}|{}|{:?}|{}|{paused:?}", self.yaw, self.pitch, self.clicked, self.all);
        let key = faces.iter().fold(view.clone(), |k, f| format!("{k}|{}", f.engine.preview.lock().unwrap().seq));
        if let Some((old, at)) = &self.drawn {
            // the faces' frames alone: ten times a second is enough
            if *old == key || old.starts_with(&view) && at.elapsed() < Duration::from_millis(100) {
                return false;
            }
        }
        self.drawn = Some((key, Instant::now()));
        let Some(pm) = self.raster(faces, paused) else { return false };
        if let Some(old) = std::mem::replace(&mut self.picture, super::to_image(pm.data(), PX, PX)) {
            cx.drop_image(old, None);
        }
        true
    }

    fn raster(&mut self, faces: &[Face], paused: &[String]) -> Option<Pixmap> {
        let side = PX as f32;
        let mut pm = Pixmap::new(PX, PX)?;
        self.notes.clear();
        let (yaw, pitch) = (self.yaw, self.pitch);
        let quad = |me: &Self, c: &[V3; 4]| {
            let q = c.map(|p| me.place(p, side));
            let mut b = PathBuilder::new();
            b.move_to(q[0].x, q[0].y);
            q[1..].iter().for_each(|p| b.line_to(p.x, p.y));
            b.close();
            b.finish().map(|path| (q, path))
        };
        let plain = |rgb: [u8; 3], l: f32| {
            let mut p = Paint::default();
            p.set_color(Color::from_rgba8((rgb[0] as f32 * l) as u8, (rgb[1] as f32 * l) as u8, (rgb[2] as f32 * l) as u8, 255));
            p
        };
        for c in [BACK, BOTTOM] {
            if facing(&c, yaw, pitch) {
                pm.fill_path(&quad(self, &c)?.1, &plain([62, 66, 76], light(&c, yaw, pitch)), Default::default(), Transform::identity(), None);
            }
        }
        let front = most_facing(yaw, pitch);
        let mut outlines = vec![];
        for (label, c) in SCREENS {
            if !facing(&c, yaw, pitch) {
                continue;
            }
            let (q, path) = quad(self, &c)?;
            let l = light(&c, yaw, pitch);
            pm.fill_path(&path, &plain([24, 30, 44], l), Default::default(), Transform::identity(), None);
            let face = faces.iter().find(|f| f.label == label);
            let is_paused = paused.iter().any(|p| p == label);
            let mut shown = false;
            if let Some(f) = face.filter(|_| !is_paused) {
                let p = f.engine.preview.lock().unwrap();
                if let Some(pic) = PixmapRef::from_bytes(&p.rgba, p.w as u32, p.h as u32) {
                    let (w, h) = (p.w as f32, p.h as f32);
                    // a flat face seen without perspective is the picture under an affine map
                    let map = Transform::from_row((q[1].x - q[0].x) / w, (q[1].y - q[0].y) / w, (q[3].x - q[0].x) / h, (q[3].y - q[0].y) / h, q[0].x, q[0].y);
                    pm.fill_path(&path, &plain([0, 0, 0], 1.), Default::default(), Transform::identity(), None);
                    let paint = Paint { shader: Pattern::new(pic, SpreadMode::Pad, FilterQuality::Bilinear, l, map), ..Default::default() };
                    pm.fill_path(&path, &paint, Default::default(), Transform::identity(), None);
                    shown = true;
                }
            }
            if !shown {
                let mid = (q[0] + q[2]) * (SIDE / side / 2.);
                self.notes.push((mid, if face.is_none() { t("not connected") } else if is_paused { t("standby") } else { t("no picture yet") }));
            }
            pm.stroke_path(&path, &plain([90, 94, 106], 1.), &Stroke { width: 2., ..Default::default() }, Transform::identity(), None);
            outlines.push((path, label));
        }
        // drawn last so neighbouring faces do not cover them: the chosen face gets a solid
        // outline, the face turned most toward the viewer a dashed one
        for (path, label) in outlines {
            let chosen = self.all || Some(label) == self.clicked;
            if chosen || label == front {
                let dash = if chosen { None } else { StrokeDash::new(vec![12., 8.], 0.) };
                pm.stroke_path(&path, &plain(MARK, 1.), &Stroke { width: if chosen { 5. } else { 3. }, dash, ..Default::default() }, Transform::identity(), None);
            }
        }
        Some(pm)
    }

    /// Screen face under a point of the picture.
    fn face_at(&self, p: V) -> Option<&'static str> {
        SCREENS.iter().find(|(_, c)| facing(c, self.yaw, self.pitch) && inside(&c.map(|k| self.place(k, SIDE)), p)).map(|s| s.0)
    }
}

impl Editor {
    /// The cube: a click picks a face, dragging turns it, a double-click resets the view.
    pub fn draw_cube(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let front = most_facing(self.cube.yaw, self.cube.pitch);
        let chosen = if self.cube.all { t("All").to_string() } else { self.cube.clicked.map(crate::faces::face_title).unwrap_or_default() };
        let area = self.cube.area.clone();
        let notes: Vec<_> = self.cube.notes.iter().map(|(p, text)| div().absolute().left(px(p.x - 50.)).top(px(p.y - 9.)).w(px(100.)).text_center().text_size(px(11.)).text_color(pal::dim()).child(*text)).collect();
        div()
            .flex()
            .flex_col()
            .items_center()
            .pb(px(12.))
            .child(
                div()
                    .id("cube")
                    .relative()
                    .size(px(SIDE))
                    .cursor_pointer()
                    .tooltip(super::look::tip(t("Click a face to edit it; drag to turn the cube; double-click resets the view.")))
                    .child(gpui::canvas(move |b, _, _| area.set(b), |_, _, _, _| ()).absolute().inset_0())
                    .children(self.cube.picture.clone().map(|p| img(p).size_full()))
                    .children(notes)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|e, m: &MouseDownEvent, _, _| {
                            if m.click_count == 2 {
                                (e.cube.yaw, e.cube.pitch, e.cube.target) = (YAW, PITCH, None);
                                return;
                            }
                            let (yaw, pitch, from) = (e.cube.yaw, e.cube.pitch, V::from(m.position));
                            let at = from - V::from(e.cube.area.get().origin);
                            let g = e.grab(m, move |e, p, _, _| {
                                let d = V::from(p) - from;
                                e.cube.yaw = yaw + d.x * 0.01;
                                e.cube.pitch = (pitch + d.y * 0.01).clamp(-1.5, 1.5);
                                e.cube.target = None;
                            });
                            g.click = Some(std::rc::Rc::new(move |e, _, cx| {
                                let Some(label) = e.cube.face_at(at) else { return };
                                match e.faces.iter().position(|f| f.label == label) {
                                    Some(i) if i != e.cur => e.select_face(i, cx),
                                    _ => e.cube.show(label),
                                }
                            }));
                        }),
                    ),
            )
            .child(
                div().flex().justify_between().w_full().px(px(14.)).text_size(px(12.)).text_color(pal::dim()).child(format!("{} {}", t("Facing:"), crate::faces::face_title(front))).child(div().text_color(pal::accent()).child(format!("{} {chosen}", t("Selected:")))),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_view_shows_front_top_and_one_side() {
        let shown: Vec<&str> = SCREENS.iter().filter(|(_, c)| facing(c, YAW, PITCH)).map(|(l, _)| *l).collect();
        assert!(shown.contains(&"USB1"));
        assert!(shown.contains(&"USB3"));
        assert_eq!(shown.len(), 3);
        assert!(!facing(&BACK, YAW, PITCH));
        assert!(!facing(&BOTTOM, YAW, PITCH));
    }

    #[test]
    fn picks_the_face_turned_most_toward_the_viewer() {
        assert_eq!(most_facing(0.0, 0.0), "USB1");
        assert_eq!(most_facing(0.0, 1.4), "USB3");
        assert_eq!(most_facing(-1.4, 0.0), "USB2");
        assert_eq!(most_facing(1.4, 0.0), "USB4");
    }

    #[test]
    fn each_chosen_view_faces_its_side() {
        for (label, _) in SCREENS {
            let (yaw, pitch) = view_of(label);
            assert_eq!(most_facing(yaw, pitch), label);
        }
    }

    #[test]
    fn edge_on_faces_are_hidden() {
        // looking straight at Front: the four neighbours are edge-on
        assert!(facing(&FRONT, 0.0, 0.0));
        for c in [RIGHT, LEFT, TOP, BOTTOM] {
            assert!(!facing(&c, 0.0, 0.0));
        }
    }

    #[test]
    fn hit_test_finds_points_inside_a_quad() {
        let q = [v(0.0, 0.0), v(10.0, 0.0), v(10.0, 10.0), v(0.0, 10.0)];
        assert!(inside(&q, v(5.0, 5.0)));
        assert!(!inside(&q, v(15.0, 5.0)));
    }

    #[test]
    fn opposite_faces_never_show_together() {
        for i in 0..36 {
            let yaw = i as f32 * 0.17;
            for pitch in [-1.2f32, -0.4, 0.3, 1.1] {
                assert!(!(facing(&FRONT, yaw, pitch) && facing(&BACK, yaw, pitch)));
                assert!(!(facing(&LEFT, yaw, pitch) && facing(&RIGHT, yaw, pitch)));
                assert!(!(facing(&TOP, yaw, pitch) && facing(&BOTTOM, yaw, pitch)));
            }
        }
    }
}
