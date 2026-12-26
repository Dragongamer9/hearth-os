//! Runs one layout: presses, sticks and turning in; keys, clicks, scrolling and pointer movement out. No devices, and the time
//! is passed in, so it can be tested without waiting (test/test_input.py plays the same into the Python one).

use super::layout::*;
use std::collections::{HashMap, HashSet};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

const PULSE: f64 = 0.06;             // s a tap holds its key (games that look once a frame miss a press-and-release)
const SCROLL_REPEAT: [f64; 2] = [0.35, 0.09];   // s a held scroll button: first repeat after, then every
const MOUSE_SPEED: f64 = 1800.0;     // px/s with the stick fully over, sensitivity 1
const SCROLL_SPEED: f64 = 10.0;      // wheel notches/s with the stick fully over, sensitivity 1
const GYRO_SCALE: f64 = 12.0;        // px a degree turned, sensitivity 1
const TRIGGER_HYST: f64 = 0.05;
const STICK_HYST: f64 = 0.8;         // a stick direction lets go below its threshold times this
const FLICK_TIME: f64 = 0.1;         // s a flick takes to turn
const WHEEL_NOTCHES: f64 = 12.0;     // wheel notches for one turn of the stick, sensitivity 1
const GYRO_STICK: f64 = 0.12;        // the right stick past this counts as touched

pub trait Out {
    fn key(&mut self, code: &str, down: bool);
    fn move_by(&mut self, dx: i32, dy: i32);
    fn wheel(&mut self, v: i32, h: i32);
    fn osd(&mut self, text: String);
}

#[derive(Clone, Copy, PartialEq)]
enum Phase { None, Wait, Press, Long, Double, Chord }
struct Turbo { act: Action, on: bool, next: f64 }
enum Held { Nothing, Layer, Gyro, Radial, Act { phase: Phase, since: f64, b: Rc<Binding>, src: String, turbo: Option<Turbo> } }
struct Radial { by: String, sel: Option<usize> }
#[derive(Default)]
struct Flick { on: bool, last: f64, left: f64, time: f64 }

pub struct Engine {
    t: Rc<Tables>,
    l: Rc<Layout>,
    pub prefs: Prefs,
    refs: HashMap<String, HashSet<String>>,     // key → what holds it
    holding: Vec<(String, Vec<String>)>,        // what holds → its keys, in the order they went down
    held: Vec<(String, Held)>,                  // button → what its press started
    down: HashSet<String>,                      // buttons really down now (chords look here)
    ignored: HashSet<String>,                   // already down when the layout started: nothing until let go
    pulses: Vec<(f64, String)>,
    scroll_next: Vec<(String, f64, i32, i32)>,
    pending: Vec<(String, f64, Rc<Binding>)>,   // a short press waiting to see if a second one comes
    latched: HashSet<String>,
    set: Option<usize>,                         // None: the default set
    layers_held: Vec<(String, String)>,
    layers_on: Vec<String>,
    pub gyro_on: bool,
    gyro_hold: HashSet<String>,
    gyro_block: HashSet<String>,
    radial: Option<Radial>,
    /// The right stick after the radial menu closes does nothing until it's back in the middle.
    wait_center: bool,
    axes: [f64; 6],                             // lx ly rx ry lt rt
    trig: [bool; 2],
    stick_held: Vec<(usize, usize, Action)>,    // stick, direction → its action
    flick: [Option<Flick>; 2],
    wheel_last: [Option<f64>; 2],
    rate: [f64; 3],
    acc: [f64; 4],
}

fn stick_curve(mag: f64, dead: f64, outer: f64, exp: f64) -> f64 { if mag <= dead { 0.0 } else { ((mag - dead) / (outer - dead).max(1e-6)).min(1.0).powf(exp) } }
/// A stick as up, down, left, right (8 equal sectors; `four`: only the strongest) once it's pushed past the threshold.
fn directions(x: f64, y: f64, threshold: f64, held: bool, four: bool) -> [bool; 4] {
    let mag = x.hypot(y);
    if mag < if held { threshold * STICK_HYST } else { threshold } || mag == 0.0 { return [false; 4]; }
    let (nx, ny) = (x / mag, y / mag);
    if four { return if nx.abs() >= ny.abs() { [false, false, nx <= 0.0, nx > 0.0] } else { [ny <= 0.0, ny > 0.0, false, false] }; }
    let d = 22.5f64.to_radians().sin();
    [ny < -d, ny > d, nx < -d, nx > d]
}
fn wrap(a: f64) -> f64 { (a + PI).rem_euclid(TAU) - PI }
const STICKS: [&str; 2] = ["ls", "rs"];

