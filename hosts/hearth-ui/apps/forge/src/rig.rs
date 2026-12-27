//! Rig it and Animate it (docs/mockups/checklists/forge-rig-animate.md; boards forge-rig-animate/01-rig.png,
//! 02-animate.png and 03-any-body.png). A made model gets a skeleton and skin on the Nvidia PC (UniRig, Puppeteer, or
//! both with the better kept: helper/forge_rig.py), then moves for whatever body it has: walk-type moves for any
//! number of legs, motion capture for two-legged ones, and moves from words or a video. This draws the three pages
//! from what the service keeps with each model (rig.json, preview-rig.json, moves.json) and bends the preview here:
//! the bend test, Try a pose, and every move playing, each point moved by its 4 bones.

use crate::view3d::{self, Cam, Look, Mesh, Overlay, RigEv, Tool};
use crate::{forge, App, Msg};
use hearth_oss::w::{self, Sz, Tg};
use hearth_ui::run;
use hearth_ui::ui::{self, t, tb};
use hearth_ui::Pal;
use iced::widget::canvas::{self, Cache, Frame, Geometry, Path, Stroke};
use iced::widget::{canvas as canvas_w, column, container, mouse_area, row, scrollable, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Task, Theme};
use serde_json::{json, Value};
use std::collections::HashMap;

type E<'a> = Element<'a, Msg>;

#[derive(Debug, Clone)]
pub enum RMsg {
    Got(String, Option<Value>, Option<Value>, Option<Vec<u8>>, Option<Value>),
    Card(String, Option<Value>, Option<Value>, Option<Mesh>),
    Pick(&'static str, Value),
    View(&'static str),
    Leg(usize),
    Ev(RigEv),
    Tool(Tool),
    Pose,
    Bend,
    Undo,
    RigIt,
    Says(String),
    SaysGo,
    Names(&'static str),
    Posted(Result<Value, String>),
    Smooth,
    Anim(&'static str, Value),
    Feet(usize, f32),
    Play,
    PlayMove(usize),
    Scrub(f32),
    Speed,
    Onion,
    Follow,
    Frame,
    AddMove(String),
    Words(String),
    WordsGo,
    Video,
    VideoPicked(Option<String>),
    NewWords(String),
    NewGo,
    Send(&'static str),
    Sent(Result<String, String>),
    Drop(std::path::PathBuf),
    Import(Option<String>),
    SpeedEdit(String),
    SpeedGo,
}

#[derive(Default)]
pub struct RigState {
    pub id: String,
    pub rig: Value,
    pub w: Vec<([u16; 4], [f32; 4])>,
    pub moves: Value,
    pub leg: usize,
    pub picked: Option<usize>,
    pub tool: Tool,
    pub bend: bool,
    pub pose: bool,
    pub moved: HashMap<usize, [f32; 3]>,
    pub says: Option<String>,
    pub t: f32,
    pub playing: bool,
    pub mv: usize,
    pub speed: f32,
    pub onion: bool,
    pub follow: bool,
    pub words: String,
    pub new_words: String,
    pub speed_edit: Option<String>,
    pub said: String,
    pub cards: HashMap<String, (Value, Value, Option<Mesh>)>,
    pub caches: HashMap<String, Cache>,
    pub asked: std::collections::HashSet<String>,
    pub done: Value,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn n(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}
fn arr<'v>(v: &'v Value, k: &str) -> Vec<&'v Value> {
    v.get(k).and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default()
}

// ------------------------------------------------------------------ small maths (quaternions: x y z w)

fn qmul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0], a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]]
}
fn qrot(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let u = [q[0], q[1], q[2]];
    let s = q[3];
    let d = u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let uu = u[0] * u[0] + u[1] * u[1] + u[2] * u[2];
    let c = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    [0, 1, 2].map(|i| 2.0 * d * u[i] + (s * s - uu) * v[i] + 2.0 * s * c[i])
}
fn qaxis(ax: [f32; 3], a: f32) -> [f32; 4] {
    let l = (ax[0] * ax[0] + ax[1] * ax[1] + ax[2] * ax[2]).sqrt().max(1e-9);
    let (sn, cs) = (a / 2.0).sin_cos();
    [ax[0] / l * sn, ax[1] / l * sn, ax[2] / l * sn, cs]
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn lerp(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}
fn nlerp(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let b = if d < 0.0 { [-b[0], -b[1], -b[2], -b[3]] } else { b };
    let q = [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * k);
    let l = (q.iter().map(|x| x * x).sum::<f32>()).sqrt().max(1e-9);
    q.map(|x| x / l)
}

// ------------------------------------------------------------------ the open model's rig

pub struct Joints {
    pub rest: Vec<[f32; 3]>,
    pub parent: Vec<i32>,
    pub kind: Vec<String>,
    pub foot: Vec<bool>,
}

pub fn joints(rj: &Value, m: &Mesh) -> Joints {
    let js = arr(rj, "joints");
    Joints {
        rest: js.iter().map(|j| {
            let p: Vec<f32> = j.get("p").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_f64().map(|v| v as f32)).collect()).unwrap_or_default();
            m.to_view([p.first().copied().unwrap_or(0.0), p.get(1).copied().unwrap_or(0.0), p.get(2).copied().unwrap_or(0.0)])
        }).collect(),
        parent: js.iter().map(|j| j.get("parent").and_then(Value::as_i64).unwrap_or(-1) as i32).collect(),
        kind: js.iter().map(|j| s(j, "kind")).collect(),
        foot: js.iter().map(|j| j.get("foot").and_then(Value::as_bool).unwrap_or(false)).collect(),
    }
}

/// Every joint's turn (from rest) and place from local turns about each joint (the bend test, Try a pose, a moved joint).
fn fk(j: &Joints, local: &HashMap<usize, [f32; 4]>, moved: &HashMap<usize, [f32; 3]>) -> (Vec<[f32; 4]>, Vec<[f32; 3]>) {
    let n = j.rest.len();
    let mut q = vec![[0.0, 0.0, 0.0, 1.0f32]; n];
    let mut p = j.rest.clone();
    let mut done = vec![false; n];
    fn go(i: usize, j: &Joints, local: &HashMap<usize, [f32; 4]>, moved: &HashMap<usize, [f32; 3]>, q: &mut Vec<[f32; 4]>, p: &mut Vec<[f32; 3]>, done: &mut Vec<bool>) {
        if done[i] {
            return;
        }
        let par = j.parent[i];
        if par >= 0 && (par as usize) < j.rest.len() {
            let pi = par as usize;
            go(pi, j, local, moved, q, p, done);
            let off = sub(moved.get(&i).copied().unwrap_or(j.rest[i]), j.rest[pi]);
            p[i] = add(p[pi], qrot(q[pi], off));
            q[i] = qmul(q[pi], local.get(&i).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]));
        } else {
            p[i] = moved.get(&i).copied().unwrap_or(j.rest[i]);
            q[i] = local.get(&i).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
        }
        done[i] = true;
    }
    for i in 0..n {
        go(i, j, local, moved, &mut q, &mut p, &mut done);
    }
    (q, p)
}

/// Each preview point moved by its 4 bones (linear blend skinning).
fn skin(m: &Mesh, w: &[([u16; 4], [f32; 4])], rest: &[[f32; 3]], q: &[[f32; 4]], p: &[[f32; 3]]) -> Vec<[f32; 3]> {
    m.v.iter().enumerate().map(|(i, v)| {
        let Some((jj, ww)) = w.get(i) else { return *v };
        let mut o = [0.0f32; 3];
        let mut tw = 0.0;
        for k in 0..4 {
            let j = jj[k] as usize;
            if ww[k] <= 0.0 || j >= rest.len() {
                continue;
            }
            let r = add(qrot(q[j], sub(*v, rest[j])), p[j]);
            o = [o[0] + r[0] * ww[k], o[1] + r[1] * ww[k], o[2] + r[2] * ww[k]];
            tw += ww[k];
        }
        if tw > 0.0 { [o[0] / tw, o[1] / tw, o[2] / tw] } else { *v }
    }).collect()
}

/// The ramp the skin view and its key use: none … all of it.
pub fn ramp(x: f32) -> [u8; 3] {
    let stops: [(f32, [u8; 3]); 6] = [(0.0, [0x3a, 0x3f, 0xc8]), (0.2, [0x2f, 0x9c, 0xe8]), (0.4, [0x3f, 0xd0, 0xb0]), (0.6, [0x9c, 0xd8, 0x4a]), (0.8, [0xf0, 0xb8, 0x3a]), (1.0, [0xf0, 0x55, 0x3a])];
    let x = x.clamp(0.0, 1.0);
    for k in 0..5 {
        let (a, ca) = stops[k];
        let (b, cb) = stops[k + 1];
        if x <= b {
            let u = (x - a) / (b - a);
            return [0, 1, 2].map(|i| (ca[i] as f32 + (cb[i] as f32 - ca[i] as f32) * u) as u8);
        }
    }
    stops[5].1
}

impl RigState {
    pub fn legs(&self) -> Vec<&Value> {
        arr(&self.rig, "legs")
    }
    /// The joint the skin view shows: the one you picked, else the picked leg's middle (its knee).
    pub fn shown_joint(&self) -> Option<usize> {
        self.picked.or_else(|| {
            let l = self.legs().get(self.leg).copied()?;
            let js: Vec<usize> = arr(l, "joints").iter().filter_map(|x| x.as_u64().map(|v| v as usize)).collect();
            js.get(js.len() / 2).copied()
        })
    }
    fn mv_cur(&self) -> Option<&Value> {
        arr(&self.moves, "moves").into_iter().filter(|m| s(m, "state") == "made").nth(self.mv)
    }
}

