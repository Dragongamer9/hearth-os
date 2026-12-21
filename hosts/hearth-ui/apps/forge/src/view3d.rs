//! The model turning in the viewport, drawn in Rust on iced's canvas: the preview the service made of it (at most
//! 14 000 faces with their colours), lit by the light you picked, seen as its shape, as clay, real, or its wires, on
//! a floor; a splat model's own points too (Splat). Drag to turn it, scroll to zoom, right-drag to move. Drawn again
//! only when something it shows changes.

use iced::widget::canvas::{self, Cache, Frame, Geometry, Path, Stroke};
use iced::{mouse, Color, Point, Rectangle, Renderer, Size, Theme};

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub v: Vec<[f32; 3]>,
    pub f: Vec<[u32; 3]>,
    pub c: Vec<[u8; 3]>,
    /// A splat's own points (preview.json "s", "sc"), centred on its floor, one unit tall: shown by the Splat view.
    pub s: Vec<[f32; 3]>,
    pub sc: Vec<[u8; 3]>,
    /// How the model's own space was made one unit tall, centred on its floor: (centre x, floor y, centre z, height),
    /// so a rig's joints (in the model's own space) are put in the same place.
    pub n: [f32; 4],
}

impl Mesh {
    /// A point in the model's own space, as the viewport has it (one unit tall).
    pub fn to_view(&self, p: [f32; 3]) -> [f32; 3] {
        let h = self.n[3].max(1e-6);
        [(p[0] - self.n[0]) / h, (p[1] - self.n[1]) / h, (p[2] - self.n[2]) / h]
    }
    /// And back.
    pub fn to_model(&self, p: [f32; 3]) -> [f32; 3] {
        let h = self.n[3];
        [p[0] * h + self.n[0], p[1] * h + self.n[1], p[2] * h + self.n[2]]
    }
}

