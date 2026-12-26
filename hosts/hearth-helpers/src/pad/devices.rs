//! The controllers themselves (/dev/input), and the virtual mouse and keyboard the presses go to (/dev/uinput).

use super::logic::{Out, BUTTONS, DEAD};
use super::note;
use crate::common::{evdev::*, keys, uinput::Virtual, value::repr};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

// ---------------------------------------------------------------------- out
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_HWHEEL: u16 = 6;
const REL_WHEEL: u16 = 8;
const REL_WHEEL_HI_RES: u16 = 11;
const REL_HWHEEL_HI_RES: u16 = 12;

pub struct Uinput { pointer: Virtual, keyboard: Virtual, wheel: [i32; 2] }
impl Uinput {
    pub fn new() -> std::io::Result<Uinput> { Uinput::named(["Hearth controller pointer", "Hearth controller keyboard"], &[0x110, 0x111, 0x112], &keys::all().collect::<Vec<_>>()) }
    pub fn named(names: [&str; 2], buttons: &[u16], keys: &[u16]) -> std::io::Result<Uinput> {
        Ok(Uinput {
            pointer: Virtual::new(names[0], buttons, &[REL_X, REL_Y, REL_HWHEEL, REL_WHEEL, REL_WHEEL_HI_RES, REL_HWHEEL_HI_RES])?,
            keyboard: Virtual::new(names[1], keys, &[])?,
            wheel: [0; 2],
        })
    }
    pub fn key(&mut self, name: &str, down: bool) {
        let Some(c) = keys::code(name) else { return };
        let d = if name.starts_with("BTN_") { &self.pointer } else { &self.keyboard };
        must(d.write(EV_KEY, c, down as i32));
        must(d.syn());
    }
}
/// A press that didn't get out could be a release: end here, which lets go of everything, and the Python one starts.
fn must(r: std::io::Result<()>) { if let Err(e) = r { panic!("the virtual mouse and keyboard stopped working: {e}"); } }

impl Out for Uinput {
    fn move_by(&mut self, dx: i32, dy: i32) {
        if dx != 0 { must(self.pointer.write(EV_REL, REL_X, dx)); }
        if dy != 0 { must(self.pointer.write(EV_REL, REL_Y, dy)); }
        must(self.pointer.syn());
    }
    /// In 1/120 notches: high resolution for smooth scrolling, whole notches for apps that only read those.
    fn wheel(&mut self, v: i32, h: i32) {
        for (i, (n, whole, fine)) in [(v, REL_WHEEL, REL_WHEEL_HI_RES), (h, REL_HWHEEL, REL_HWHEEL_HI_RES)].into_iter().enumerate() {
            if n == 0 { continue; }
            must(self.pointer.write(EV_REL, fine, n));
            self.wheel[i] += n;
            let notches = self.wheel[i] / 120;
            if notches != 0 { self.wheel[i] -= notches * 120; must(self.pointer.write(EV_REL, whole, notches)); }
        }
        must(self.pointer.syn());
    }
    fn press(&mut self, key: &'static str, down: bool) { self.key(key, down); }
    fn send(&mut self, v: Value) { super::emit(&v); }
}

// ---------------------------------------------------------------------- in
const SONY: u16 = 0x054c;
const BTN_SOUTH: u16 = 0x130;
const BTN_NORTH: u16 = 0x133;
const BTN_WEST: u16 = 0x134;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const ABS_Z: u16 = 2;
const ABS_RX: u16 = 3;
const ABS_RY: u16 = 4;
const ABS_RZ: u16 = 5;
const ABS_GAS: u16 = 9;
const ABS_BRAKE: u16 = 10;
const HAT0X: u16 = 0x10;
const HAT0Y: u16 = 0x11;
const SYN_DROPPED: u16 = 3;

/// Kernel code → button. Sony pads (hid-playstation) have X and Y the other way round. The D-pad can also come as
/// BTN_TRIGGER_HAPPY1-4, and an Xbox controller's Guide over Bluetooth as KEY_HOMEPAGE.
pub fn button_name(code: u16, vendor: u16) -> Option<&'static str> {
    Some(match code {
        BTN_SOUTH => "a", 0x131 => "b",
        BTN_NORTH => if vendor == SONY { "y" } else { "x" },
        BTN_WEST => if vendor == SONY { "x" } else { "y" },
        0x136 => "lb", 0x137 => "rb", 0x138 => "lt", 0x139 => "rt", 0x13a => "view", 0x13b => "menu", 0x13c => "guide", 0x13d => "l3", 0x13e => "r3",
        0x220 => "up", 0x221 => "down", 0x222 => "left", 0x223 => "right", 0x2c0 => "left", 0x2c1 => "right", 0x2c2 => "up", 0x2c3 => "down",
        172 => "guide",
        _ => return None,
    })
}