/// The overlay the viewport draws: the skeleton as it stands now (bent or moving), the bent preview, the skin's
/// weights as colours, the glows, the frames before.
pub fn overlay(a: &App, page: &str, view: &str) -> Option<Overlay> {
    let r = &a.rg;
    let m = a.mesh.as_ref().filter(|m| m.0 == r.id).map(|m| &m.1)?;
    if r.rig.is_null() {
        return None;
    }
    let j = joints(&r.rig, m);
    if j.rest.is_empty() {
        return None;
    }
    let mut o = Overlay { parent: j.parent.clone(), root: j.kind.iter().map(|k| k == "root").collect(), show_mesh: view != "bones", show_bones: view != "model", tool: r.tool, ..Default::default() };
    let (q, p, onion) = if page == "animate" {
        match r.mv_cur() {
            Some(mv) => {
                let fr = |f: usize| -> (Vec<[f32; 4]>, Vec<[f32; 3]>) {
                    let qs = mv.pointer(&format!("/q/{f}")).and_then(Value::as_array).cloned().unwrap_or_default();
                    let ps = mv.pointer(&format!("/p/{f}")).and_then(Value::as_array).cloned().unwrap_or_default();
                    let qv: Vec<f32> = qs.iter().filter_map(Value::as_f64).map(|x| x as f32).collect();
                    let pv: Vec<f32> = ps.iter().filter_map(Value::as_f64).map(|x| x as f32).collect();
                    ((0..j.rest.len()).map(|k| [qv.get(k * 4).copied().unwrap_or(0.0), qv.get(k * 4 + 1).copied().unwrap_or(0.0), qv.get(k * 4 + 2).copied().unwrap_or(0.0), qv.get(k * 4 + 3).copied().unwrap_or(1.0)]).collect(),
                     (0..j.rest.len()).map(|k| m.to_view([pv.get(k * 3).copied().unwrap_or(0.0), pv.get(k * 3 + 1).copied().unwrap_or(0.0), pv.get(k * 3 + 2).copied().unwrap_or(0.0)])).collect())
                };
                let frames = arr(mv, "q").len().max(1);
                let fps = mv.get("fps").and_then(Value::as_f64).unwrap_or(15.0) as f32;
                let at = r.t * fps;
                let f0 = (at.floor() as usize) % frames;
                let f1 = (f0 + 1) % frames;
                let k = at - at.floor();
                let (q0, p0) = fr(f0);
                let (q1, p1) = fr(f1);
                let q: Vec<[f32; 4]> = q0.iter().zip(q1.iter()).map(|(a, b)| nlerp(*a, *b, k)).collect();
                let p: Vec<[f32; 3]> = p0.iter().zip(p1.iter()).map(|(a, b)| lerp(*a, *b, k)).collect();
                let onion: Vec<Vec<[f32; 3]>> = if r.onion { [6usize, 4, 2].iter().map(|d| fr((f0 + frames * 4 - d) % frames).1).collect() } else { vec![] };
                // the feet down now, green
                let feet = mv.pointer(&format!("/feet/{f0}")).and_then(Value::as_array).cloned().unwrap_or_default();
                let legs = r.legs();
                let mut foot = vec![false; j.rest.len()];
                for (li, l) in legs.iter().enumerate() {
                    let last = arr(l, "joints").last().and_then(|x| x.as_u64()).map(|x| x as usize);
                    // moves.json's feet go Left 1… then Right 1…, as rig.json's legs do
                    if let (Some(fj), Some(d)) = (last, feet.get(li).and_then(Value::as_u64)) {
                        if fj < foot.len() {
                            foot[fj] = d == 1;
                        }
                    }
                }
                o.foot = foot;
                (q, p, onion)
            }
            None => {
                o.foot = j.foot.clone();
                (vec![[0.0, 0.0, 0.0, 1.0]; j.rest.len()], j.rest.clone(), vec![])
            }
        }
    } else {
        // Rig it: the bend test (the picked leg bending), Try a pose (every leg and the spine), a joint being moved
        let mut local: HashMap<usize, [f32; 4]> = HashMap::new();
        let legs = r.legs();
        let bend_leg = |l: &Value, ang: f32, local: &mut HashMap<usize, [f32; 4]>| {
            let js: Vec<usize> = arr(l, "joints").iter().filter_map(|x| x.as_u64().map(|v| v as usize)).filter(|x| *x < j.rest.len()).collect();
            if js.len() < 2 {
                return;
            }
            let d = sub(j.rest[*js.last().unwrap()], j.rest[js[0]]);
            let ax = [d[2], 0.0, -d[0]];
            local.insert(js[0], qaxis(ax, ang));
            if js.len() > 2 {
                local.insert(js[1], qaxis(ax, -ang * 0.8));
            }
        };
        if r.pose {
            for (i, l) in legs.iter().enumerate() {
                bend_leg(l, if i % 2 == 0 { 0.45 } else { -0.3 }, &mut local);
            }
        }
        if r.bend {
            if let Some(l) = legs.get(r.leg) {
                bend_leg(l, 0.6 * (r.t * std::f32::consts::TAU / 1.6).sin(), &mut local);
            }
        }
        o.foot = j.foot.clone();
        let (q, p) = fk(&j, &local, &r.moved);
        (q, p, vec![])
    };
    let moving = page == "animate" || r.bend || r.pose || !r.moved.is_empty();
    if moving && r.w.len() == m.v.len() {
        let mut v = skin(m, &r.w, &j.rest, &q, &p);
        let mut jp = p.clone();
        // Follow it off: the model walks across the floor (and comes round again); on: the floor goes under it
        if page == "animate" {
            let mv = r.mv_cur();
            let speed = mv.and_then(|m| m.get("speed")).and_then(Value::as_f64).unwrap_or(0.0) as f32 / m.n[3].max(1e-6);
            let fwd: Vec<f32> = r.rig.pointer("/forward").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_f64().map(|v| v as f32)).collect()).unwrap_or_else(|| vec![0.0, 0.0, 1.0]);
            let fz = [fwd.first().copied().unwrap_or(0.0), 0.0, fwd.get(2).copied().unwrap_or(1.0)];
            let travel = speed * r.t;
            if r.follow {
                o.floor_shift = travel;
            } else {
                let k = (travel + 0.6).rem_euclid(1.2) - 0.6;
                let off = [fz[0] * k, 0.0, fz[2] * k];
                v.iter_mut().for_each(|x| *x = add(*x, off));
                jp.iter_mut().for_each(|x| *x = add(*x, off));
            }
            if mv.map(|m| s(m, "floor") == "stairs").unwrap_or(false) {
                o.stairs = Some((0.26, 0.08));
            }
        }
        o.verts = Some(v);
        o.joints = jp;
    } else {
        o.joints = p;
    }
    o.onion = onion;
    o.picked = r.picked;
    // the skin view: the shown joint's weight on each face; Model + bones: the glow where it pulls, the foot down
    if let Some(sj) = r.shown_joint() {
        if view == "weights" && r.w.len() == m.v.len() {
            let wv: Vec<f32> = r.w.iter().map(|(jj, ww)| (0..4).filter(|k| jj[*k] as usize == sj).map(|k| ww[k]).sum()).collect();
            o.face_cols = Some(m.f.iter().map(|t| {
                let x = (wv[t[0] as usize] + wv[t[1] as usize] + wv[t[2] as usize]) / 3.0;
                if x < 0.02 { [0x2a, 0x26, 0x2a] } else { ramp(x) }
            }).collect());
        } else if page == "rig" && o.show_mesh && o.show_bones {
            if let Some(p) = o.joints.get(sj) {
                o.glow.push((*p, [0xf0, 0x6a, 0x3a], 0.09));
            }
            if let Some(l) = r.legs().get(r.leg) {
                if let Some(f) = arr(l, "joints").last().and_then(|x| x.as_u64()).and_then(|x| o.joints.get(x as usize)) {
                    o.glow.push((*f, [0xc8, 0xb0, 0x3a], 0.06));
                }
            }
        }
    }
    Some(o)
}

// ------------------------------------------------------------------ loading

pub fn load(a: &mut App) -> Task<Msg> {
    let id = a.open.clone();
    let Some(it) = a.item(&id).cloned().or_else(|| a.shown().cloned()) else { return Task::none() };
    let id = s(&it, "id");
    let files: Vec<String> = arr(&it, "files").iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let want_w = a.rg.id != id || a.rg.w.is_empty();
    if a.rg.id != id {
        a.rg.id = id.clone();
        a.rg.rig = Value::Null;
        a.rg.moves = Value::Null;
        a.rg.w.clear();
        a.rg.picked = None;
        a.rg.moved.clear();
        a.rg.leg = 0;
        a.rg.mv = 0;
    }
    let mut t = vec![a.fetch_for(&id)];
    if files.iter().any(|f| f == "rig.json") {
        let b = a.base.clone();
        let id2 = id.clone();
        let wf = want_w && files.iter().any(|f| f == "preview-rig.json");
        t.push(Task::perform(
            forge::bg(move || {
                let j = |f: &str| forge::made_file(&b, &id2, f).and_then(|x| serde_json::from_slice::<Value>(&x).ok());
                (id2.clone(), j("rig.json"), j("moves.json"), if wf { forge::made_file(&b, &id2, "preview-rig.json") } else { None }, j("rig-done.json"))
            }),
            |r| match r {
                Some((i, rj, mj, w, dn)) => Msg::Rig(RMsg::Got(i, rj, mj, w, dn)),
                None => Msg::Rig(RMsg::Posted(Err("it stopped".into()))),
            },
        ));
    }
    Task::batch(t)
}

/// Every rigged model's rig, moves and preview (Your rigged models, Rigged lately).
pub fn load_cards(a: &mut App) -> Task<Msg> {
    let mut t = Vec::new();
    for it in a.made.iter().filter(|m| arr(m, "files").iter().any(|f| f.as_str() == Some("rig.json"))).take(12) {
        let id = s(it, "id");
        if !a.rg.asked.insert(format!("card/{id}/{}", n(it, "at"))) && a.rg.cards.contains_key(&id) {
            continue;
        }
        let b = a.base.clone();
        t.push(Task::perform(
            forge::bg(move || {
                let j = |f: &str| forge::made_file(&b, &id, f).and_then(|x| serde_json::from_slice::<Value>(&x).ok());
                let m = j("preview.json").and_then(|p| Mesh::from_preview(&p)).map(card_size);
                (id.clone(), j("rig.json"), j("moves-ask.json"), m)
            }),
            |r| match r {
                Some((i, rj, mj, m)) => Msg::Rig(RMsg::Card(i, rj, mj, m)),
                None => Msg::Rig(RMsg::Posted(Err("it stopped".into()))),
            },
        ));
    }
    Task::batch(t)
}

fn post(a: &App, path: String, body: Value) -> Task<Msg> {
    let b = a.base.clone();
    Task::perform(forge::bg(move || forge::post_json(&b, &path, &body)), |r| Msg::Rig(RMsg::Posted(r.unwrap_or_else(|| Err("it stopped".into())))))
}

fn rig_ask(a: &App) -> Value {
    json!({"rigger": a.pref("rigWith", "unirig"), "bones": a.pref("rigBones", "usual"), "skin": a.pref("rigSkin", "natural"), "mirror": a.pref("rigMirror", "mirror"),
           "engine": a.pref("rigFor", "o3de"), "names": a.pref("rigNames", "plain"), "says": a.rg.rig.pointer("/options/says").and_then(Value::as_str).unwrap_or("")})
}