impl Engine {
    pub fn new(t: Rc<Tables>, l: Rc<Layout>, prefs: Prefs) -> Engine {
        Engine {
            gyro_on: l.gyro.start_on || prefs.gyro, t, l, prefs, refs: HashMap::new(), holding: Vec::new(), held: Vec::new(), down: HashSet::new(), ignored: HashSet::new(), pulses: Vec::new(), scroll_next: Vec::new(), pending: Vec::new(),
            latched: HashSet::new(), set: None, layers_held: Vec::new(), layers_on: Vec::new(), gyro_hold: HashSet::new(), gyro_block: HashSet::new(), radial: None, wait_center: false, axes: [0.0; 6], trig: [false; 2],
            stick_held: Vec::new(), flick: Default::default(), wheel_last: [None; 2], rate: [0.0; 3], acc: [0.0; 4],
        }
    }

    // ------------------------------------------------------------------ out
    fn go_down(&mut self, out: &mut dyn Out, src: &str, codes: &[String]) {
        for c in codes {
            let s = self.refs.entry(c.clone()).or_default();
            if s.is_empty() { out.key(c, true); }
            s.insert(src.into());
        }
        match self.holding.iter_mut().find(|h| h.0 == src) { Some(h) => h.1.extend_from_slice(codes), None => self.holding.push((src.into(), codes.to_vec())) }
    }
    fn go_up(&mut self, out: &mut dyn Out, src: &str) {
        if let Some(i) = self.holding.iter().position(|h| h.0 == src) {
            for c in self.holding.remove(i).1.iter().rev() {
                let Some(s) = self.refs.get_mut(c) else { continue };
                if s.remove(src) && s.is_empty() { out.key(c, false); }
            }
        }
        self.scroll_next.retain(|s| s.0 != src);
    }
    fn press(&mut self, out: &mut dyn Out, src: &str, a: &Action, now: f64) {
        match &a.does {
            Does::Keys(k) | Does::Mouse(k) => self.go_down(out, src, k),
            Does::Scroll(v, h) => {
                out.wheel(*v, *h);
                let next = now + SCROLL_REPEAT[0];
                match self.scroll_next.iter_mut().find(|s| s.0 == src) { Some(s) => (s.1, s.2, s.3) = (next, *v, *h), None => self.scroll_next.push((src.into(), next, *v, *h)) }
            }
            _ => {}
        }
    }
    /// Down now, let go a moment later (tick does).
    fn tap(&mut self, out: &mut dyn Out, src: String, a: &Action, now: f64) {
        self.press(out, &src, a, now);
        self.scroll_next.retain(|s| s.0 != src);
        self.pulses.push((now + PULSE, src));
    }
    /// Down until it's let go, repeating with turbo.
    fn hold(&mut self, out: &mut dyn Out, src: &str, a: &Action, turbo: bool, now: f64) -> Option<Turbo> {
        self.press(out, src, a, now);
        turbo.then(|| Turbo { act: a.clone(), on: true, next: now + self.turbo_half() })
    }
    fn turbo_half(&self) -> f64 { 0.5 / self.l.turbo_hz }