/// One button can come from its own code, the trigger's travel or the D-pad's hat; each says for itself.
#[derive(Default)]
pub struct Pressed { down: HashSet<&'static str>, fresh: HashSet<&'static str>, taps: HashSet<&'static str> }
impl Pressed {
    fn set(&mut self, key: &'static str, down: bool) {
        if down { if self.down.insert(key) { self.fresh.insert(key); } }
        else if self.down.remove(key) && self.fresh.contains(key) { self.taps.insert(key); }
    }
}
fn travel(b: &'static str) -> &'static str { if b == "lt" { "lt_axis" } else { "rt_axis" } }

pub struct Controller {
    pub dev: Device,
    vendor: u16,
    codes: Vec<u16>,
    pub grabbed: bool,
    pub effect: Option<i16>,
    pub rumble_off: Option<(f64, i16)>,
    pressed: Pressed,
    pub axes: [f64; 4],
    info: HashMap<u16, AbsInfo>,
    /// The right stick is on Z / RZ and the triggers on BRAKE / GAS (hid-generic, DirectInput mode).
    right_on_z: bool,
}

impl Controller {
    fn new(dev: Device) -> Controller {
        let info: HashMap<u16, AbsInfo> = dev.codes(EV_ABS).into_iter().filter_map(|c| Some((c, dev.abs(c).ok()?))).collect();
        let has = |c| info.contains_key(&c);
        Controller {
            vendor: dev.id().vendor, codes: dev.codes(EV_KEY), right_on_z: !has(ABS_RX) && !has(ABS_RY) && has(ABS_Z) && has(ABS_RZ),
            dev, grabbed: false, effect: None, rumble_off: None, pressed: Pressed::default(), axes: [0.0; 4], info,
        }
    }
    fn stick(&self, code: u16) -> Option<usize> {
        match code {
            ABS_X => Some(0), ABS_Y => Some(1),
            ABS_Z if self.right_on_z => Some(2), ABS_RZ if self.right_on_z => Some(3),
            ABS_RX if !self.right_on_z => Some(2), ABS_RY if !self.right_on_z => Some(3),
            _ => None,
        }
    }
    fn trigger(&self, code: u16) -> Option<&'static str> {
        match code { ABS_BRAKE => Some("lt"), ABS_GAS => Some("rt"), ABS_Z if !self.right_on_z => Some("lt"), ABS_RZ if !self.right_on_z => Some("rt"), _ => None }
    }
    /// -1 to 1 from the middle (sticks), or 0 to 1 from the start (triggers).
    fn norm(&self, code: u16, v: i32, middle: bool) -> f64 {
        let Some(i) = self.info.get(&code).filter(|i| i.max != i.min) else { return 0.0 };
        let (v, lo, hi) = (v as f64, i.min as f64, i.max as f64);
        if middle { ((v - (hi + lo) / 2.0) / ((hi - lo) / 2.0)).clamp(-1.0, 1.0) } else { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) }
    }
    pub fn handle(&mut self, e: &Event) {
        match e.kind {
            EV_KEY => if let Some(b) = button_name(e.code, self.vendor) { self.pressed.set(b, e.value != 0); },
            EV_ABS => self.moved(e.code, e.value),
            // The kernel had to throw some away (this program was held up): a release may have been among them.
            EV_SYN if e.code == SYN_DROPPED => self.let_go_of_what_isnt_held(),
            _ => {}
        }
    }
    fn moved(&mut self, code: u16, v: i32) {
        if let Some(i) = self.stick(code) { self.axes[i] = self.norm(code, v, true); }
        else if let Some(b) = self.trigger(code) {
            let k = travel(b);
            let over = if self.pressed.down.contains(k) { 0.4 } else { 0.55 };
            self.pressed.set(k, self.norm(code, v, false) > over);
        } else if code == HAT0X || code == HAT0Y {
            let (less, more) = if code == HAT0X { ("left_hat", "right_hat") } else { ("up_hat", "down_hat") };
            for (k, on) in [(less, v < 0), (more, v > 0)] { if on { self.pressed.down.insert(k); } else { self.pressed.down.remove(k); } }
        }
    }
    pub fn away_from_rest(&self) -> bool { !self.pressed.down.is_empty() || self.axes.iter().any(|a| a.abs() >= DEAD) }