fn upright_n(v: &[[f32; 3]]) -> [f32; 4] {
    if v.is_empty() {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let lo = (0..3).map(|i| v.iter().map(|p| p[i]).fold(f32::MAX, f32::min)).collect::<Vec<_>>();
    let hi = (0..3).map(|i| v.iter().map(|p| p[i]).fold(f32::MIN, f32::max)).collect::<Vec<_>>();
    [(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0, (hi[1] - lo[1]).max(1e-6)]
}

fn upright(v: &mut [[f32; 3]]) {
    if v.is_empty() {
        return;
    }
    let lo = (0..3).map(|i| v.iter().map(|p| p[i]).fold(f32::MAX, f32::min)).collect::<Vec<_>>();
    let hi = (0..3).map(|i| v.iter().map(|p| p[i]).fold(f32::MIN, f32::max)).collect::<Vec<_>>();
    let h = (hi[1] - lo[1]).max(1e-6);
    let (cx, cz) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0);
    for p in v.iter_mut() {
        *p = [(p[0] - cx) / h, (p[1] - lo[1]) / h, (p[2] - cz) / h];
    }
}

impl Mesh {
    /// From preview.json: centred on its floor, one unit tall, Y up.
    pub fn from_preview(j: &serde_json::Value) -> Option<Mesh> {
        let num = |k: &str| j.get(k).and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect::<Vec<f64>>()).unwrap_or_default();
        let (v, f, c) = (num("v"), num("f"), num("c"));
        if v.len() < 9 || f.len() < 3 {
            return None;
        }
        let mut verts: Vec<[f32; 3]> = v.chunks(3).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
        let n = upright_n(&verts);
        upright(&mut verts);
        let mut s: Vec<[f32; 3]> = num("s").chunks(3).filter(|p| p.len() == 3).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
        upright(&mut s);
        let sc: Vec<[u8; 3]> = num("sc").chunks(3).filter(|t| t.len() == 3).map(|t| [t[0] as u8, t[1] as u8, t[2] as u8]).collect();
        let nv = verts.len() as u32;
        let faces: Vec<[u32; 3]> = f.chunks(3).filter(|t| t.len() == 3).map(|t| [t[0] as u32, t[1] as u32, t[2] as u32]).filter(|t| t.iter().all(|i| *i < nv)).collect();
        let cols: Vec<[u8; 3]> = c.chunks(3).filter(|t| t.len() == 3).map(|t| [t[0] as u8, t[1] as u8, t[2] as u8]).collect();
        Some(Mesh { v: verts, f: faces, c: cols, s, sc, n })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cam {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: (f32, f32),
}

impl Default for Cam {
    fn default() -> Self {
        Cam { yaw: 0.35, pitch: 0.16, zoom: 1.0, pan: (0.0, 0.0) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    Shape,
    Clay,
    Real,
    Wire,
    Splat,
}

/// The lights to pick from: (name, the light's colour, the glow behind, the background, how strong).
pub const LIGHTS: [(&str, [u8; 3], [u8; 3], [u8; 3], f32); 5] = [
    ("workshop", [255, 214, 160], [255, 160, 70], [43, 35, 32], 1.0),
    ("daylight", [255, 255, 250], [200, 215, 235], [40, 42, 46], 1.0),
    ("studio", [235, 240, 255], [120, 130, 160], [26, 27, 32], 1.1),
    ("candle", [255, 170, 90], [255, 120, 40], [24, 16, 12], 0.85),
    // the generators' stage: a cool key light and a warm rim, on a dark floor (boards forge-generators/*)
    ("stage", [235, 238, 255], [255, 170, 120], [30, 27, 34], 1.05),
];

/// Rig it and Animate it: the skeleton over the model (view space), the model bent by it, its skin's weights as
/// colours, the frames before (onion skin), and what a click does (pick a joint, move it, add a bone, paint).
#[derive(Debug, Clone, Default)]
pub struct Overlay {
    pub joints: Vec<[f32; 3]>,
    pub parent: Vec<i32>,
    pub root: Vec<bool>,
    pub foot: Vec<bool>,
    pub picked: Option<usize>,
    pub show_mesh: bool,
    pub show_bones: bool,
    pub verts: Option<Vec<[f32; 3]>>,
    pub face_cols: Option<Vec<[u8; 3]>>,
    pub onion: Vec<Vec<[f32; 3]>>,
    /// soft lights on the model: (place, colour, size in view units)
    pub glow: Vec<([f32; 3], [u8; 3], f32)>,
    /// the floor: (stair depth, stair height) for stairs, and how far it has moved under the feet
    pub stairs: Option<(f32, f32)>,
    pub floor_shift: f32,
    pub tool: Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Tool {
    #[default]
    None,
    Move,
    Add,
    Paint,
}

#[derive(Debug, Clone, Copy)]
pub enum RigEv {
    Pick(usize),
    Move(usize, [f32; 3]),
    Drop(usize, [f32; 3]),
    At([f32; 3]),
}

pub struct Viewport<'a, M> {
    pub rig: Option<Overlay>,
    pub on_rig: Option<fn(RigEv) -> M>,
    pub mesh: Option<&'a Mesh>,
    pub cam: Cam,
    pub look: Look,
    pub light: usize,
    pub floor: bool,
    pub cache: &'a Cache,
    pub on_cam: fn(Cam) -> M,
}

#[derive(Default)]
pub struct St {
    drag: Option<(mouse::Button, Point)>,
    joint: Option<(usize, f32)>,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}
fn ellipse(c: Point, rx: f32, ry: f32) -> Path {
    Path::new(|p| {
        for i in 0..=36 {
            let a = i as f32 / 36.0 * std::f32::consts::TAU;
            let q = Point::new(c.x + rx * a.cos(), c.y + ry * a.sin());
            if i == 0 {
                p.move_to(q);
            } else {
                p.line_to(q);
            }
        }
        p.close();
    })
}
fn rgb(c: [u8; 3], k: f32) -> Color {
    Color::from_rgb((c[0] as f32 / 255.0 * k).min(1.0), (c[1] as f32 / 255.0 * k).min(1.0), (c[2] as f32 / 255.0 * k).min(1.0))
}

impl<'a, M> Viewport<'a, M> {
    /// The camera's view of a point (model space, one unit tall): screen x, y and its depth.
    fn project(&self, p: [f32; 3], b: Size) -> (f32, f32, f32) {
        let (sy, cy) = self.cam.yaw.sin_cos();
        let (sp, cp) = self.cam.pitch.sin_cos();
        let q = [p[0], p[1] - 0.5, p[2]];
        let x = q[0] * cy + q[2] * sy;
        let z0 = -q[0] * sy + q[2] * cy;
        let y = q[1] * cp - z0 * sp;
        let z = q[1] * sp + z0 * cp;
        let dist = 3.2;
        let f = b.height * 0.42 * self.cam.zoom * dist / (dist - z).max(0.3);
        (b.width / 2.0 + x * f + self.cam.pan.0, b.height * 0.52 - y * f + self.cam.pan.1, z)
    }
    /// A screen point at a depth back to view space (project's inverse).
    fn unproject(&self, sx: f32, sy: f32, z: f32, b: Size) -> [f32; 3] {
        let (sy_, cy) = self.cam.yaw.sin_cos();
        let (sp, cp) = self.cam.pitch.sin_cos();
        let dist = 3.2;
        let f = b.height * 0.42 * self.cam.zoom * dist / (dist - z).max(0.3);
        let x = (sx - b.width / 2.0 - self.cam.pan.0) / f;
        let y = -(sy - b.height * 0.52 - self.cam.pan.1) / f;
        let q1 = y * cp + z * sp;
        let z0 = -y * sp + z * cp;
        let q0 = x * cy - z0 * sy_;
        let q2 = x * sy_ + z0 * cy;
        [q0, q1 + 0.5, q2]
    }
    fn near_joint(&self, pt: Point, b: Size) -> Option<(usize, f32)> {
        let o = self.rig.as_ref()?;
        if !o.show_bones {
            return None;
        }
        let mut best: Option<(usize, f32, f32)> = None;
        for (i, j) in o.joints.iter().enumerate() {
            let q = self.project(*j, b);
            let d = ((q.0 - pt.x).powi(2) + (q.1 - pt.y).powi(2)).sqrt();
            if d < 14.0 && best.map(|x| d < x.1).unwrap_or(true) {
                best = Some((i, d, q.2));
            }
        }
        best.map(|x| (x.0, x.2))
    }
}

impl<'a, M: Clone> canvas::Program<M> for Viewport<'a, M> {
    type State = St;

    fn update(&self, st: &mut St, event: &canvas::Event, b: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<M>> {
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(btn @ (mouse::Button::Left | mouse::Button::Right))) => {
                let pt = cursor.position_in(b)?;
                if *btn == mouse::Button::Left {
                    if let (Some(o), Some(on)) = (self.rig.as_ref(), self.on_rig) {
                        if let Some((j, z)) = self.near_joint(pt, b.size()) {
                            if o.tool == Tool::Move {
                                st.joint = Some((j, z));
                            }
                            return Some(canvas::Action::publish(on(RigEv::Pick(j))).and_capture());
                        }
                        if o.tool == Tool::Paint {
                            // the point of the model under the click (the nearest drawn point)
                            let vs = o.verts.as_deref().or(self.mesh.map(|m| m.v.as_slice()))?;
                            let mut best = (f32::MAX, [0.0f32; 3]);
                            for v in vs {
                                let q = self.project(*v, b.size());
                                let d = (q.0 - pt.x).powi(2) + (q.1 - pt.y).powi(2);
                                if d < best.0 {
                                    best = (d, *v);
                                }
                            }
                            if best.0 < 400.0 {
                                return Some(canvas::Action::publish(on(RigEv::At(best.1))).and_capture());
                            }
                        }
                        if o.tool == Tool::Add {
                            let z = o.picked.and_then(|j| o.joints.get(j)).map(|j| self.project(*j, b.size()).2).unwrap_or(0.0);
                            return Some(canvas::Action::publish(on(RigEv::At(self.unproject(pt.x, pt.y, z, b.size())))).and_capture());
                        }
                    }
                }
                st.drag = Some((*btn, pt));
                Some(canvas::Action::request_redraw().and_capture())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if st.joint.is_some() => {
                let (j, z) = st.joint?;
                let pt = cursor.position_in(b)?;
                let on = self.on_rig?;
                Some(canvas::Action::publish(on(RigEv::Move(j, self.unproject(pt.x, pt.y, z, b.size())))).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(_)) if st.joint.is_some() => {
                let (j, z) = st.joint.take()?;
                let pt = cursor.position_in(b)?;
                let on = self.on_rig?;
                Some(canvas::Action::publish(on(RigEv::Drop(j, self.unproject(pt.x, pt.y, z, b.size())))).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let (btn, last) = st.drag?;
                let pt = cursor.position_in(b).unwrap_or(last);
                let (dx, dy) = (pt.x - last.x, pt.y - last.y);
                if dx.abs() + dy.abs() < 0.5 {
                    return None;
                }
                st.drag = Some((btn, pt));
                let mut c = self.cam;
                if btn == mouse::Button::Left {
                    c.yaw += dx * 0.01;
                    c.pitch = (c.pitch + dy * 0.01).clamp(-1.2, 1.2);
                } else {
                    c.pan = (c.pan.0 + dx, c.pan.1 + dy);
                }
                Some(canvas::Action::publish((self.on_cam)(c)).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(_)) => {
                st.drag.take()?;
                Some(canvas::Action::request_redraw())
            }
            // touch: a finger turns it as the mouse's drag does (red flag 21)
            canvas::Event::Touch(iced::touch::Event::FingerPressed { position, .. }) if b.contains(*position) => {
                st.drag = Some((mouse::Button::Left, Point::new(position.x - b.x, position.y - b.y)));
                Some(canvas::Action::request_redraw().and_capture())
            }
            canvas::Event::Touch(iced::touch::Event::FingerMoved { position, .. }) => {
                let (btn, last) = st.drag?;
                let pt = Point::new(position.x - b.x, position.y - b.y);
                let (dx, dy) = (pt.x - last.x, pt.y - last.y);
                if dx.abs() + dy.abs() < 0.5 {
                    return None;
                }
                st.drag = Some((btn, pt));
                let mut c = self.cam;
                c.yaw += dx * 0.01;
                c.pitch = (c.pitch + dy * 0.01).clamp(-1.2, 1.2);
                Some(canvas::Action::publish((self.on_cam)(c)).and_capture())
            }
            canvas::Event::Touch(iced::touch::Event::FingerLifted { .. } | iced::touch::Event::FingerLost { .. }) => {
                st.drag.take()?;
                Some(canvas::Action::request_redraw())
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(b) => {
                let y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };
                let mut c = self.cam;
                c.zoom = (c.zoom * 1.1f32.powf(y)).clamp(0.3, 4.0);
                Some(canvas::Action::publish((self.on_cam)(c)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, _st: &St, r: &Renderer, _t: &Theme, b: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        let g = self.cache.draw(r, b.size(), |f: &mut Frame| {
            let sz = b.size();
            let (_, lc, glow, bgc, power) = LIGHTS[self.light.min(LIGHTS.len() - 1)];
            // the room: its dark, the glow behind the model (soft rings), the floor
            f.fill(&Path::rectangle(Point::ORIGIN, sz), rgb(bgc, 0.62));
            let c = Point::new(sz.width / 2.0, sz.height * 0.45);
            for i in 0..14 {
                let k = i as f32 / 14.0;
                let rad = sz.height * (0.75 - 0.5 * k);
                f.fill(&Path::circle(c, rad), Color { a: 0.05 + 0.02 * k, ..rgb(bgc, 1.0 + 0.4 * k) });
            }
            if self.mesh.is_some() {
                for i in 0..10 {
                    let k = i as f32 / 10.0;
                    f.fill(&Path::circle(c, sz.height * (0.3 - 0.24 * k)), Color { a: 0.06 * power, ..rgb(glow, 1.0) });
                }
            }
            if self.floor {
                let lines = Color::from_rgba8(0x3a, 0x32, 0x2c, 0.35);
                let shift = self.rig.as_ref().map(|o| o.floor_shift.rem_euclid(0.12)).unwrap_or(0.0);
                for k in -10..=10 {
                    let x = k as f32 * 0.12;
                    let xs = x - shift;
                    let (a, b2) = (self.project([x, 0.0, -1.2], sz), self.project([x, 0.0, 1.2], sz));
                    f.stroke(&Path::line(Point::new(a.0, a.1), Point::new(b2.0, b2.1)), Stroke::default().with_color(lines).with_width(1.0));
                    let (a, b2) = (self.project([-1.2, 0.0, xs], sz), self.project([1.2, 0.0, xs], sz));
                    f.stroke(&Path::line(Point::new(a.0, a.1), Point::new(b2.0, b2.1)), Stroke::default().with_color(lines).with_width(1.0));
                }
                // stairs under the feet (Floor: stairs): their edges as the move goes up them, in place
                if let Some((depth, h)) = self.rig.as_ref().and_then(|o| o.stairs) {
                    let sh = self.rig.as_ref().map(|o| o.floor_shift).unwrap_or(0.0);
                    let edge = Color::from_rgba8(0x8a, 0x76, 0x62, 0.55);
                    let yat = |z: f32| h * ((z + sh) / depth).floor() - h / depth * (z + sh) + h / 2.0;
                    let mut z = -1.2f32;
                    while z < 1.2 {
                        let z2 = (((z + sh) / depth).floor() + 1.0) * depth - sh;
                        let z2 = z2.min(1.2);
                        for x in [-0.6f32, 0.6] {
                            let (a, b2) = (self.project([x, yat(z), z], sz), self.project([x, yat(z2 - 1e-4), z2], sz));
                            f.stroke(&Path::line(Point::new(a.0, a.1), Point::new(b2.0, b2.1)), Stroke::default().with_color(edge).with_width(1.4));
                        }
                        let (a, b2) = (self.project([-0.6, yat(z2 - 1e-4), z2], sz), self.project([0.6, yat(z2 - 1e-4), z2], sz));
                        f.stroke(&Path::line(Point::new(a.0, a.1), Point::new(b2.0, b2.1)), Stroke::default().with_color(edge).with_width(1.4));
                        z = z2 + 1e-3;
                    }
                }
            }
            let Some(m) = self.mesh else { return };
            // its shadow and the light's pool on the floor
            let foot = self.project([0.0, 0.0, 0.0], sz);
            let w = sz.height * 0.42 * self.cam.zoom * 0.9;
            for i in 0..8 {
                let k = i as f32 / 8.0;
                let e = ellipse(Point::new(foot.0, foot.1), w * (1.3 - k), w * (0.2 - 0.15 * k));
                f.fill(&e, Color { a: 0.04 * power, ..rgb(glow, 1.0) });
            }
            let sh = ellipse(Point::new(foot.0, foot.1), w * 0.45, w * 0.07);
            f.fill(&sh, Color::from_rgba(0.0, 0.0, 0.0, 0.45));
            // a splat: its own points, far to near, each a small dot of its colour in the light
            if self.look == Look::Splat && !m.s.is_empty() {
                let mut pts: Vec<(f32, f32, f32, usize)> = m.s.iter().enumerate().map(|(i, p)| { let q = self.project(*p, sz); (q.0, q.1, q.2, i) }).collect();
                pts.sort_by(|x, y| x.2.partial_cmp(&y.2).unwrap_or(std::cmp::Ordering::Equal));
                let r = (sz.height * 0.0032 * self.cam.zoom).clamp(1.0, 5.0);
                for (x, y, _, i) in pts {
                    let c = m.sc.get(i).copied().unwrap_or([200, 200, 200]);
                    let shade = [((c[0] as f32) * (lc[0] as f32 / 255.0)) as u8, ((c[1] as f32) * (lc[1] as f32 / 255.0)) as u8, ((c[2] as f32) * (lc[2] as f32 / 255.0)) as u8];
                    f.fill(&Path::rectangle(Point::new(x - r / 2.0, y - r / 2.0), Size::new(r, r)), rgb(shade, 0.55 + 0.45 * power));
                }
                return;
            }
            // the faces, far to near, each lit by the light (from the front left, a little above) and the room; a rig's
            // bent model when it's moving, its skin's weights as colours, none at all in the Bones view
            let ov = self.rig.as_ref();
            let vv: &[[f32; 3]] = ov.and_then(|o| o.verts.as_deref()).filter(|v| v.len() == m.v.len()).unwrap_or(&m.v);
            let fc = ov.and_then(|o| o.face_cols.as_deref()).filter(|c| c.len() == m.f.len());
            let show_mesh = ov.map(|o| o.show_mesh).unwrap_or(true);
            let pts: Vec<(f32, f32, f32)> = vv.iter().map(|p| self.project(*p, sz)).collect();
            let (sy, cy) = self.cam.yaw.sin_cos();
            let light = norm([-0.5 * cy + 0.8 * sy, 0.7, 0.5 * sy + 0.8 * cy]);
            let eye = norm([sy, self.cam.pitch.sin(), cy]);
            let mut order: Vec<(f32, usize)> = Vec::with_capacity(m.f.len());
            for (i, t) in m.f.iter().enumerate() {
                let (a, b2, c2) = (pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
                // every face, far to near (models come with either winding, so none is skipped but the empty ones)
                let area = (b2.0 - a.0) * (c2.1 - a.1) - (b2.1 - a.1) * (c2.0 - a.0);
                if area.abs() < 0.01 {
                    continue;
                }
                order.push(((a.2 + b2.2 + c2.2) / 3.0, i));
            }
            order.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
            let base = match self.look {
                Look::Shape => [196, 192, 188],
                Look::Clay => [196, 132, 96],
                _ => [180, 180, 180],
            };
            for (_, i) in order.into_iter().filter(|_| show_mesh) {
                let t = m.f[i];
                let (p0, p1, p2) = (vv[t[0] as usize], vv[t[1] as usize], vv[t[2] as usize]);
                let n = norm(cross(sub(p1, p0), sub(p2, p0)));
                let n = if dot(n, eye) < 0.0 { [-n[0], -n[1], -n[2]] } else { n };
                let lit = dot(n, light).max(0.0) * 0.75 * power + 0.22 + dot(n, eye).abs().powf(8.0) * 0.12;
                let col = match (fc, self.look) {
                    (Some(c), _) => c[i],
                    (None, Look::Real) => m.c.get(i).copied().unwrap_or(base),
                    _ => base,
                };
                let shade = [((col[0] as f32) * (lc[0] as f32 / 255.0)) as u8, ((col[1] as f32) * (lc[1] as f32 / 255.0)) as u8, ((col[2] as f32) * (lc[2] as f32 / 255.0)) as u8];
                let (a, b2, c2) = (pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
                let tri = Path::new(|p| {
                    p.move_to(Point::new(a.0, a.1));
                    p.line_to(Point::new(b2.0, b2.1));
                    p.line_to(Point::new(c2.0, c2.1));
                    p.close();
                });
                if self.look == Look::Wire {
                    f.stroke(&tri, Stroke::default().with_color(Color::from_rgba8(0xff, 0x8a, 0x3d, 0.55)).with_width(0.6));
                } else {
                    let fill = rgb(shade, lit);
                    f.fill(&tri, fill);
                    // the seams between faces closed with the face's own colour
                    f.stroke(&tri, Stroke::default().with_color(fill).with_width(0.6));
                }
            }
            if let Some(o) = ov {
                self.draw_rig(f, o, sz);
            }
        });
        vec![g]
    }

    fn mouse_interaction(&self, st: &St, b: Rectangle, c: mouse::Cursor) -> mouse::Interaction {
        if let (Some(o), Some(pt)) = (self.rig.as_ref(), c.position_in(b)) {
            if st.joint.is_some() || self.near_joint(pt, b.size()).is_some() {
                return mouse::Interaction::Pointer;
            }
            if o.tool != Tool::None {
                return mouse::Interaction::Crosshair;
            }
        }
        if st.drag.is_some() {
            mouse::Interaction::Grabbing
        } else if c.is_over(b) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }
}

impl<'a, M> Viewport<'a, M> {
    /// The skeleton: soft glows where the picked joint pulls and feet are down, the frames before as faint wide
    /// strokes (onion skin), each bone a line, each joint a ring (the root orange, a foot on the floor green, the
    /// picked one lit).
    fn draw_rig(&self, f: &mut Frame, o: &Overlay, sz: Size) {
        let s = sz.height * 0.42 * self.cam.zoom;
        for (p, c, r) in &o.glow {
            let q = self.project(*p, sz);
            for i in 0..8 {
                let k = i as f32 / 8.0;
                f.fill(&Path::circle(Point::new(q.0, q.1), s * r * (1.0 - 0.7 * k)), Color::from_rgba8(c[0], c[1], c[2], 0.07 + 0.05 * k));
            }
        }
        if !o.show_bones {
            return;
        }
        for (n, fr) in o.onion.iter().enumerate() {
            let a = 0.10 + 0.06 * n as f32;
            for (i, p) in o.parent.iter().enumerate() {
                if *p < 0 || i >= fr.len() || *p as usize >= fr.len() {
                    continue;
                }
                let (x, y) = (self.project(fr[i], sz), self.project(fr[*p as usize], sz));
                f.stroke(&Path::line(Point::new(x.0, x.1), Point::new(y.0, y.1)), Stroke::default().with_color(Color::from_rgba(0.55, 0.62, 0.72, a)).with_width(9.0).with_line_cap(iced::widget::canvas::LineCap::Round));
            }
        }
        let bone = Color::from_rgb8(0x6c, 0xc4, 0xf0);
        let pr: Vec<(f32, f32, f32)> = o.joints.iter().map(|p| self.project(*p, sz)).collect();
        for (i, p) in o.parent.iter().enumerate() {
            if *p < 0 || *p as usize >= pr.len() {
                continue;
            }
            let (a, b) = (pr[i], pr[*p as usize]);
            f.stroke(&Path::line(Point::new(a.0, a.1), Point::new(b.0, b.1)), Stroke::default().with_color(Color { a: 0.35, ..bone }).with_width(5.0));
            f.stroke(&Path::line(Point::new(a.0, a.1), Point::new(b.0, b.1)), Stroke::default().with_color(bone).with_width(2.2));
        }
        for (i, q) in pr.iter().enumerate() {
            let c = Point::new(q.0, q.1);
            let (fill, ring, r) = if o.root.get(i).copied().unwrap_or(false) {
                (Color::from_rgb8(0xff, 0x8a, 0x3d), Color::from_rgb8(0xff, 0xb0, 0x70), 6.0)
            } else if o.foot.get(i).copied().unwrap_or(false) {
                (Color::from_rgb8(0x4a, 0xe0, 0xb0), Color::from_rgb8(0x9a, 0xf5, 0xd4), 5.0)
            } else {
                (Color::from_rgb8(0x1a, 0x24, 0x30), bone, 4.2)
            };
            if o.picked == Some(i) {
                f.fill(&Path::circle(c, r + 5.0), Color::from_rgba8(0xff, 0x8a, 0x3d, 0.35));
            }
            f.fill(&Path::circle(c, r), fill);
            f.stroke(&Path::circle(c, r), Stroke::default().with_color(if o.picked == Some(i) { Color::from_rgb8(0xff, 0x8a, 0x3d) } else { ring }).with_width(1.6));
        }
    }
}