pub fn update(a: &mut App, m: RMsg) -> Task<Msg> {
    match m {
        RMsg::Got(id, rj, mj, w, dn) => {
            if id != a.rg.id {
                return Task::none();
            }
            if let Some(dn) = dn {
                a.rg.done = dn;
            }
            if let Some(rj) = rj {
                let changed = a.rg.rig.get("at") != rj.get("at");
                if a.rg.rig.is_null() {
                    let left = arr(&rj, "legs").iter().filter(|l| s(l, "side") == "left").count();
                    a.rg.leg = left / 2;
                }
                a.rg.rig = rj;
                if changed && w.is_none() {
                    // its skin changed: the preview's weights again
                    let b = a.base.clone();
                    let id2 = id.clone();
                    a.cache.clear();
                    return Task::perform(forge::bg(move || forge::made_file(&b, &id2, "preview-rig.json")), move |w| Msg::Rig(RMsg::Got(id.clone(), None, None, w.flatten(), None)));
                }
            }
            if let Some(mj) = mj {
                a.rg.moves = mj;
            }
            if let Some(w) = w.and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                let js: Vec<u16> = arr(&w, "j").iter().filter_map(|x| x.as_u64().map(|v| v as u16)).collect();
                let ws: Vec<f32> = arr(&w, "w").iter().filter_map(|x| x.as_f64().map(|v| v as f32 / 255.0)).collect();
                a.rg.w = js.chunks(4).zip(ws.chunks(4)).filter(|(x, y)| x.len() == 4 && y.len() == 4).map(|(x, y)| ([x[0], x[1], x[2], x[3]], [y[0], y[1], y[2], y[3]])).collect();
            }
            a.cache.clear();
        }
        RMsg::Card(id, rj, mj, m) => {
            if let Some(rj) = rj {
                a.rg.cards.insert(id.clone(), (rj, mj.unwrap_or(Value::Null), m));
                a.rg.caches.entry(id).or_default().clear();
            }
        }
        RMsg::Pick(k, v) => {
            a.menu = None;
            let _ = a.prefs.set(k, v.clone());
            // a choice made after rigging (names, skin, mirror, bones): put on again from the rigger's own result
            if !a.rg.rig.is_null() && matches!(k, "rigBones" | "rigSkin" | "rigMirror" | "rigNames" | "rigFor") {
                let key = match k { "rigBones" => "bones", "rigSkin" => "skin", "rigMirror" => "mirror", "rigNames" => "names", _ => "engine" };
                a.rg.said = "Putting it on again…".into();
                return post(a, format!("/made/{}/rig-edit", a.rg.id), json!({"op": "options", key: v}));
            }
        }
        RMsg::View(v) => {
            let k = if a.page == "animate" { "animView" } else { "rigView" };
            let _ = a.prefs.set(k, json!(v));
            a.cache.clear();
        }
        RMsg::Leg(i) => {
            a.rg.leg = i;
            a.rg.picked = None;
            a.cache.clear();
        }
        RMsg::Ev(e) => {
            match e {
                RigEv::Pick(j) => {
                    a.rg.picked = Some(j);
                    // a joint of a leg picks the leg too
                    if let Some(li) = a.rg.legs().iter().position(|l| arr(l, "joints").iter().any(|x| x.as_u64() == Some(j as u64))) {
                        a.rg.leg = li;
                    }
                }
                RigEv::Move(j, p) => {
                    a.rg.moved.insert(j, p);
                }
                RigEv::Drop(j, p) => {
                    a.rg.moved.insert(j, p);
                    if let Some(m) = a.mesh.as_ref().map(|m| m.1.to_model(p)) {
                        a.rg.said = "Moving the joint…".into();
                        return post(a, format!("/made/{}/rig-edit", a.rg.id), json!({"op": "move", "joint": j, "to": m}));
                    }
                }
                RigEv::At(p) => {
                    let Some(mp) = a.mesh.as_ref().map(|m| m.1.to_model(p)) else { return Task::none() };
                    let Some(j) = a.rg.shown_joint() else { return Task::none() };
                    let size = a.mesh.as_ref().map(|m| m.1.n[3]).unwrap_or(1.0);
                    if a.rg.tool == Tool::Paint {
                        a.rg.said = "Painting…".into();
                        return post(a, format!("/made/{}/rig-edit", a.rg.id), json!({"op": "paint", "joint": j, "at": mp, "radius": 0.06 * size, "amount": 0.35}));
                    }
                    if a.rg.tool == Tool::Add {
                        a.rg.said = "Adding a bone…".into();
                        a.rg.tool = Tool::None;
                        return post(a, format!("/made/{}/rig-edit", a.rg.id), json!({"op": "add", "parent": j, "at": mp}));
                    }
                }
            }
            a.cache.clear();
        }
        RMsg::Tool(t) => a.rg.tool = if a.rg.tool == t { Tool::None } else { t },
        RMsg::Pose => {
            a.rg.pose = !a.rg.pose;
            a.cache.clear();
        }
        RMsg::Bend => {
            a.rg.bend = !a.rg.bend;
            a.cache.clear();
        }
        RMsg::Undo => {
            a.rg.moved.clear();
            return post(a, format!("/made/{}/rig-edit", a.rg.id), json!({"op": "undo"}));
        }
        RMsg::Smooth => {
            let Some(l) = a.rg.legs().get(a.rg.leg).map(|l| s(l, "name")) else { return Task::none() };
            a.rg.said = format!("Smoothing {l}…");
            return post(a, format!("/made/{}/rig-edit", a.rg.id), json!({"op": "smooth", "leg": l}));
        }
        RMsg::RigIt => {
            if a.up != Some(true) {
                a.rg.said = "Hearth Forge isn't reachable on the Nvidia PC yet (Settings).".into();
                return Task::none();
            }
            let Some(it) = a.item(&a.rg.id).or_else(|| a.shown()).cloned() else {
                a.rg.said = "Make a model first.".into();
                return Task::none();
            };
            let mut ask = rig_ask(a);
            ask["again"] = json!(true);
            a.rg.said = "Asking the Nvidia PC…".into();
            return post(a, format!("/made/{}/rig", s(&it, "id")), ask);
        }
        RMsg::Says(v) => a.rg.says = Some(v),
        RMsg::SaysGo => {
            if let Some(v) = a.rg.says.take() {
                a.rg.said = "Taking it as you said…".into();
                let mut ask = rig_ask(a);
                ask["says"] = json!(v);
                return post(a, format!("/made/{}/rig", a.rg.id), ask);
            }
        }
        RMsg::Names(nm) => return update(a, RMsg::Pick("rigNames", json!(nm))),
        RMsg::Posted(r) => {
            match r {
                Ok(v) if v.get("queued").is_some() => a.rg.said = "Rigging it on the Nvidia PC (it's in the queue).".into(),
                Ok(v) => {
                    a.rg.said.clear();
                    if let Some(rj) = v.get("rig") {
                        a.rg.rig = rj.clone();
                        a.rg.moved.clear();
                        a.rg.w.clear();
                    }
                }
                Err(e) => a.rg.said = e,
            }
            let t = load(a);
            return Task::batch([t, Task::perform(forge::bg(|| std::thread::sleep(std::time::Duration::from_secs(3))), |_| Msg::Tick)]);
        }
        RMsg::Anim(k, v) => {
            a.menu = None;
            a.rg.said = "Making its moves again…".into();
            return post(a, format!("/made/{}/animate", a.rg.id), json!({"opts": {k: v}}));
        }
        RMsg::Feet(leg, d) => {
            let Some(mv) = a.rg.mv_cur() else { return Task::none() };
            let mut ph: Vec<f64> = arr(mv, "phases").iter().filter_map(|x| x.as_f64()).collect();
            if leg < ph.len() {
                ph[leg] = (ph[leg] + d as f64).rem_euclid(1.0);
            }
            let legs = ph.iter().map(|x| format!("{x:.3}")).collect::<Vec<_>>().join(",");
            return update(a, RMsg::Anim("legs", json!(legs)));
        }
        RMsg::Play => a.rg.playing = !a.rg.playing,
        RMsg::PlayMove(i) => {
            a.rg.mv = i;
            a.rg.t = 0.0;
            a.rg.playing = true;
            a.cache.clear();
        }
        RMsg::Scrub(x) => {
            if let Some(mv) = a.rg.mv_cur() {
                a.rg.t = x * mv.get("seconds").and_then(Value::as_f64).unwrap_or(1.0) as f32;
            }
            a.rg.playing = false;
            a.cache.clear();
        }
        RMsg::Speed => {
            a.rg.speed = match a.rg.speed { x if x == 1.0 || x == 0.0 => 2.0, x if x == 2.0 => 0.5, _ => 1.0 };
        }
        RMsg::Onion => {
            a.rg.onion = !a.rg.onion;
            a.cache.clear();
        }
        RMsg::Follow => {
            a.rg.follow = !a.rg.follow;
            a.cache.clear();
        }
        RMsg::Frame => {
            let sp = if a.rg.speed == 0.0 { 1.0 } else { a.rg.speed };
            if a.page == "animate" && a.rg.playing {
                a.rg.t += 0.066 * sp;
                if let Some(mv) = a.rg.mv_cur() {
                    let len = mv.get("seconds").and_then(Value::as_f64).unwrap_or(1.0) as f32;
                    if mv.get("loop").and_then(Value::as_bool) == Some(false) && a.rg.t > len {
                        a.rg.t = 0.0;
                    }
                }
            } else if a.page == "rig" && a.rg.bend {
                a.rg.t += 0.066;
            }
            a.cache.clear();
        }
        RMsg::AddMove(nm) => {
            a.menu = None;
            return post(a, format!("/made/{}/animate", a.rg.id), json!({"add": {"name": nm, "kind": "auto"}}));
        }
        RMsg::Words(v) => a.rg.words = v,
        RMsg::WordsGo => {
            let w = a.rg.words.trim().to_string();
            if w.is_empty() {
                a.rg.said = "Say what it does first.".into();
                return Task::none();
            }
            let name: String = w.split([',', '.', ';']).next().unwrap_or(&w).split_whitespace().take(5).collect::<Vec<_>>().join(" ");
            a.rg.said = "Making this move on the Nvidia PC (it's in the queue).".into();
            return post(a, format!("/made/{}/move", a.rg.id), json!({"from": "words", "words": w, "name": name}));
        }
        RMsg::Video => return Task::perform(hearth_oss_kit_a::pick_file("A video of the move", &["*.mp4", "*.mov", "*.webm", "*.mkv"]), |p| Msg::Rig(RMsg::VideoPicked(p))),
        RMsg::VideoPicked(p) => {
            let Some(p) = p else { return Task::none() };
            let Ok(b) = std::fs::read(&p) else { return Task::none() };
            let name = std::path::Path::new(&p).file_stem().map(|x| x.to_string_lossy().replace(['-', '_'], " ")).unwrap_or_else(|| "From a video".into());
            a.rg.said = "Fitting the rig to your video on the Nvidia PC (it's in the queue).".into();
            return post(a, format!("/made/{}/move", a.rg.id), json!({"from": "video", "name": name, "video": hearth_oss::b64::encode(&b)}));
        }
        RMsg::NewWords(v) => a.rg.new_words = v,
        RMsg::NewGo => {
            let w = a.rg.new_words.trim().to_string();
            if w.is_empty() {
                return Task::none();
            }
            let Some(it) = a.item(&a.rg.id).or_else(|| a.shown()).cloned() else {
                a.rg.said = "Make a model first.".into();
                return Task::none();
            };
            let mut ask = rig_ask(a);
            ask["says"] = json!(w);
            ask["moveWords"] = json!(w);
            ask["again"] = json!(true);
            a.rg.said = format!("Rigging {} as you said, then making its move.", s(&it, "title"));
            return post(a, format!("/made/{}/rig", s(&it, "id")), ask);
        }
        RMsg::Send(target) => return send(a, target),
        RMsg::Sent(r) => a.rg.said = match r { Ok(x) | Err(x) => x },
        RMsg::Drop(p) => return import(a, p.to_string_lossy().to_string()),
        RMsg::Import(p) => {
            if let Some(p) = p {
                return import(a, p);
            }
        }
        RMsg::SpeedEdit(v) => a.rg.speed_edit = Some(v),
        RMsg::SpeedGo => {
            if let Some(v) = a.rg.speed_edit.take() {
                // typed in mph (as it's shown), or in m/s: the moves keep metres a second
                if let Some(x) = speed_ms(&v) {
                    return update(a, RMsg::Anim("speed", json!((x * 100.0).round() / 100.0)));
                }
            }
        }
    }
    Task::none()
}

/// A .glb .fbx .obj from anywhere: made into a model of its own (Blender turns .fbx and .obj into .glb), then rigged.
fn import(a: &mut App, path: String) -> Task<Msg> {
    let low = path.to_lowercase();
    if ![".glb", ".fbx", ".obj"].iter().any(|x| low.ends_with(x)) {
        return Task::none();
    }
    a.rg.said = "Bringing it in…".into();
    let b = a.base.clone();
    Task::perform(
        forge::bg(move || -> Result<Value, String> {
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let name = std::path::Path::new(&path).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            let ext = low.rsplit('.').next().unwrap_or("glb").to_string();
            forge::post_json(&b, "/import", &json!({"title": name, "ext": ext, "data": hearth_oss::b64::encode(&bytes)}))
        }),
        |r| Msg::Rig(RMsg::Posted(r.unwrap_or_else(|| Err("it stopped".into())))),
    )
}

/// Send it to: Noclip Protocol (O3DE) as a rigged .fbx with every move, Godot (.glb with its moves, into
/// Gravesleep), Hearth 3D (a .blend), or Save as .glb / .fbx.
fn send(a: &mut App, target: &'static str) -> Task<Msg> {
    let id = a.rg.id.clone();
    if a.rg.rig.is_null() {
        a.rg.said = "Rig it first.".into();
        return Task::none();
    }
    let base = a.base.clone();
    let godot = a.pref("godotProject", "");
    let o3de = a.pref("o3deProject", "");
    let engine = a.pref("rigFor", "o3de");
    a.rg.said = "Getting it ready…".into();
    Task::perform(
        forge::bg(move || -> Result<String, String> {
            let d = forge::ensure_local(&base, &id)?;
            for f in ["rigged.glb", "animated.glb", "rig.json"] {
                if !d.join(f).is_file() {
                    if let Some(b) = forge::made_file(&base, &id, f) {
                        std::fs::write(d.join(f), b).map_err(|e| e.to_string())?;
                    }
                }
            }
            let ex = d.join("exports");
            let run = |fmt: &str, out: &std::path::Path, engine: &str| -> Result<(), String> {
                let o = run::blocking(&forge::helper_argv(&["export-rigged", &d.to_string_lossy(), fmt, &out.to_string_lossy(), "--from", "animated.glb", "--engine", engine]));
                if o.ok { Ok(()) } else { Err(o.json().and_then(|j| j.get("error").and_then(Value::as_str).map(str::to_string)).unwrap_or_else(|| o.why())) }
            };
            match target {
                "o3de" => {
                    let out = ex.join(format!("{id}-rigged.fbx"));
                    run("fbx", &out, "o3de")?;
                    match if o3de.is_empty() { forge::find_project("project.json", "noclip") } else { Some(std::path::PathBuf::from(&o3de)) } {
                        Some(p) => Ok(format!("In {}: {} (O3DE's Asset Processor picks it up, its moves with it).", forge::called(&p), forge::copy_into(&out, &p.join("Assets/Forge"), &format!("{id}-rigged.fbx"))?.display())),
                        None => Ok(format!("Saved {} (no O3DE project of yours was found: choose its folder in Settings).", out.display())),
                    }
                }
                "godot" => {
                    let out = ex.join(format!("{id}-rigged.glb"));
                    run("glb", &out, "godot")?;
                    match if godot.is_empty() { forge::find_project("project.godot", "gravesleep") } else { Some(std::path::PathBuf::from(&godot)) } {
                        Some(p) => Ok(format!("In {}: {} (Godot imports it with its moves).", forge::called(&p), forge::copy_into(&out, &p.join("assets/forge"), &format!("{id}-rigged.glb"))?.display())),
                        None => Ok(format!("Saved {} (no Godot project of yours was found: choose its folder in Settings).", out.display())),
                    }
                }
                "hearth3d" => {
                    let out = ex.join(format!("{id}-rigged.blend"));
                    run("blend", &out, &engine)?;
                    run::detached(&["hearth-3d", &out.to_string_lossy()]);
                    Ok(format!("Opened in Hearth 3D ({}).", out.display()))
                }
                "fbx" => {
                    let out = ex.join(format!("{id}-rigged.fbx"));
                    run("fbx", &out, &engine)?;
                    Ok(format!("Saved: {}", out.display()))
                }
                _ => {
                    let out = ex.join(format!("{id}-rigged.glb"));
                    run("glb", &out, &engine)?;
                    Ok(format!("Saved: {}", out.display()))
                }
            }
        }),
        |r| Msg::Rig(RMsg::Sent(r.unwrap_or_else(|| Err("it stopped".into())))),
    )
}

// ------------------------------------------------------------------ drawing: shared