    // ------------------------------------------------------------------ sets and layers
    fn group(&self) -> &Group { self.set.and_then(|i| self.l.sets.get(i)).unwrap_or(&self.l.main) }
    /// Layers in force, the one that came last on top.
    fn active_layers(&self) -> Vec<&Group> {
        let mut ids: Vec<&String> = self.layers_on.iter().collect();
        for (_, l) in &self.layers_held { ids.retain(|x| *x != l); ids.push(l); }
        ids.into_iter().filter_map(|id| self.l.layers.iter().find(|l| l.id == *id)).collect()
    }
    fn binding(&self, ctl: &str) -> Rc<Binding> {
        let of = |g: &Group| g.buttons.iter().find(|b| b.0 == ctl).map(|b| b.1.clone());
        self.active_layers().into_iter().rev().find_map(of).or_else(|| of(self.group())).expect("every set has every button")
    }
    fn stick(&self, s: usize) -> Rc<Stick> {
        let of = |g: &Group| g.sticks.iter().find(|b| b.0 == STICKS[s]).map(|b| b.1.clone());
        self.active_layers().into_iter().rev().find_map(of).or_else(|| of(self.group())).expect("every set has both sticks")
    }
    fn gyro_cfg(&self) -> &GyroCfg { self.group().gyro.as_ref().filter(|_| self.set.is_some()).unwrap_or(&self.l.gyro) }
    pub fn gyro_active(&self) -> bool {
        if !self.gyro_block.is_empty() { return false; }
        match self.gyro_cfg().when.as_str() { "always" => true, "stick" => self.axes[2].hypot(self.axes[3]) > GYRO_STICK, _ => self.gyro_on || !self.gyro_hold.is_empty() }
    }