    /// Asks the controller what's really held and lets go of the rest. Its releases don't reach us when another program
    /// takes it for itself mid-press (Steam, a game), and a button would then stay down for good. Only lets go, never presses:
    /// what's pressed now may be meant for that program.
    pub fn let_go_of_what_isnt_held(&mut self) {
        let held: HashSet<&str> = self.dev.held().into_iter().filter(|c| self.codes.contains(c)).filter_map(|c| button_name(c, self.vendor)).collect();
        let was: Vec<&'static str> = self.pressed.down.iter().copied().collect();
        for k in was {
            let hat = |c: u16, less: bool| self.dev.abs(c).is_ok_and(|a| if less { a.value < 0 } else { a.value > 0 });
            let really = match k {
                "left_hat" => hat(HAT0X, true), "right_hat" => hat(HAT0X, false), "up_hat" => hat(HAT0Y, true), "down_hat" => hat(HAT0Y, false),
                "lt_axis" | "rt_axis" => {
                    let codes: Vec<u16> = self.info.keys().copied().filter(|c| self.trigger(*c).map(travel) == Some(k)).collect();
                    codes.into_iter().any(|c| self.dev.abs(c).is_ok_and(|a| self.norm(c, a.value, false) > 0.4))
                }
                b => held.contains(b),
            };
            if !really { self.pressed.set(k, false); }
        }
        for c in [ABS_X, ABS_Y, ABS_Z, ABS_RX, ABS_RY, ABS_RZ] {
            let Some(i) = self.stick(c).filter(|i| self.axes[*i].abs() >= DEAD) else { continue };
            if let Ok(a) = self.dev.abs(c) { self.axes[i] = self.norm(c, a.value, true); }
        }
    }
}

/// Which buttons are held now on any controller, and which were tapped (down and up again) since the last look.
pub fn button_state<'a>(pads: impl Iterator<Item = &'a mut Pressed>) -> (HashSet<&'static str>, HashSet<&'static str>) {
    let plain = |k: &'static str| k.split('_').next().unwrap_or(k);
    let (mut state, mut taps) = (HashSet::new(), HashSet::new());
    for p in pads {
        state.extend(p.down.iter().copied().map(plain));
        taps.extend(p.taps.drain().map(plain));
        p.fresh.clear();
    }
    (state, taps)
}
impl Controller { pub fn pressed(&mut self) -> &mut Pressed { &mut self.pressed } }

/// Every controller there is, and what's known about the other devices so they aren't opened again at every look.
#[derive(Default)]
pub struct Controllers { pub all: Vec<Controller>, others: HashMap<PathBuf, (u64, u64, i64, i64)> }

impl Controllers {
    /// Looks for controllers that came or went. True when something changed; and whether one came.
    pub fn look(&mut self) -> (bool, bool) {
        use std::os::unix::fs::MetadataExt;
        let paths = list();
        let node = |p: &PathBuf| std::fs::metadata(p).ok().map(|m| (m.ino(), m.rdev(), m.ctime(), m.ctime_nsec()));
        self.others.retain(|p, _| paths.contains(p));
        let before = self.all.len();
        self.all.retain(|c| paths.contains(&c.dev.path));
        let left = before - self.all.len();
        let mut came = 0;
        for p in paths {
            if self.all.iter().any(|c| c.dev.path == p) { continue; }
            let n = node(&p);
            if n.is_some() && self.others.get(&p) == n.as_ref() { continue; }
            // Unplugged between looking and asking: skipped, never the end of the helper.
            let Ok(d) = Device::open(&p) else { continue };
            if !is_controller(&d) { if let Some(n) = n { self.others.insert(p, n); } continue; }
            if let Err(e) = d.grab(true).and_then(|_| d.grab(false)) {
                note(&format!("{} {} is held by another program ({}): its buttons don't reach the desktop. Is Steam open?", p.display(), repr(&d.name), plain_error(&e)));
            }
            self.all.push(Controller::new(d));
            came += 1;
        }
        (left + came > 0, came > 0)
    }
}