fn segm<'a>(p: &Pal, items: Vec<(String, bool, Msg)>) -> E<'a> {
    crate::k::seg(p, items.into_iter().map(|(l, on, m)| (l, on, Some(m))).collect())
}
fn segp<'a>(a: &App, k: &'static str, d: &str, items: &[(&'static str, String)]) -> E<'a> {
    let cur = a.pref(k, d);
    segm(&a.p, items.iter().map(|(v, l)| (l.clone(), cur == *v, Msg::Rig(RMsg::Pick(k, json!(v))))).collect())
}
/// A "Send it to" row: "Name · what it makes" as the boards write it (the name bold, what it makes after it).
fn target<'a>(p: &Pal, label: String, m: Msg) -> E<'a> {
    let (name, what) = label.split_once(" · ").map(|(x, y)| (x.to_string(), y.to_string())).unwrap_or((label.clone(), String::new()));
    crate::k::target(p, &name, &what, m)
}
fn card<'a>(p: &Pal, inner: impl Into<E<'a>>) -> E<'a> {
    crate::glass::inner_card(p, inner)
}
/// A card in the left panel (What it is): a faint glass well.
fn well<'a>(p: &Pal, inner: impl Into<E<'a>>) -> E<'a> {
    container(inner).padding(14.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(p, p.text, Pal::a(p.text, 0.05), p.r(12.0), Some((Pal::a(p.text, 0.12), 1.0)))).into()
}
fn cap<'a>(p: &Pal, s: &str) -> E<'a> {
    container(tb(s.to_uppercase(), 11.0, p.muted)).padding(Padding { top: 0.0, right: 0.0, bottom: 6.0, left: 0.0 }).into()
}
fn link<'a>(p: &Pal, s: &str, m: Msg) -> E<'a> {
    crate::k::link(p, s.to_string(), 12.0, m)
}
fn ago(at: i64) -> String {
    let d = (hearth_oss::now() as i64 - at).max(0);
    match d {
        0..=59 => "made just now".into(),
        60..=3599 => format!("made {} min ago", d / 60),
        3600..=86399 => format!("made {} h ago", d / 3600),
        _ => format!("made {} days ago", d / 86400),
    }
}
pub fn number_word(n: u64) -> String {
    ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve"].get(n as usize).map(|x| x.to_string()).unwrap_or_else(|| n.to_string())
}
/// What it has, in words (Your rigged models: "Ten legs", "Two legs · two arms", "No legs", "Six arms, no legs").
pub fn has_words(b: &Value) -> String {
    let (l, ar, wi) = (n(b, "legs"), n(b, "arms"), n(b, "wings"));
    let pl = |k: u64, w: &str| format!("{} {w}{}", number_word(k).to_lowercase(), if k == 1 { "" } else { "s" });
    let mut parts: Vec<String> = Vec::new();
    if l == 0 && ar > 0 && wi == 0 {
        let s0 = pl(ar, "arm");
        return format!("{}{}, no legs", s0[..1].to_uppercase(), &s0[1..]);
    }
    parts.push(pl(l, "leg"));
    if ar > 0 {
        parts.push(pl(ar, "arm"));
    }
    if wi > 0 {
        parts.push(pl(wi, "wing"));
    }
    let s0 = parts.join(" · ");
    format!("{}{}", s0[..1].to_uppercase(), &s0[1..])
}
/// How it moves (Moves as: Steps · motion capture, Trot, Tripod, Wave, Slither, Hop · flap · glide, Reaches and pulls).
pub fn moves_as(b: &Value) -> String {
    let l = n(b, "legs");
    if b.get("upright").and_then(Value::as_bool) == Some(true) && l == 2 {
        return "Steps · motion capture".into();
    }
    if n(b, "wings") > 0 {
        return "Hop · flap · glide".into();
    }
    if l == 0 && n(b, "arms") > 0 {
        return "Reaches and pulls".into();
    }
    if l == 0 {
        return "Slither (waves down the spine)".into();
    }
    match s(b, "gait").as_str() {
        "steps" => "Steps".into(),
        "trot" => "Trot".into(),
        "tripod" => "Tripod".into(),
        "ripple" => "Ripple".into(),
        _ => "Wave".into(),
    }
}

/// How far Rig and Animate turn the model from the Make page's view: side on, its legs apart.
const SIDE: f32 = 0.9;

fn viewport<'a>(a: &'a App, page: &str, view: &str) -> E<'a> {
    let id = a.rg.id.clone();
    let mesh = a.mesh.as_ref().filter(|m| m.0 == id).map(|m| &m.1);
    // seen from the side here (the boards), from the same camera the Make page turns: the turn is handed back without it
    let cam = Cam { yaw: a.cam.yaw + SIDE, ..a.cam };
    canvas_w(view3d::Viewport { rig: overlay(a, page, view), on_rig: Some(|e| Msg::Rig(RMsg::Ev(e))), mesh, cam, look: Look::Real, light: 0, floor: true, cache: &a.cache, on_cam: |c| Msg::Cam(Cam { yaw: c.yaw - SIDE, ..c }) })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

pub fn tabs<'a>(a: &App) -> E<'a> {
    let on = |k: &str| match a.page {
        "rig" | "rigged" => k == "rig",
        "animate" => k == "animate",
        "make" => k == "make",
        // the generators have their own tabs under the title bar
        "characters" | "clothing" | "weapons" | "monsters" => false,
        _ => k == "models",
    };
    crate::k::seg(&a.p, vec![("Make".into(), on("make"), Some(Msg::Page("make"))), ("Rig".into(), on("rig"), Some(Msg::Page("rig"))), ("Animate".into(), on("animate"), Some(Msg::Page("animate"))), ("Models".into(), on("models"), Some(Msg::Page("models")))])
}

fn model_picker<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    let cur = a.item(&a.rg.id).cloned();
    let label = cur.as_ref().map(|c| format!("{} · {}", s(c, "title"), ago(c.get("at").and_then(Value::as_i64).unwrap_or(0)))).unwrap_or_else(|| "Make a model first".into());
    let mut c = column![
        cap(&p, "Model"),
        crate::k::click(container(row![t(label, 13.0, p.text).width(Length::Fill), t("▾", 12.0, p.text)].align_y(iced::Center)).padding(Padding { top: 7.0, right: 10.0, bottom: 7.0, left: 10.0 }).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.bg, p.r(8.0), Some((p.line, 1.0)))), Msg::Menu("rigmodel"), p.r(8.0)),
    ];
    if a.menu == Some("rigmodel") {
        let items: Vec<(String, bool, Msg)> = a.made.iter().filter(|m| m.pointer("/done/ok").and_then(Value::as_bool) == Some(true)).take(14).map(|m| (s(m, "title"), s(m, "id") == a.rg.id, Msg::Open(s(m, "id")))).collect();
        c = c.push(crate::k::menu(&p, items, 0.0));
    }
    c = c.push(container(crate::k::click(t("Or drop a .glb .fbx .obj from anywhere", 12.0, p.muted), Msg::Rig(RMsg::Import(None)), 4.0)).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }));
    c.into()
}

// ------------------------------------------------------------------ board 1: Rig it

fn rig_side<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    hearth_ui::keynav::group("forge-left");
    let rj = &a.rg.rig;
    // WHAT IT IS (FORGE LOOKED FOR ITSELF)
    let what: E<'a> = if rj.is_null() {
        well(&p, t("Rig it and Forge looks at the skeleton it gets: its legs, arms, wings, tail and head, and picks how it moves.", 12.0, p.muted))
    } else {
        let says_now = rj.pointer("/options/says").and_then(Value::as_str).unwrap_or("").to_string();
        let tell: E<'a> = match &a.rg.says {
            Some(v) => row![w::input(&p, "it has 12 legs and a tail", v, 12.0, |x| Msg::Rig(RMsg::Says(x))).on_submit(Msg::Rig(RMsg::SaysGo)), crate::k::chip(&p, "Tell it", true, Sz::Sm, Some(Msg::Rig(RMsg::SaysGo)))].spacing(6.0).align_y(iced::Center).into(),
            None => row![t("Not right? ", 12.0, p.muted), link(&p, &if says_now.is_empty() { "Tell it: \"it has 12 legs and a tail\"".to_string() } else { format!("You told it: \"{says_now}\"") }, Msg::Rig(RMsg::Says(says_now.clone())))].into(),
        };
        well(&p, column![tb(s(rj, "says"), 12.0, p.text), t(s(rj, "detail"), 12.0, p.muted), tell].spacing(4.0))
    };
    let installed = |id: &str| a.installed(id);
    let mut rigwith = column![
        cap(&p, "Rig with"),
        segp(a, "rigWith", "unirig", &[("unirig", "UniRig".into()), ("puppeteer", "Puppeteer".into()), ("both", "Both, keep the better".into())]),
        container(t("UniRig · any shape · 8 GB · MIT · Puppeteer · Apache 2.0", 12.0, p.muted)).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }),
    ];
    let want = a.pref("rigWith", "unirig");
    for (id, name) in [("unirig", "UniRig"), ("puppeteer", "Puppeteer")] {
        if (want == id || want == "both") && !installed(id) {
            let getting = a.mstate(id).pointer("/getting/busy").and_then(Value::as_bool).unwrap_or(false);
            let step = a.mstate(id).pointer("/getting/step").and_then(Value::as_str).unwrap_or("").to_string();
            rigwith = rigwith.push(container(if getting { Element::from(t(format!("Getting {name}: {step}"), 12.0, p.muted)) } else { crate::k::chip(&p, format!("Get {name} (its own files, checked)"), false, Sz::Sm, Some(Msg::Get(id.into()))) }).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }));
        }
    }
    let bf = rj.pointer("/bonesFor").cloned().unwrap_or(Value::Null);
    let cnt = |k: &str, l: &str| if bf.get(k).is_some() { format!("{l} · {}", n(&bf, k)) } else { l.to_string() };
    let bends = column![
        cap(&p, "How it bends"),
        w::kv(&p, "Bones", segp(a, "rigBones", "usual", &[("fewer", cnt("fewer", "Fewer")), ("usual", cnt("usual", "Usual")), ("more", cnt("more", "More"))])),
        w::kv(&p, "Skin", segp(a, "rigSkin", "natural", &[("stiff", "Stiff".into()), ("natural", "Natural".into()), ("soft", "Soft".into())])),
        w::kv(&p, "Left and right", segp(a, "rigMirror", "mirror", &[("mirror", "Mirror".into()), ("each", "Each its own".into())])),
        w::kv(&p, "For", segp(a, "rigFor", "o3de", &[("o3de", if a.pr.noclip { "O3DE · Noclip" } else { "O3DE" }.into()), ("godot", "Godot".into()), ("unity", "Unity".into()), ("any", "Any".into())])),
    ]
    .spacing(2.0);
    let running = a.status.pointer("/running/id").and_then(Value::as_str) == Some(&format!("{}@rig", a.rg.id));
    let waiting = a.status.get("queue").and_then(Value::as_array).map(|q| q.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(&format!("{}@rig", a.rg.id)))).unwrap_or(false);
    let under = if running {
        format!("{} · {} %", a.status.pointer("/running/stage").and_then(Value::as_str).unwrap_or(""), a.status.pointer("/running/progress").and_then(Value::as_f64).unwrap_or(0.0).round())
    } else if waiting {
        "Waiting its turn on the Nvidia PC".into()
    } else {
        "About 40 s on the Nvidia PC · nothing leaves your network".into()
    };
    let mut go = column![crate::k::wide(&p, "✦ Rig it", (a.up == Some(true) && !running && !waiting).then_some(Msg::Rig(RMsg::RigIt))), container(t(under, 12.0, p.muted)).width(Length::Fill).align_x(iced::alignment::Horizontal::Center).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 })];
    if !a.rg.said.is_empty() && a.page == "rig" {
        go = go.push(container(t(a.rg.said.clone(), 12.0, p.text)).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }));
    }
    if let Some(e) = a.rg.done.get("error").and_then(Value::as_str).filter(|_| a.rg.done.get("ok") == Some(&json!(false))) {
        go = go.push(container(t(format!("Rig it stopped: {e}"), 12.0, p.text)).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }));
    }
    let then = column![cap(&p, "Then"), target(&p, "Animate it · walk, run, idle, turn".into(), Msg::Page("animate"))];
    let body = column![w::h2(&p, "Rig a model"), ui::gap(1.0, 10.0), model_picker(a), ui::gap(1.0, 12.0), cap(&p, "What it is (Forge looked for itself)"), what, ui::gap(1.0, 12.0), rigwith, ui::gap(1.0, 12.0), bends];
    crate::glass::side(a, "forge-left", 370.0, body.into(), Some(column![go, ui::gap(1.0, 10.0), then].into()))
}