    // ------------------------------------------------------------------ in
    pub fn button(&mut self, out: &mut dyn Out, name: &str, down: bool, now: f64) {
        if down { self.down.insert(name.into()); self.went_down(out, name, now); return; }
        self.down.remove(name);
        if self.ignored.remove(name) { return; }
        let Some(i) = self.held.iter().position(|h| h.0 == name) else { return };
        match self.held.remove(i).1 {
            Held::Layer => self.layers_held.retain(|l| l.0 != name),
            Held::Gyro => { self.gyro_hold.remove(name); self.gyro_block.remove(name); }
            Held::Radial => if self.radial.as_ref().is_some_and(|r| r.by == name) {
                self.wait_center = true;
                if let Some(a) = self.radial.take().and_then(|r| r.sel).and_then(|s| self.l.radial.get(s).cloned()) {
                    self.tap(out, "radial".into(), &a, now);
                    out.osd(self.t.label(&a));
                }
            },
            Held::Act { phase, b, src, .. } => {
                match phase {
                    // Tapped by tick if no second press comes in time.
                    Phase::Wait if b.double.is_some() => { self.pending.retain(|p| p.0 != name); self.pending.push((name.into(), now, b.clone())); }
                    Phase::Wait => self.tap(out, format!("{name}#tap"), &b.press, now),
                    Phase::None => {}
                    _ => self.go_up(out, &src),
                }
                if let Some(r) = b.release.as_ref().filter(|_| phase == Phase::Press || phase == Phase::Wait) { self.tap(out, format!("{name}#release"), r, now); }
            }
            Held::Nothing => {}
        }
    }
    fn went_down(&mut self, out: &mut dyn Out, name: &str, now: f64) {
        if self.ignored.contains(name) || self.held.iter().any(|h| h.0 == name) { return; }
        if self.radial.is_some() {
            if let Some((x, y)) = match name { "up" => Some((0.0, -1.0)), "right" => Some((1.0, 0.0)), "down" => Some((0.0, 1.0)), "left" => Some((-1.0, 0.0)), _ => None } {
                self.radial_pick(out, x, y);
                self.held.push((name.into(), Held::Nothing));
                return;
            }
        }
        let b = self.binding(name);
        let mut held = Held::Nothing;
        match &b.press.does {
            Does::Layer(l) => { self.layers_held.push((name.into(), l.clone())); held = Held::Layer; }
            Does::LayerToggle(l) => {
                let on = !self.layers_on.contains(l);
                if on { self.layers_on.push(l.clone()); } else { self.layers_on.retain(|x| x != l); }
                let called = self.l.layers.iter().find(|x| x.id == *l).map(|x| x.name.clone()).unwrap_or_default();
                out.osd(format!("{called} {}", if on { "on" } else { "off" }));
            }
            Does::Set(s) => {
                let i = self.l.sets.iter().position(|x| x.id == *s);
                if i != self.set {
                    self.set = i;
                    self.layers_on.clear();
                    out.osd(format!("Action set: {}", i.map(|i| self.l.sets[i].name.as_str()).unwrap_or("Default")));
                }
            }
            Does::Gyro(g) => {
                match g {
                    Gyro::Toggle => { self.gyro_on = !self.gyro_on; out.osd(format!("Gyro aiming {}", if self.gyro_active() { "on" } else { "off" })); }
                    Gyro::Hold => { self.gyro_hold.insert(name.into()); }
                    Gyro::Ratchet => { self.gyro_block.insert(name.into()); }
                }
                held = Held::Gyro;
            }
            Does::Radial => {
                if !self.l.radial.is_empty() && self.radial.is_none() {
                    self.radial = Some(Radial { by: name.into(), sel: None });
                    self.let_stick_go(out, 1);
                    out.osd(format!("Radial menu: {}", self.l.radial.iter().map(|a| self.t.label(a)).collect::<Vec<_>>().join(" · ")));
                }
                held = Held::Radial;
            }
            _ => held = self.press_binding(out, name, b.clone(), now),
        }
        self.held.push((name.into(), held));
    }
    /// A button that sends keys, clicks or scrolling: its chord, double, long or plain press.
    fn press_binding(&mut self, out: &mut dyn Out, name: &str, b: Rc<Binding>, now: f64) -> Held {
        let act = |phase, src: String, turbo, b| Held::Act { phase, since: now, b, src, turbo };
        if let Some((_, a, turbo)) = b.chords.iter().find(|c| self.down.contains(&c.0)) {
            let src = format!("{name}#chord");
            let t = self.hold(out, &src, a, *turbo, now);
            return act(Phase::Chord, src, t, b.clone());
        }
        let waiting = self.pending.iter().position(|p| p.0 == name).map(|i| self.pending.remove(i));
        if let (Some(d), Some(_)) = (&b.double, waiting.as_ref().filter(|p| now - p.1 <= self.l.double_ms as f64 / 1000.0)) {
            let src = format!("{name}#double");
            let t = self.hold(out, &src, d, b.double_turbo, now);
            return act(Phase::Double, src, t, b.clone());
        }
        if let Some(p) = waiting { self.tap(out, format!("{name}#tap"), &p.2.press, now); }   // it was a single press after all
        if b.toggle {
            let src = format!("{name}#latch");
            if self.latched.remove(name) { self.go_up(out, &src); } else { self.latched.insert(name.into()); self.press(out, &src, &b.press, now); }
            return act(Phase::None, String::new(), None, b);
        }
        if b.hold.is_some() || b.double.is_some() { return act(Phase::Wait, String::new(), None, b); }
        let t = self.hold(out, name, &b.press, b.turbo, now);
        act(Phase::Press, name.into(), t, b)
    }
    fn radial_pick(&mut self, out: &mut dyn Out, x: f64, y: f64) {
        let n = self.l.radial.len();
        let Some(r) = self.radial.as_mut().filter(|_| n > 0) else { return };
        // Slot 0 straight up, clockwise.
        let sel = (x.atan2(-y).rem_euclid(TAU) / (TAU / n as f64)).round_ties_even() as usize % n;
        if r.sel != Some(sel) { r.sel = Some(sel); out.osd(format!("Radial menu: {}", self.t.label(&self.l.radial[sel]))); }
    }
    pub fn set_axes(&mut self, out: &mut dyn Out, now: f64, axes: [f64; 6]) {
        self.axes = axes;
        for (i, t) in TRIGGERS.iter().enumerate() {
            let (at, v) = (self.binding(t).threshold, self.axes[4 + i]);
            let pressed = if self.trig[i] { v > at - TRIGGER_HYST } else { v >= at };
            if pressed != self.trig[i] { self.trig[i] = pressed; self.button(out, t, pressed, now); }
        }
    }
    /// Turning speed in degrees a second around the controller's x, y and z axes.
    pub fn gyro(&mut self, rate: [f64; 3]) { self.rate = rate; }
    fn let_stick_go(&mut self, out: &mut dyn Out, s: usize) {
        while let Some(i) = self.stick_held.iter().position(|h| h.0 == s) { let d = self.stick_held.remove(i).1; self.go_up(out, &format!("{}:{}", STICKS[s], DPAD[d])); }
    }