fn is_controller(d: &Device) -> bool { !d.name.starts_with("Hearth ") && d.codes(EV_KEY).contains(&BTN_SOUTH) && d.codes(0).contains(&EV_ABS) }

/// "Permission denied", without Rust's "(os error 13)".
pub fn plain_error(e: &std::io::Error) -> String { let s = e.to_string(); s.split(" (os error").next().unwrap_or(&s).to_string() }

/// Every input device: its name, whether it's readable, whether it's a controller (pad.log).
pub fn describe() -> String {
    let mut n: Vec<String> = std::fs::read_dir("/dev/input").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("event")).collect();
    n.sort();
    n.iter().map(|n| match Device::open(&PathBuf::from("/dev/input").join(n)) {
        Ok(d) => format!("{n} {}{}", repr(&d.name), if is_controller(&d) { " (controller)" } else { "" }),
        Err(e) => format!("{n} not readable ({})", plain_error(&e)),
    }).collect::<Vec<_>>().join("; ")
}

// ---------------------------------------------------------------------- HEARTH_PAD_SIM: checks without devices
/// What would go to the virtual mouse and keyboard, a line each in <folder>/out.log.
pub struct SimOut { pub log: PathBuf }
impl SimOut {
    fn line(&self, t: String) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.log) { let _ = writeln!(f, "{t}"); }
    }
}
impl Out for SimOut {
    fn move_by(&mut self, dx: i32, dy: i32) { self.line(format!("move {dx} {dy}")); }
    fn wheel(&mut self, v: i32, h: i32) { self.line(format!("wheel {v} {h}")); }
    fn press(&mut self, key: &'static str, down: bool) { self.line(format!("press {key} {}", down as i32)); }
    fn send(&mut self, v: Value) { super::emit(&v); }
}

/// A controller made of lines added to <folder>/in: {"b": "a", "down": true} or {"axes": [lx, ly, rx, ry]}.
pub struct SimIn { file: PathBuf, at: u64, pub pressed: Pressed, pub axes: [f64; 4] }
impl SimIn {
    pub fn new(dir: &std::path::Path) -> SimIn {
        let file = dir.join("in");
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(&file);
        let at = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        SimIn { file, at, pressed: Pressed::default(), axes: [0.0; 4] }
    }
    pub fn poll(&mut self) -> u64 {
        use std::io::{Read, Seek, SeekFrom};
        let mut b = Vec::new();
        let Ok(mut f) = std::fs::File::open(&self.file) else { return 0 };
        if f.seek(SeekFrom::Start(self.at)).and_then(|_| f.read_to_end(&mut b)).is_err() { return 0; }
        self.at += b.len() as u64;
        let mut n = 0;
        for m in b.split(|c| *c == b'\n').filter_map(|l| serde_json::from_slice::<Value>(l).ok()) {
            n += 1;
            if let Some(k) = m["b"].as_str().and_then(|b| BUTTONS.iter().find(|x| **x == b)) {
                if crate::common::value::truthy(&m["down"]) { self.pressed.down.insert(*k); } else { self.pressed.down.remove(*k); }
            } else if let Some(a) = m["axes"].as_array().filter(|a| a.len() == 4) {
                for (to, v) in self.axes.iter_mut().zip(a) { *to = v.as_f64().unwrap_or(0.0).clamp(-1.0, 1.0); }
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tap_between_two_looks_still_counts() {
        let mut p = Pressed::default();
        p.set("a", true);
        p.set("a", false);
        p.set("lt_axis", true);
        let (state, taps) = button_state([&mut p].into_iter());
        assert_eq!((state, taps), (HashSet::from(["lt"]), HashSet::from(["a"])));
        p.set("lt_axis", false);   // held over a look: a release, not another tap
        let (state, taps) = button_state([&mut p].into_iter());
        assert!(state.is_empty() && taps.is_empty());
    }
    #[test]
    fn sony_pads_have_x_and_y_the_other_way_round() {
        assert_eq!((button_name(BTN_NORTH, 0x045e), button_name(BTN_WEST, 0x045e)), (Some("x"), Some("y")));
        assert_eq!((button_name(BTN_NORTH, SONY), button_name(BTN_WEST, SONY)), (Some("y"), Some("x")));
    }
}