fn rig_middle<'a>(a: &'a App) -> (Option<E<'a>>, E<'a>) {
    let p = a.p;
    hearth_ui::keynav::group("forge-middle");
    crate::glass::part(a, 1);
    let view = a.pref("rigView", "both");
    let views = [("model", "Model"), ("both", "Model + bones"), ("bones", "Bones"), ("weights", "Skin weights")];
    let tools: Element<'_, Msg> = crate::glass::tools(
        a,
        Element::from(crate::k::seg(&p, views.iter().map(|(k, l)| (l.to_string(), view == *k, Some(Msg::Rig(RMsg::View(k))))).collect())),
        vec![
            Element::from(crate::k::chip(&p, "↻ Turn it", a.turning, Sz::Sm, Some(Msg::Turn))),
            Element::from(crate::k::chip(&p, "Try a pose", a.rg.pose, Sz::Sm, Some(Msg::Rig(RMsg::Pose)))),
            Element::from(crate::k::chip(&p, "Add a bone", a.rg.tool == Tool::Add, Sz::Sm, Some(Msg::Rig(RMsg::Tool(Tool::Add))))),
            Element::from(crate::k::chip(&p, "Move a joint", a.rg.tool == Tool::Move, Sz::Sm, Some(Msg::Rig(RMsg::Tool(Tool::Move))))),
            Element::from(crate::k::chip(&p, "Paint weights", a.rg.tool == Tool::Paint, Sz::Sm, Some(Msg::Rig(RMsg::Tool(Tool::Paint))))),
            Element::from(crate::k::chip(&p, "Undo", false, Sz::Sm, (!a.rg.rig.is_null()).then_some(Msg::Rig(RMsg::Undo)))),
        ],
    );
    let rj = &a.rg.rig;
    let hint = match a.rg.tool {
        Tool::Move => "Drag a joint to its place · Undo puts it back",
        Tool::Add => "Click where the new bone ends: it grows from the picked joint",
        Tool::Paint => "Click the model to add the picked joint's pull there",
        Tool::None => "Drag to turn it · click a joint to move it · Try a pose bends it to check the skin",
    };
    let mut top = Row::new().push(crate::glass::note(a, hint)).push(Space::new().width(Length::Fill));
    if !rj.is_null() {
        let title = a.item(&a.rg.id).map(|i| s(i, "title")).unwrap_or_default();
        let lines = vec![
            s(rj, "bonesWords"),
            format!("Every point weighted · up to {} bones each", n(rj, "weightedUpTo").max(4)),
            format!("Feet: {} found, {}", n(rj, "feetFound"), if n(rj, "feetOnFloor") == n(rj, "feetFound") { "on the floor".to_string() } else { format!("{} on the floor", n(rj, "feetOnFloor")) }),
            format!("Rigged in {} s · {}", n(rj, "secs"), s(rj, "rigger")),
        ];
        top = top.push(crate::glass::card(a, column![tb(format!("{title} · rigged"), 12.0, p.text), ui::gap(1.0, 6.0), t(lines.join("\n"), 12.0, p.muted).line_height(1.6)], 250.0));
    }
    let dot = |c: Color, l: &str| -> E<'a> { row![container(Space::new()).width(Length::Fixed(8.0)).height(Length::Fixed(8.0)).style(ui::boxed(c, 4.0, None)), t(l.to_string(), 12.0, p.muted)].spacing(5.0).align_y(iced::Center).into() };
    let bottom = row![
        if rj.is_null() { w::tag(&p, "Not rigged yet", Tg::Dk) } else { w::tag(&p, format!("Rigged · {} bones", n(rj, "bones")), Tg::Ok) },
        ui::gap(10.0, 1.0),
        dot(Color::from_rgb8(0xff, 0x8a, 0x3d), "root"),
        ui::gap(10.0, 1.0),
        dot(Color::from_rgb8(0x4a, 0xe0, 0xb0), "feet on the floor"),
        ui::gap(10.0, 1.0),
        row![t("—", 12.0, Color::from_rgb8(0x6c, 0xc4, 0xf0)), t("bones", 12.0, p.muted)].spacing(4.0),
        Space::new().width(Length::Fill),
        t("Bend test", 12.0, p.muted),
        ui::gap(8.0, 1.0),
        crate::k::sw(&p, a.rg.bend, Some(Msg::Rig(RMsg::Bend))),
    ]
    .align_y(iced::Center);
    let stage = viewport(a, "rig", &view);
    let over = crate::glass::over(a, top.into(), bottom.into());
    crate::glass::part(a, 2);
    // LEGS · PICK ONE TO CHECK ITS SKIN
    let legs = a.rg.legs();
    let mut grid = Column::new().spacing(8.0);
    let per = legs.len().div_ceil(2).max(1);
    for chunk in legs.chunks(per) {
        let mut r = Row::new().spacing(8.0);
        for l in chunk {
            let i = legs.iter().position(|x| std::ptr::eq(*x, *l)).unwrap_or(0);
            let on = i == a.rg.leg;
            r = r.push(
                crate::k::click(container(t(s(l, "name"), 12.0, if on { p.accent } else { p.text })).padding(Padding { top: 6.0, right: 12.0, bottom: 6.0, left: 12.0 }).style(hearth_oss_kit_a::glass_box(&p, p.text, if on { Pal::mix(p.bg, p.accent, 0.12) } else { Pal::a(p.text, 0.05) }, p.r(8.0), Some((if on { p.accent } else { Pal::a(p.text, 0.14) }, 1.0)))), Msg::Rig(RMsg::Leg(i)), p.r(8.0)),
            );
        }
        grid = grid.push(r);
    }
    if legs.is_empty() {
        grid = grid.push(t(if rj.is_null() { "Its legs show here once it's rigged." } else { "It has no legs: pick a joint on it to check its skin." }, 12.0, p.muted));
    }
    let legs_card = container(card(&p, column![cap(&p, "Legs · pick one to check its skin"), grid])).width(Length::FillPortion(11));
    let sj_name = a.rg.shown_joint().and_then(|j| arr(rj, "joints").get(j).map(|x| (s(x, "limb"), s(x, "part"), s(x, "name")))).map(|(limb, part, nm)| if limb.is_empty() { nm } else { format!("{limb}'s {part}") }).unwrap_or_else(|| "the picked joint".into());
    let rampbar = canvas_w(Ramp).width(Length::Fill).height(Length::Fixed(10.0));
    let weights = container(card(&p, column![
        cap(&p, &format!("Skin weights · {sj_name}")),
        rampbar,
        row![t("none", 12.0, p.muted), Space::new().width(Length::Fill), t("all of it", 12.0, p.muted)],
        ui::gap(1.0, 6.0),
        row![t("A bad bend? ", 12.0, p.muted), link(&p, "Paint weights", Msg::Rig(RMsg::Tool(Tool::Paint))), t(" or ", 12.0, p.muted), link(&p, "Smooth this leg", Msg::Rig(RMsg::Smooth))].wrap(),
    ]))
    .width(Length::FillPortion(9));
    let below: E<'a> = row![legs_card, weights].spacing(10.0).height(Length::Fixed(140.0)).into();
    let (bg, mid) = crate::glass::split_stage(stage);
    (bg, crate::glass::middle(a, tools.into(), over, Some(below), mid))
}

struct Ramp;
impl<M> canvas::Program<M> for Ramp {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let n = 60;
        for i in 0..n {
            let c = ramp(i as f32 / (n - 1) as f32);
            f.fill(&Path::rectangle(Point::new(b.width * i as f32 / n as f32, 0.0), Size::new(b.width / n as f32 + 1.0, b.height)), Color::from_rgb8(c[0], c[1], c[2]));
        }
        vec![f.into_geometry()]
    }
}

/// The skeleton tree as the board writes it: root, spine 1 … N, the head's joints, each side's legs and their parts,
/// the picked bone, the other side mirrored.
fn tree_lines(rj: &Value, picked: Option<usize>) -> Vec<(usize, String, bool)> {
    let js = arr(rj, "joints");
    let mut out: Vec<(usize, String, bool)> = Vec::new();
    if js.is_empty() {
        return out;
    }
    out.push((0, "root".into(), false));
    let spine = js.iter().filter(|j| s(j, "kind") == "spine").count();
    if spine > 0 {
        out.push((1, if spine > 1 { format!("spine 1 … {spine}") } else { "spine".into() }, false));
    }
    let head: Vec<String> = js.iter().filter(|j| matches!(s(j, "kind").as_str(), "neck" | "head" | "jaw" | "headtop")).map(|j| s(j, "part")).collect();
    let mut hd: Vec<String> = Vec::new();
    for h in head {
        let h = if h.starts_with("neck") { "neck".to_string() } else { h };
        if !hd.contains(&h) {
            hd.push(h);
        }
    }
    if !hd.is_empty() {
        out.push((2, hd.join(" · "), false));
    }
    let mirrored = rj.pointer("/options/mirror").and_then(Value::as_str).unwrap_or("mirror") == "mirror";
    for kind in ["leg", "arm", "wing", "tail"] {
        let of: Vec<&&Value> = js.iter().filter(|j| s(j, "kind") == kind).collect();
        if of.is_empty() {
            continue;
        }
        if kind == "tail" {
            out.push((2, format!("tail 1 … {}", of.len()), false));
            continue;
        }
        for side in ["Left", "Right", ""] {
            let mut limbs: Vec<String> = of.iter().map(|j| s(j, "limb")).filter(|l| if side.is_empty() { !l.starts_with("Left") && !l.starts_with("Right") } else { l.starts_with(side) }).collect();
            limbs.dedup();
            if limbs.is_empty() {
                continue;
            }
            let mut parts: Vec<String> = Vec::new();
            for j in of.iter().filter(|j| s(j, "limb") == limbs[0]) {
                parts.push(s(j, "part"));
            }
            let nums: Vec<String> = limbs.iter().filter_map(|l| l.split(' ').nth(1).map(str::to_string)).collect();
            let range = if nums.len() > 1 { format!("{}–{}", nums[0], nums[nums.len() - 1]) } else { nums.first().cloned().unwrap_or_default() };
            let label = if side.is_empty() { format!("{kind}s {range}") } else { format!("{kind}s {} {range}", side.to_lowercase()) };
            let rest = if side == "Right" && mirrored { "mirrored".to_string() } else { parts.join(", ") };
            out.push((2, format!("{label} · {rest}"), false));
            if let Some(pj) = picked.and_then(|k| js.get(k)) {
                if s(pj, "kind") == kind && s(pj, "limb").starts_with(side) && !side.is_empty() {
                    out.push((3, format!("{} · {} (picked)", s(pj, "limb").to_lowercase(), s(pj, "part")), true));
                }
            }
        }
    }
    out
}

fn rig_right<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    hearth_ui::keynav::group("forge-right");
    let rj = &a.rg.rig;
    let mut tree = Column::new().spacing(2.0);
    let lines = tree_lines(rj, a.rg.shown_joint());
    if lines.is_empty() {
        tree = tree.push(t("Its skeleton shows here once it's rigged.", 12.0, p.muted));
    }
    for (depth, l, on) in lines {
        let ring = if depth == 0 { p.accent } else { w::blue() };
        let line = row![ui::gap(depth as f32 * 14.0, 1.0), container(Space::new()).width(Length::Fixed(9.0)).height(Length::Fixed(9.0)).style(ui::boxed(Color::TRANSPARENT, 5.0, Some((ring, 1.5)))), t(l, 13.0, p.text)].spacing(8.0).align_y(iced::Center);
        tree = tree.push(container(line).padding(Padding { top: 4.0, right: 6.0, bottom: 4.0, left: 6.0 }).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, if on { Pal::mix(p.bg, p.accent, 0.14) } else { Color::TRANSPARENT }, p.r(6.0), None)));
    }
    let names = column![cap(&p, "Names"), w::kv(&p, "Bone names", segp(a, "rigNames", "plain", &[("plain", "Plain".into()), ("mixamo", "Mixamo".into()), ("unreal", "Unreal".into())]))];
    let send = column![
        cap(&p, "Send it to"),
        target(&p, if a.pr.noclip { "Noclip Protocol (O3DE) · .fbx rigged" } else { "O3DE · .fbx rigged" }.into(), Msg::Rig(RMsg::Send("o3de"))),
        target(&p, if a.pr.gravesleep { "Godot · .glb rigged · Gravesleep" } else { "Godot · .glb rigged" }.into(), Msg::Rig(RMsg::Send("godot"))),
        target(&p, "Hearth 3D · open and keep working".into(), Msg::Rig(RMsg::Send("hearth3d"))),
        target(&p, "Save as… .glb .fbx".into(), Msg::Menu("rigsave")),
    ]
    .spacing(8.0);
    let mut send = send;
    if a.menu == Some("rigsave") {
        send = send.push(crate::k::menu(&p, vec![(".glb (with its moves)".into(), false, Msg::Rig(RMsg::Send("glb"))), (".fbx (with its moves)".into(), false, Msg::Rig(RMsg::Send("fbx")))], 0.0));
    }
    if !a.rg.said.is_empty() && a.rg.said.contains(": /") {
        send = send.push(t(a.rg.said.clone(), 12.0, p.text));
    }
    // Rigged lately: the boards' tiles (each one's picture and name; its legs and bones are on Your rigged models)
    let mut lately = Column::new().spacing(8.0).push(cap(&p, "Rigged lately"));
    let mut any = false;
    let rigged: Vec<&Value> = a.made.iter().filter(|m| arr(m, "files").iter().any(|f| f.as_str() == Some("rig.json")) && s(m, "id") != a.rg.id).take(4).collect();
    for pair in rigged.chunks(2) {
        let mut r = Row::new().spacing(8.0);
        for it in pair {
            any = true;
            r = r.push(container(crate::lately_tile(a, it)).width(Length::FillPortion(1)));
        }
        if pair.len() == 1 {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        lately = lately.push(r);
    }
    if !any {
        lately = lately.push(t("Nothing rigged yet.", 12.0, p.muted));
    }
    lately = lately.push(container(link(&p, "Your rigged models ›", Msg::Page("rigged"))).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }));
    let body = column![w::h2(&p, "Skeleton"), ui::gap(1.0, 8.0), tree, ui::gap(1.0, 14.0), names, ui::gap(1.0, 14.0), send, ui::gap(1.0, 14.0), lately];
    crate::glass::side(a, "forge-right", 330.0, body.into(), None)
}