    pub fn tick(&mut self, out: &mut dyn Out, now: f64, dt: f64) {
        for p in self.pulses.iter().filter(|p| p.0 <= now).cloned().collect::<Vec<_>>() {
            if let Some(i) = self.pulses.iter().position(|x| *x == p) { self.pulses.remove(i); }
            self.go_up(out, &p.1);
        }
        let (double, long) = (self.l.double_ms as f64 / 1000.0, self.l.hold_ms as f64 / 1000.0);
        while let Some(i) = self.pending.iter().position(|p| now - p.1 > double) { let p = self.pending.remove(i); self.tap(out, format!("{}#tap", p.0), &p.2.press, now); }
        self.held_tick(out, now, double, long);
        for i in 0..self.scroll_next.len() {
            let s = &mut self.scroll_next[i];
            if now >= s.1 { s.1 = now + SCROLL_REPEAT[1]; out.wheel(s.2, s.3); }
        }
        for s in 0..2 { self.stick_tick(out, s, now, dt); }
        if self.gyro_active() {
            let c = self.gyro_cfg();
            let soft = |r: f64| (r.abs() - c.deadzone).max(0.0).copysign(r);
            let k = GYRO_SCALE * c.sensitivity * self.prefs.sensitivity * dt;
            let turn = if c.axis == "roll" { self.rate[2] } else { self.rate[1] };
            let (x, y) = (-soft(turn) * k * if c.invert_x { -1.0 } else { 1.0 }, -soft(self.rate[0]) * k * if c.invert_y { -1.0 } else { 1.0 });
            self.acc[0] += x;
            self.acc[1] += y;
        }
        let whole = self.acc.map(f64::trunc);
        for (a, w) in self.acc.iter_mut().zip(whole) { *a -= w; }
        if whole[0] != 0.0 || whole[1] != 0.0 { out.move_by(whole[0] as i32, whole[1] as i32); }
        if whole[2] != 0.0 || whole[3] != 0.0 { out.wheel(whole[2] as i32, whole[3] as i32); }
    }
    /// Long presses that are long enough now, and turbo.
    fn held_tick(&mut self, out: &mut dyn Out, now: f64, double: f64, long: f64) {
        let half = self.turbo_half();
        for i in 0..self.held.len() {
            let name = self.held[i].0.clone();
            let Held::Act { phase, since, b, src, turbo } = &mut self.held[i].1 else { continue };
            if *phase == Phase::Wait {
                let (b, waited) = (b.clone(), now - *since);
                let (a, rep, s, p) = match &b.hold {
                    Some(h) if waited >= long => (h, b.hold_turbo, format!("{name}#hold"), Phase::Long),
                    None if waited > double => (&b.press, b.turbo, name.clone(), Phase::Press),
                    _ => continue,
                };
                let t = self.hold(out, &s, a, rep, now);
                self.held[i].1 = Held::Act { phase: p, since: now, b: b.clone(), src: s, turbo: t };
            } else if let Some(t) = turbo.as_mut().filter(|t| now >= t.next) {
                t.on = !t.on;
                t.next = now + half;
                let (on, a, s) = (t.on, t.act.clone(), src.clone());
                if on { self.press(out, &s, &a, now); } else { self.go_up(out, &s); }
            }
        }
    }
    fn stick_tick(&mut self, out: &mut dyn Out, s: usize, now: f64, dt: f64) {
        let (x, y) = (self.axes[2 * s], self.axes[2 * s + 1]);
        let (mag, sens) = (x.hypot(y), self.prefs.sensitivity);
        if s == 1 && self.radial.is_some() { if mag > 0.5 { self.radial_pick(out, x, y); } return; }
        if s == 1 && self.wait_center { if mag > 0.25 { return; } self.wait_center = false; }
        let b = self.stick(s);
        let mode = b.mode.as_str();
        if mode != "keys" && mode != "dpad" { self.let_stick_go(out, s); }
        if mode != "flick" { self.flick[s] = None; }
        if mode != "wheel" { self.wheel_last[s] = None; }
        match mode {
            "keys" | "dpad" => {
                let held = self.stick_held.iter().any(|h| h.0 == s);
                let want = directions(x, y, b.threshold, held, mode == "dpad");
                for d in 0..4 {
                    let src = format!("{}:{}", STICKS[s], DPAD[d]);
                    let act = want[d].then(|| &b.dirs[d]);
                    let mut i = self.stick_held.iter().position(|h| (h.0, h.1) == (s, d));
                    if let Some(at) = i.filter(|i| Some(&self.stick_held[*i].2) != act) { self.go_up(out, &src); self.stick_held.remove(at); i = None; }
                    if let (Some(a), None) = (act, i) { self.stick_held.push((s, d, a.clone())); self.press(out, &src, a, now); }
                }
            }
            "mouse" => {
                let f = stick_curve(mag, b.deadzone, b.outer, b.curve);
                if f > 0.0 {
                    let speed = MOUSE_SPEED * b.sensitivity * sens * f * dt;
                    self.acc[0] += x / mag * speed * if b.invert_x { -1.0 } else { 1.0 };
                    self.acc[1] += (y / mag) * speed * if b.invert_y { -1.0 } else { 1.0 };
                }
            }
            "scroll" => {
                let f = stick_curve(mag, b.deadzone, 1.0, 1.5);
                if f > 0.0 {
                    let rate = SCROLL_SPEED * 120.0 * b.sensitivity * f * dt;
                    self.acc[2] += -y / mag * rate;
                    self.acc[3] += x / mag * rate;
                }
            }
            // Turned round like a wheel: clockwise scrolls down.
            "wheel" => if mag >= b.threshold {
                let a = x.atan2(-y);
                if let Some(l) = self.wheel_last[s] { self.acc[2] += -wrap(a - l) / TAU * WHEEL_NOTCHES * 120.0 * b.sensitivity; }
                self.wheel_last[s] = Some(a);
            } else if mag < b.threshold * STICK_HYST { self.wheel_last[s] = None; },
            "flick" => self.flick(s, x, y, mag, &b, dt),
            _ => {}
        }
    }
    /// Flick stick: pushing the stick out turns the camera at once to where it points; turning it round keeps turning with it.
    fn flick(&mut self, s: usize, x: f64, y: f64, mag: f64, b: &Stick, dt: f64) {
        let (f, turn) = (self.flick[s].get_or_insert_with(Flick::default), b.turn as f64);
        if mag >= b.threshold {
            let a = x.atan2(-y);
            if f.on { self.acc[0] += wrap(a - f.last) / TAU * turn; f.last = a; } else { *f = Flick { on: true, last: a, left: f.left + a / TAU * turn, time: FLICK_TIME }; }
        } else if mag < b.threshold * STICK_HYST { f.on = false; }
        if f.left != 0.0 {
            let part = if f.time <= dt { f.left } else { f.left * dt / f.time };
            f.time = (f.time - dt).max(0.0);
            f.left -= part;
            if f.left.abs() < 1e-6 { f.left = 0.0; }
            self.acc[0] += part;
        }
    }