// ------------------------------------------------------------------ board 2: Animate it

fn anim_side<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    hearth_ui::keynav::group("forge-left");
    let rj = &a.rg.rig;
    let title = a.item(&a.rg.id).map(|i| s(i, "title")).unwrap_or_else(|| "No model yet".into());
    let b = rj.get("body").cloned().unwrap_or(Value::Null);
    let sub = if rj.is_null() { "Rig it first (Rig)".to_string() } else { format!("{} · {} bones · rigged with {}", if n(&b, "legs") == 0 { "no legs".to_string() } else { format!("{} legs", n(&b, "legs")) }, n(rj, "bones"), s(rj, "rigger")) };
    let mut list = Column::new().spacing(8.0);
    let mut made_i = 0usize;
    let all = arr(&a.rg.moves, "moves");
    let has_right = all.iter().any(|m| s(m, "name") == "Turn right" && s(m, "state") == "made");
    let legs_any = n(&b, "legs") > 0;
    let creepy = a.rg.moves.pointer("/opts/feel").and_then(Value::as_str) == Some("creepy");
    for m in all.iter().copied() {
        let st = s(m, "state");
        let nm0 = s(m, "name");
        if nm0 == "Turn right" && st == "made" && all.iter().any(|x| s(x, "name") == "Turn left" && s(x, "state") == "made") {
            made_i += 1;
            continue;
        }
        let shown = match nm0.as_str() {
            "Turn left" if has_right => "Turn left · Turn right".to_string(),
            "Idle" if legs_any && creepy => "Idle · breathing, legs twitch".to_string(),
            "Idle" => "Idle · breathing".to_string(),
            _ => nm0.clone(),
        };
        let kind = s(m, "kind");
        let right = match st.as_str() {
            "made" => {
                let secs = m.get("seconds").and_then(Value::as_f64).unwrap_or(0.0);
                let loop_ = m.get("loop").and_then(Value::as_bool).unwrap_or(true);
                let from = match kind.as_str() { "words" => "from words · ", "video" => "from a video · ", "mocap" => "motion capture · ", _ => "" };
                if s(m, "name").starts_with("Turn") { format!("{from}made") } else { format!("{from}{secs:.1} s{} · made", if loop_ { " loop" } else { "" }) }
            }
            "making" => format!("{} · making {}%", if kind == "video" { "from a video" } else { "from words" }, n(m, "pct")),
            "failed" => format!("couldn't: {}", ui::fit(&s(m, "why"), 40)),
            _ => format!("{} · waiting", if kind == "video" { "from a video" } else { "from words" }),
        };
        let on = st == "made" && made_i == a.rg.mv;
        let msg = (st == "made").then_some(Msg::Rig(RMsg::PlayMove(made_i)));
        if st == "made" {
            made_i += 1;
        }
        let r = container(row![t("▶", 12.0, p.text), t(shown, 13.0, p.text), Space::new().width(Length::Fill), t(right, 12.0, p.muted)].spacing(10.0).align_y(iced::Center))
            .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 })
            .center_y(Length::Fixed(34.0))
            .width(Length::Fill)
            .style(hearth_oss_kit_a::glass_box(&p, p.text, if on { Pal::mix(p.bg, p.accent, 0.06) } else { p.bg }, p.r(8.0), Some((if on { p.accent } else { p.line }, 1.0))));
        list = list.push(match msg { Some(m) => crate::k::click(r, m, p.r(8.0)), None => r.into() });
    }
    if arr(&a.rg.moves, "moves").is_empty() {
        list = list.push(t(if rj.is_null() { "Rig it first: its moves are made for the body it has." } else { "Its moves are being made…" }, 12.0, p.muted));
    }
    let adds = row![crate::k::chip(&p, "+ Walk-type move", false, Sz::Sm, Some(Msg::Menu("addmove"))), crate::k::chip(&p, "+ From words", false, Sz::Sm, Some(Msg::Rig(RMsg::Words(a.rg.words.clone())))), crate::k::chip(&p, "+ From a video", false, Sz::Sm, Some(Msg::Rig(RMsg::Video)))].spacing(8.0);
    let head = if rj.is_null() { title.clone() } else { format!("{title} · rigged") };
    let mut col = column![w::h2(&p, "Animate it"), t(head, 12.0, p.muted), t(sub, 11.0, p.muted), ui::gap(1.0, 12.0), cap(&p, "Its moves"), list, ui::gap(1.0, 8.0), adds.wrap()];
    if a.menu == Some("addmove") {
        let mut names: Vec<&str> = vec!["Idle", "Walk", "Run", "Turn left", "Turn right", "Scuttle", "Crawl", "Hop", "Lunge", "Rear up", "Coil", "Reach", "Pull itself"];
        if n(&b, "legs") == 0 {
            names = vec!["Idle", "Slither", "Turn left", "Turn right", "Coil", "Strike", "Reach", "Pull itself"];
        }
        if n(&b, "wings") > 0 {
            names.extend(["Fly", "Glide", "Hop"]);
        }
        if b.get("upright").and_then(Value::as_bool) == Some(true) && n(&b, "legs") == 2 {
            names.extend(["Crouch", "Aim", "Die"]);
        }
        let have: Vec<String> = arr(&a.rg.moves, "moves").iter().map(|m| s(m, "name")).collect();
        col = col.push(crate::k::menu(&p, names.into_iter().filter(|x| !have.iter().any(|h| h == x)).map(|x| (x.to_string(), false, Msg::Rig(RMsg::AddMove(x.to_string())))).collect(), 0.0));
    }
    let words = column![
        cap(&p, "Make a move from words (Puppeteer + Wan 2.2)"),
        crate::k::input(w::input(&p, "Rears up on its back six legs, front legs clawing the air, then drops and skitters off", &a.rg.words, 12.0, |x| Msg::Rig(RMsg::Words(x))).on_submit(Msg::Rig(RMsg::WordsGo)).padding(10.0), "forge-move-words"),
        container(t("Forge films your model doing it (Wan 2.2), then fits the rig to the film (Puppeteer). Or drop your own video.", 12.0, p.muted)).padding(Padding { top: 8.0, right: 0.0, bottom: 8.0, left: 0.0 }),
        crate::k::wide(&p, "✦ Make this move", (a.up == Some(true) && !rj.is_null()).then_some(Msg::Rig(RMsg::WordsGo))),
        container(t("About 6 min on the Nvidia PC · nothing leaves your network", 12.0, p.muted)).width(Length::Fill).align_x(iced::alignment::Horizontal::Center).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 }),
    ];
    col = col.push(ui::gap(1.0, 14.0)).push(words);
    for (id, name) in [("wan-2-2", "Wan 2.2"), ("puppeteer", "Puppeteer")] {
        if !a.installed(id) {
            col = col.push(container(crate::k::chip(&p, format!("Get {name} for moves from words"), false, Sz::Sm, Some(Msg::Get(id.into())))).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }));
        }
    }
    if !a.rg.said.is_empty() && a.page == "animate" {
        col = col.push(container(t(a.rg.said.clone(), 12.0, p.text)).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }));
    }
    crate::glass::side(a, "forge-left", 370.0, col.into(), None)
}

/// Which feet are down through one step (a bar per leg, green where it's down, the now line); drag a bar sideways
/// to change when that leg steps.
struct Feet {
    rows: Vec<(String, Vec<(f32, f32)>)>,
    now: f32,
    text: Color,
}
#[derive(Default)]
struct FeetSt {
    drag: Option<(usize, f32)>,
}
impl canvas::Program<Msg> for Feet {
    type State = FeetSt;
    fn update(&self, st: &mut FeetSt, e: &canvas::Event, b: Rectangle, c: mouse::Cursor) -> Option<canvas::Action<Msg>> {
        let rh = 18.0;
        let x0 = 80.0;
        match e {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pt = c.position_in(b)?;
                let i = (pt.y / rh) as usize;
                if i < self.rows.len() && pt.x > x0 {
                    st.drag = Some((i, pt.x));
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                None
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if st.drag.is_some() => Some(canvas::Action::request_redraw()),
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let (i, x) = st.drag.take()?;
                let pt = c.position_in(b).unwrap_or(Point::new(x, 0.0));
                let d = (pt.x - x) / (b.width - x0).max(1.0);
                if d.abs() < 0.01 {
                    return None;
                }
                Some(canvas::Action::publish(Msg::Rig(RMsg::Feet(i, d))))
            }
            _ => None,
        }
    }
    fn draw(&self, st: &FeetSt, r: &Renderer, _: &Theme, b: Rectangle, c: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let rh = 18.0;
        let x0 = 80.0;
        let wd = b.width - x0;
        let shift = st.drag.and_then(|(i, x)| c.position_in(b).map(|p| (i, (p.x - x) / wd.max(1.0))));
        for (i, (name, segs)) in self.rows.iter().enumerate() {
            let y = i as f32 * rh;
            f.fill_text(canvas::Text { content: name.clone(), position: Point::new(0.0, y + 2.0), color: self.text, size: 11.0.into(), ..Default::default() });
            f.fill(&Path::rectangle(Point::new(x0, y + 4.0), Size::new(wd, rh - 8.0)), Color::from_rgba8(0x28, 0x22, 0x20, 1.0));
            let dx = shift.filter(|s| s.0 == i).map(|s| s.1).unwrap_or(0.0);
            for (a0, a1) in segs {
                let mut parts = vec![];
                let (s0, s1) = (a0 + dx, a1 + dx);
                let (s0, s1) = (s0.rem_euclid(1.0), s0.rem_euclid(1.0) + (s1 - s0));
                if s1 > 1.0 {
                    parts.push((s0, 1.0));
                    parts.push((0.0, s1 - 1.0));
                } else {
                    parts.push((s0, s1));
                }
                for (u, v) in parts {
                    f.fill(&Path::rectangle(Point::new(x0 + u * wd, y + 4.0), Size::new((v - u) * wd, rh - 8.0)), Color::from_rgb8(0x3a, 0xb8, 0x7a));
                }
            }
        }
        let nx = x0 + self.now.rem_euclid(1.0) * wd;
        f.stroke(&Path::line(Point::new(nx, 0.0), Point::new(nx, self.rows.len() as f32 * rh)), Stroke::default().with_color(Color::from_rgb8(0xff, 0x8a, 0x3d)).with_width(1.5));
        vec![f.into_geometry()]
    }
}

/// The move's timeline: its keys and the now line; click to go to a moment.
struct Timeline {
    keys: Vec<f32>,
    now: f32,
}
impl canvas::Program<Msg> for Timeline {
    type State = ();
    fn update(&self, _: &mut (), e: &canvas::Event, b: Rectangle, c: mouse::Cursor) -> Option<canvas::Action<Msg>> {
        if let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = e {
            let pt = c.position_in(b)?;
            return Some(canvas::Action::publish(Msg::Rig(RMsg::Scrub((pt.x / b.width).clamp(0.0, 1.0)))).and_capture());
        }
        None
    }
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        f.fill(&Path::rectangle(Point::ORIGIN, b.size()), Color::from_rgb8(0x14, 0x11, 0x10));
        for k in &self.keys {
            let x = 18.0 + k * (b.width - 36.0);
            f.fill(&Path::rectangle(Point::new(x - 4.0, b.height / 2.0 - 7.0), Size::new(8.0, 14.0)), Color::from_rgb8(0x5a, 0xb8, 0xf0));
        }
        let nx = 18.0 + self.now.rem_euclid(1.0) * (b.width - 36.0);
        f.stroke(&Path::line(Point::new(nx, 2.0), Point::new(nx, b.height - 2.0)), Stroke::default().with_color(Color::from_rgb8(0xff, 0x8a, 0x3d)).with_width(2.0));
        vec![f.into_geometry()]
    }
}

fn anim_middle<'a>(a: &'a App) -> (Option<E<'a>>, E<'a>) {
    let p = a.p;
    hearth_ui::keynav::group("forge-middle");
    crate::glass::part(a, 1);
    let view = a.pref("animView", "both");
    let views = [("model", "Model"), ("both", "Model + bones"), ("bones", "Bones")];
    let opts = a.rg.moves.get("opts").cloned().unwrap_or(Value::Null);
    let floor = opts.get("floor").and_then(Value::as_str).unwrap_or("flat").to_string();
    let mut floor_c = Column::new().push(crate::k::chip(&p, format!("Floor: {floor} ▾"), false, Sz::Sm, Some(Msg::Menu("floor"))));
    if a.menu == Some("floor") {
        floor_c = floor_c.push(crate::k::menu(&p, ["flat", "stairs", "slope", "rough"].iter().map(|f| (f.to_string(), *f == floor, Msg::Rig(RMsg::Anim("floor", json!(f))))).collect(), 120.0));
    }
    let sp = if a.rg.speed == 0.0 { 1.0 } else { a.rg.speed };
    let tools: Element<'_, Msg> = crate::glass::tools(
        a,
        Element::from(crate::k::seg(&p, views.iter().map(|(k, l)| (l.to_string(), view == *k, Some(Msg::Rig(RMsg::View(k))))).collect())),
        vec![
            Element::from(crate::k::chip(&p, if a.rg.playing { "❚❚ Pause" } else { "▶ Play" }, a.rg.playing, Sz::Sm, Some(Msg::Rig(RMsg::Play)))),
            Element::from(crate::k::chip(&p, format!("Speed {}×", if sp == 0.5 { "½".to_string() } else { format!("{sp:.0}") }), false, Sz::Sm, Some(Msg::Rig(RMsg::Speed)))),
            Element::from(floor_c),
            Element::from(crate::k::chip(&p, "Follow it", a.rg.follow, Sz::Sm, Some(Msg::Rig(RMsg::Follow)))),
            Element::from(crate::k::chip(&p, "Onion skin", a.rg.onion, Sz::Sm, Some(Msg::Rig(RMsg::Onion)))),
        ],
    );
    let mv = a.rg.mv_cur().cloned().unwrap_or(Value::Null);
    let frames = arr(&mv, "q").len().max(1);
    let fps = mv.get("fps").and_then(Value::as_f64).unwrap_or(15.0) as f32;
    let secs = mv.get("seconds").and_then(Value::as_f64).unwrap_or(1.0) as f32;
    let step_now = ((a.rg.t * fps) as usize % frames) + 1;
    let name = s(&mv, "name");
    let hint = if mv.is_null() { "Its moves play here once it's rigged".to_string() } else if arr(&mv, "feet").iter().any(|f| f.as_array().map(|x| !x.is_empty()).unwrap_or(false)) { format!("{name} · step {step_now} of {frames} · feet stay planted (green) while the others swing") } else { format!("{name} · step {step_now} of {frames}") };
    let gait = s(&mv, "gait");
    let legs_n = a.rg.moves.get("legsCount").and_then(Value::as_u64).unwrap_or(0);
    let up = arr(&mv, "feet").first().and_then(|f| f.as_array()).map(|f| f.iter().filter(|x| x.as_u64() == Some(0)).count()).unwrap_or(0);
    let gait_line = if mv.is_null() { String::new() } else if legs_n == 0 { format!("{} · {}", if gait.is_empty() { "Slither".into() } else { gait[..1].to_uppercase() + &gait[1..] }, mph(mv.get("speed").and_then(Value::as_f64).unwrap_or(0.0))) } else { format!("{} gait · {} leg{} up at a time · {}", gait[..1.min(gait.len())].to_uppercase() + gait.get(1..).unwrap_or(""), up.max(1), if up.max(1) == 1 { "" } else { "s" }, mph(mv.get("speed").and_then(Value::as_f64).unwrap_or(0.0))) };
    let tag = name.split_whitespace().next().unwrap_or("Move").to_uppercase();
    let stick = opts.get("stick").and_then(Value::as_str).unwrap_or("on") != "off";
    let loop_s = if mv.is_null() { String::new() } else { format!("{secs:.1} s loop · ") };
    let bottom = row![w::tag(&p, tag, Tg::Ok), ui::gap(12.0, 1.0), t(format!("{loop_s}{gait_line}"), 12.0, p.text), Space::new().width(Length::Fill), t("Feet stick to the floor", 12.0, p.muted), ui::gap(8.0, 1.0), crate::k::sw(&p, stick, Some(Msg::Rig(RMsg::Anim("stick", json!(if stick { "off" } else { "on" })))))].align_y(iced::Center);
    let stage = viewport(a, "animate", &view);
    let over = crate::glass::over(a, row![crate::glass::note(a, hint), Space::new().width(Length::Fill)].into(), bottom.into());
    crate::glass::part(a, 2);
    // WHICH FEET ARE DOWN (GREEN) THROUGH ONE STEP
    let names: Vec<String> = arr(&a.rg.moves, "legs").iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let feet: Vec<Vec<u64>> = arr(&mv, "feet").iter().map(|f| f.as_array().map(|x| x.iter().filter_map(Value::as_u64).collect()).unwrap_or_default()).collect();
    let mut rows: Vec<(String, Vec<(f32, f32)>)> = Vec::new();
    for (li, nm) in names.iter().enumerate() {
        let mut segs = Vec::new();
        let mut start: Option<usize> = None;
        let fl = feet.len().max(1);
        for (k, f) in feet.iter().enumerate() {
            let d = f.get(li).copied().unwrap_or(1) == 1;
            if d && start.is_none() {
                start = Some(k);
            }
            if !d {
                if let Some(s0) = start.take() {
                    segs.push((s0 as f32 / fl as f32, k as f32 / fl as f32));
                }
            }
        }
        if let Some(s0) = start {
            segs.push((s0 as f32 / fl as f32, 1.0));
        }
        rows.push((nm.clone(), segs));
    }
    let now = if secs > 0.0 { a.rg.t / secs } else { 0.0 };
    let feet_h = (rows.len().max(1) as f32) * 18.0;
    let feet_card = card(&p, column![
        cap(&p, "Which feet are down (green) through one step"),
        if rows.is_empty() { Element::from(t("No legs: it moves along its spine.", 12.0, p.muted)) } else { canvas_w(Feet { rows, now, text: p.text }).width(Length::Fill).height(Length::Fixed(feet_h)).into() },
        t("drag a bar to change when that leg steps", 12.0, p.muted),
    ]
    .spacing(6.0));
    // its keys: where any foot goes down or comes up
    let mut keys: Vec<f32> = Vec::new();
    let fl = feet.len().max(1);
    for k in 1..feet.len() {
        if feet[k] != feet[k - 1] {
            let x = k as f32 / fl as f32;
            if keys.last().map(|l| x - l > 0.12).unwrap_or(true) {
                keys.push(x);
            }
        }
    }
    if keys.is_empty() {
        keys = vec![0.0, 0.25, 0.5, 0.75, 1.0];
    } else {
        keys.insert(0, 0.0);
        keys.push(1.0);
    }
    let tl = card(&p, column![
        cap(&p, &format!("Timeline · {}", if name.is_empty() { "—".to_string() } else { name.to_lowercase() })),
        container(canvas_w(Timeline { keys, now }).width(Length::Fill).height(Length::Fixed(32.0))).style(ui::boxed(Color::TRANSPARENT, p.r(6.0), Some((p.line, 1.0)))),
        row![t("0 s", 12.0, p.muted), Space::new().width(Length::Fill), t(format!("{secs:.1} s"), 12.0, p.muted)],
    ]
    .spacing(6.0));
    let below: E<'a> = row![container(feet_card).width(Length::FillPortion(1)), container(tl).width(Length::FillPortion(1))].spacing(10.0).height(Length::Fixed((feet_h + 80.0).max(140.0))).into();
    let (bg, mid) = crate::glass::split_stage(stage);
    (bg, crate::glass::middle(a, tools.into(), over, Some(below), mid))
}

/// A speed in miles an hour (the owner's US measurements; the moves keep metres a second).
pub fn mph(ms: f64) -> String {
    format!("{:.1} mph", ms * 2.236_936)
}

/// "3.1 mph" (or "1.4 m/s", or a bare number in mph) back to metres a second.
pub fn speed_ms(s: &str) -> Option<f64> {
    let low = s.trim().to_lowercase();
    if let Some(x) = low.strip_suffix("m/s") {
        return x.trim().parse::<f64>().ok();
    }
    low.trim_end_matches("mph").trim().parse::<f64>().ok().map(|x| x / 2.236_936)
}

fn anim_right<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    hearth_ui::keynav::group("forge-right");
    let opts = a.rg.moves.get("opts").cloned().unwrap_or(Value::Null);
    let o = |k: &str, d: &str| opts.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
    let legs = a.rg.moves.get("legsCount").and_then(Value::as_u64).unwrap_or(0);
    let picked = a.rg.moves.get("gaitPicked").and_then(Value::as_str).unwrap_or("wave").to_string();
    let gait = o("gait", "auto");
    let gait_on = if gait == "auto" { picked.clone() } else { gait };
    let gaits: Vec<&str> = match legs {
        0 => vec![],
        1 | 2 => vec!["steps"],
        3 | 4 => vec!["trot", "wave"],
        5 | 6 => vec!["tripod", "wave", "ripple"],
        _ => vec!["wave", "ripple", "tripod"],
    };
    let seg = |k: &'static str, cur: String, items: &[(&'static str, &str)]| -> E<'a> { segm(&p, items.iter().map(|(v, l)| (l.to_string(), cur == *v, Msg::Rig(RMsg::Anim(k, json!(v))))).collect()) };
    let mut c = column![w::h2(&p, "How it walks"), ui::gap(1.0, 8.0)];
    if gaits.len() == 1 {
        // one way to walk for its body (two legs: steps): said in words, as the board does
        c = c.push(t("Two legs: steps heel to toe; arms swing against the legs.", 12.0, p.muted));
    } else if !gaits.is_empty() {
        c = c.push(w::kv(&p, "Gait", segm(&p, gaits.iter().map(|g| (g[..1].to_uppercase() + &g[1..], gait_on == *g, Msg::Rig(RMsg::Anim("gait", json!(g))))).collect())));
        c = c.push(t(format!("Picked for {legs} legs · 2 legs: steps · 4: trot · 6+: wave"), 12.0, p.muted));
    } else {
        c = c.push(t("No legs: it slithers (a wave down its spine), or flaps with wings.", 12.0, p.muted));
    }
    let speed_now = a.rg.mv_cur().and_then(|m| m.get("speed")).and_then(Value::as_f64).unwrap_or(0.0);
    let speed_txt = a.rg.speed_edit.clone().unwrap_or_else(|| mph(speed_now));
    c = c.push(w::kv(&p, "Speed", crate::k::input(w::input(&p, "2.0 mph", &speed_txt, 12.0, |x| Msg::Rig(RMsg::SpeedEdit(x))).on_submit(Msg::Rig(RMsg::SpeedGo)).width(Length::Fixed(90.0)), "forge-speed")));
    c = c.push(w::kv(&p, "Stride", seg("stride", o("stride", "usual"), &[("short", "Short"), ("usual", "Usual"), ("long", "Long")])));
    c = c.push(w::kv(&p, "Lift feet", seg("lift", o("lift", "usual"), &[("low", "Low"), ("usual", "Usual"), ("high", "High")])));
    c = c.push(w::kv(&p, "Body", seg("body", o("body", "sways"), &[("steady", "Steady"), ("sways", "Sways"), ("bobs", "Bobs")])));
    c = c.push(w::kv(&p, "Feel", seg("feel", o("feel", "calm"), &[("calm", "Calm"), ("creepy", "Creepy"), ("hurt", "Hurt")])));
    c = c.push(ui::gap(1.0, 14.0)).push(cap(&p, "Two-legged ones too")).push(t("People and humanoids can use real motion-capture walks, put onto their own skeleton", 12.0, p.muted));
    let nm = arr(&a.rg.moves, "moves").iter().filter(|m| s(m, "state") == "made").count();
    let mut send = column![
        cap(&p, "Send it to"),
        target(&p, format!("{} · .fbx + {nm} moves", if a.pr.noclip { "Noclip Protocol (O3DE)" } else { "O3DE" }), Msg::Rig(RMsg::Send("o3de"))),
        target(&p, if a.pr.gravesleep { "Godot · .glb + moves · Gravesleep" } else { "Godot · .glb + moves" }.into(), Msg::Rig(RMsg::Send("godot"))),
        target(&p, "Save as… .glb .fbx · each move named".into(), Msg::Menu("animsave")),
    ]
    .spacing(8.0);
    if a.menu == Some("animsave") {
        send = send.push(crate::k::menu(&p, vec![(".glb".into(), false, Msg::Rig(RMsg::Send("glb"))), (".fbx".into(), false, Msg::Rig(RMsg::Send("fbx")))], 0.0));
    }
    c = c.push(ui::gap(1.0, 14.0)).push(send).push(container(t("Moves are named Idle, Walk, Run, Turn left… so games find them", 12.0, p.muted)).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 }));
    crate::glass::side(a, "forge-right", 330.0, c.spacing(4.0).into(), None)
}