    // ------------------------------------------------------------------ starting and stopping
    /// Every key and button up, nothing half-done (no tap fires).
    pub fn release_all(&mut self, out: &mut dyn Out) {
        while let Some(s) = self.holding.first().map(|h| h.0.clone()) { self.go_up(out, &s); }
        self.held.clear();
        self.pulses.clear();
        self.scroll_next.clear();
        self.stick_held.clear();
        self.pending.clear();
        self.latched.clear();
        self.layers_held.clear();
        self.gyro_hold.clear();
        self.gyro_block.clear();
        self.flick = Default::default();
        self.wheel_last = [None; 2];
        self.radial = None;
        self.trig = [false; 2];
        self.acc = [0.0; 4];
    }
    /// The layout takes over: buttons already down (the A that started the game) do nothing until let go.
    pub fn start(&mut self, out: &mut dyn Out, held: HashSet<String>, triggers: [f64; 2]) {
        self.release_all(out);
        self.down = held.clone();
        self.ignored = held;
        for (i, t) in TRIGGERS.iter().enumerate() { if triggers[i] >= 0.5 { self.ignored.insert(t.to_string()); self.trig[i] = true; } }
    }
    pub fn set_prefs(&mut self, p: Prefs) { if p.gyro != self.prefs.gyro { self.gyro_on = p.gyro; } self.prefs = p; }
}