// ------------------------------------------------------------------ board 3: Your rigged models

/// A card's model sized by its longest side as well as its height, so a long flat one (an eel, nine times as long as
/// it's tall) fits its card instead of running past the camera; it stays centred up and down.
fn card_size(mut m: Mesh) -> Mesh {
    // the preview is already one unit tall, centred on its floor; the rig maps into it through n
    let span = |i: usize| m.v.iter().map(|p| p[i]).fold(f32::MIN, f32::max) - m.v.iter().map(|p| p[i]).fold(f32::MAX, f32::min);
    let long = span(0).max(span(2)) / 2.6;
    if long > 1.0 {
        let k = 1.0 / long;
        let up = (1.0 - k) / 2.0;
        for p in m.v.iter_mut().chain(m.s.iter_mut()) {
            *p = [p[0] * k, p[1] * k + up, p[2] * k];
        }
        m.n[3] /= k;
        m.n[1] -= m.n[3] * up;
    }
    m
}

fn rigged_page<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    hearth_ui::keynav::group("forge-main");
    let head = row![w::h2(&p, "Your rigged models"), Space::new().width(Length::Fill), t("Forge finds the body itself: legs, arms, wings, tails, heads, or none · then picks how it moves", 12.0, p.muted)].align_y(iced::Center);
    let mut cards: Vec<E<'a>> = Vec::new();
    for it in a.made.iter().filter(|m| arr(m, "files").iter().any(|f| f.as_str() == Some("rig.json"))).take(8) {
        let id = s(it, "id");
        let Some((rj, mj, mesh)) = a.rg.cards.get(&id) else { continue };
        let b = rj.get("body").cloned().unwrap_or(Value::Null);
        let pic: E<'a> = match (mesh, a.rg.caches.get(&id)) {
            (Some(m), Some(cache)) => {
                let j = joints(rj, m);
                let o = Overlay { joints: j.rest.clone(), parent: j.parent.clone(), root: j.kind.iter().map(|k| k == "root").collect(), foot: j.foot.clone(), show_mesh: true, show_bones: true, ..Default::default() };
                // a model is one unit tall here, so a long flat one (an eel) is zoomed out to fit the card
                canvas_w(view3d::Viewport { rig: Some(o), on_rig: None, mesh: Some(m), cam: Cam { yaw: 1.25, pitch: 0.12, zoom: 0.95, pan: (0.0, 0.0) }, look: Look::Real, light: 2, floor: false, cache, on_cam: Msg::Cam }).width(Length::Fill).height(Length::Fill).into()
            }
            _ => container(Space::new()).width(Length::Fill).height(Length::Fill).into(),
        };
        let mut chips: Vec<String> = Vec::new();
        for m in arr(mj, "moves") {
            let nm = s(&m, "name");
            let nm = if nm.starts_with("Turn ") { "Turn".to_string() } else { nm.split(" and ").next().unwrap_or(&nm).to_string() };
            if !chips.contains(&nm) {
                chips.push(nm);
            }
        }
        let mut cr = Row::new().spacing(6.0);
        for c in chips.iter().take(6) {
            cr = cr.push(container(t(c.clone(), 11.0, p.text)).padding(Padding { top: 2.0, right: 8.0, bottom: 2.0, left: 8.0 }).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.bg, w::blue(), 0.15), p.r(10.0), None)));
        }
        let info = column![
            row![tb(s(it, "title"), 14.0, p.text), Space::new().width(Length::Fill), w::tag(&p, "Rigged", Tg::Ok)].align_y(iced::Center),
            t(format!("{} · {} bones", has_words(&b), n(rj, "bones")), 12.0, p.muted),
            t(format!("Moves as: {}", moves_as(&b)), 12.0, p.muted),
            cr,
        ]
        .spacing(5.0);
        let c = container(column![container(pic).height(Length::Fixed(240.0)).width(Length::Fill).clip(true), container(info).padding(12.0)])
            .width(Length::FillPortion(1))
            .style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, p.r(12.0), Some((p.line, 1.0))));
        cards.push(crate::k::click(c, Msg::Open(id), p.r(12.0)));
    }
    let mut grid = Column::new().spacing(14.0);
    if cards.is_empty() {
        grid = grid.push(container(t("Nothing rigged yet: open a model and Rig it.", 13.0, p.muted)).padding(30.0));
    }
    let mut it = cards.into_iter().peekable();
    while it.peek().is_some() {
        let mut r = Row::new().spacing(14.0).height(Length::Fixed(356.0));
        for _ in 0..4 {
            match it.next() {
                Some(c) => r = r.push(c),
                None => r = r.push(Space::new().width(Length::FillPortion(1))),
            }
        }
        grid = grid.push(r);
    }
    let new = container(row![
        column![tb("Something new? Tell Forge how it moves", 13.0, p.text), t("\"Walks on its 4 back legs and carries things with the front 2\" · \"flies, lands on its tail\" · \"rolls like a wheel when it runs\"", 12.0, p.muted)].spacing(4.0).width(Length::Fill),
        crate::k::input(w::input(&p, "It hops on one big leg and drags its arms", &a.rg.new_words, 13.0, |x| Msg::Rig(RMsg::NewWords(x))).on_submit(Msg::Rig(RMsg::NewGo)).width(Length::Fixed(520.0)).padding(8.0), "forge-new-words"),
        crate::k::chip(&p, "✦ Rig and animate it", true, Sz::Md, (a.up == Some(true)).then_some(Msg::Rig(RMsg::NewGo))),
    ]
    .spacing(18.0)
    .align_y(iced::Center))
    .padding(16.0)
    .width(Length::Fill)
    .style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, p.r(12.0), Some((p.line, 1.0))));
    let mut body = column![head, ui::gap(1.0, 14.0), grid, ui::gap(1.0, 14.0), new];
    if !a.rg.said.is_empty() && a.page == "rigged" {
        body = body.push(t(a.rg.said.clone(), 12.0, p.text));
    }
    crate::glass::shield(crate::glass::panel(a, scrollable(container(body).padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 0.0 })).id("forge-main").height(Length::Fill), 22.0, p.r(24.0)).width(Length::Fill).height(Length::Fill))
}

/// Boards Rig and Animate in the Liquid Glass look (the model behind, three panels over it); Your rigged models as
/// one big glass panel.
pub fn page<'a>(a: &'a App) -> crate::glass::Page<'a> {
    let (bold, after) = credit(a.page);
    match a.page {
        "animate" => {
            crate::glass::only(a, 0, 3);
            let left = anim_side(a);
            crate::glass::only(a, 1, 3);
            let (stage, middle) = anim_middle(a);
            crate::glass::only(a, 2, 3);
            let right = anim_right(a);
            crate::glass::only(a, 0, 0);
            crate::glass::Page { stage, body: crate::glass::Body::Three { left, middle, right, names: ["Its moves", "The model", "How it walks"] }, credit: (bold, after) }
        }
        "rigged" => crate::glass::Page { stage: None, body: crate::glass::Body::One(rigged_page(a)), credit: (bold, after) },
        _ => {
            crate::glass::only(a, 0, 3);
            let left = rig_side(a);
            crate::glass::only(a, 1, 3);
            let (stage, middle) = rig_middle(a);
            crate::glass::only(a, 2, 3);
            let right = rig_right(a);
            crate::glass::only(a, 0, 0);
            crate::glass::Page { stage, body: crate::glass::Body::Three { left, middle, right, names: ["Rig a model", "The model", "Skeleton"] }, credit: (bold, after) }
        }
    }
}

pub fn subtitle(page: &str) -> &'static str {
    match page {
        "rig" => "· Rig it: a skeleton for anything you made",
        "animate" => "· Animate it: walk, run, idle and more, for any body",
        _ => "· Rig and animate anything you make",
    }
}

pub fn credit(page: &str) -> (&'static str, &'static str) {
    match page {
        "rig" => ("Rig it: UniRig (MIT) and Puppeteer (Apache 2.0) on your PC", " · 2 legs, 10 legs, no legs, wings: whatever you make"),
        "animate" => ("Animate it: gaits for any number of legs, Puppeteer (Apache 2.0) and Wan 2.2 for moves from words or video", " · on your PC"),
        _ => ("2 legs to 10 and more, no legs, wings: one skeleton maker for all of them", " · moves made for each body"),
    }
}

pub fn ticking(a: &App) -> bool {
    (a.page == "animate" && a.rg.playing) || (a.page == "rig" && a.rg.bend)
}

#[test]
fn forge_card_stays_solid_when_glass_is_off() {
    let mut p = hearth_ui::theme::load();
    p.bg.a = 1.0;
    p.panel.a = 1.0;
    let style = hearth_oss_kit_a::glass_box(&p, p.text, p.panel, 10.0, None)(&iced::Theme::Dark);
    assert_eq!(style.background, Some(iced::Background::Color(p.panel)));
    assert_eq!(style.border.width, 0.0);
}

/// A model's preview-rig.json (each preview point's 4 bones and weights).
pub fn weights_of(w: &Value) -> Vec<([u16; 4], [f32; 4])> {
    let js: Vec<u16> = arr(w, "j").iter().filter_map(|x| x.as_u64().map(|v| v as u16)).collect();
    let ws: Vec<f32> = arr(w, "w").iter().filter_map(|x| x.as_f64().map(|v| v as f32 / 255.0)).collect();
    js.chunks(4).zip(ws.chunks(4)).filter(|(x, y)| x.len() == 4 && y.len() == 4).map(|(x, y)| ([x[0], x[1], x[2], x[3]], [y[0], y[1], y[2], y[3]])).collect()
}

/// A rigged model posed by one of its moves (moves.json's) `t` seconds in, as the viewport draws it: the skinned
/// points and the joints (Hearth Forge's generators play a monster's Idle, Walk, Attack… with this, as Animate it
/// does). None when it has no rig or the weights don't match its preview.
pub fn posed(m: &Mesh, rj: &Value, w: &[([u16; 4], [f32; 4])], mv: &Value, t: f32) -> Option<Overlay> {
    let j = joints(rj, m);
    if j.rest.is_empty() || w.len() != m.v.len() {
        return None;
    }
    let n = j.rest.len();
    let fr = |f: usize| -> (Vec<[f32; 4]>, Vec<[f32; 3]>) {
        let qv: Vec<f32> = mv.pointer(&format!("/q/{f}")).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).map(|x| x as f32).collect()).unwrap_or_default();
        let pv: Vec<f32> = mv.pointer(&format!("/p/{f}")).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).map(|x| x as f32).collect()).unwrap_or_default();
        ((0..n).map(|k| [qv.get(k * 4).copied().unwrap_or(0.0), qv.get(k * 4 + 1).copied().unwrap_or(0.0), qv.get(k * 4 + 2).copied().unwrap_or(0.0), qv.get(k * 4 + 3).copied().unwrap_or(1.0)]).collect(),
         (0..n).map(|k| m.to_view([pv.get(k * 3).copied().unwrap_or(0.0), pv.get(k * 3 + 1).copied().unwrap_or(0.0), pv.get(k * 3 + 2).copied().unwrap_or(0.0)])).collect())
    };
    let frames = arr(mv, "q").len();
    if frames == 0 {
        return None;
    }
    let fps = mv.get("fps").and_then(Value::as_f64).unwrap_or(15.0) as f32;
    let looping = mv.get("loop").and_then(Value::as_bool).unwrap_or(true);
    let at = t * fps;
    // a move that doesn't loop (Hit, Die) holds its last frame
    let at = if looping { at } else { at.min((frames - 1) as f32) };
    let f0 = (at.floor() as usize) % frames;
    let f1 = if looping { (f0 + 1) % frames } else { (f0 + 1).min(frames - 1) };
    let k = at - at.floor();
    let (q0, p0) = fr(f0);
    let (q1, p1) = fr(f1);
    let q: Vec<[f32; 4]> = q0.iter().zip(q1.iter()).map(|(a, b)| nlerp(*a, *b, k)).collect();
    let p: Vec<[f32; 3]> = p0.iter().zip(p1.iter()).map(|(a, b)| lerp(*a, *b, k)).collect();
    let v = skin(m, w, &j.rest, &q, &p);
    Some(Overlay { joints: p, parent: j.parent.clone(), root: j.kind.iter().map(|k| k == "root").collect(), foot: j.foot.clone(), show_mesh: true, show_bones: false, verts: Some(v), ..Default::default() })
}
