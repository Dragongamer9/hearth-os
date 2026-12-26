//! hearth-input's controllers and motion sensors. The layout's buttons are named as in input-layouts.json (back buttons too).

use crate::common::evdev::*;
use crate::pad::devices::button_name;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const BTN_SOUTH: u16 = 0x130;
const ABS_Z: u16 = 2;
const ABS_RX: u16 = 3;
const ABS_RZ: u16 = 5;
const HAT0X: u16 = 0x10;
const HAT0Y: u16 = 0x11;

fn name_of(code: u16, vendor: u16) -> Option<&'static str> { match code { 0x2c4 => Some("r4"), 0x2c5 => Some("r5"), 0x2c6 => Some("l4"), 0x2c7 => Some("l5"), c => button_name(c, vendor) } }

pub struct Pad {
    pub dev: Device,
    vendor: u16,
    info: HashMap<u16, AbsInfo>,
    /// The right stick is on Z / RZ and the triggers on BRAKE / GAS (hid-generic, DirectInput mode).
    right_on_z: bool,
    btn: HashMap<&'static str, bool>,
    axes: [f64; 6],                 // lx ly rx ry lt rt
    pub grabbed: bool,
    /// Someone else holds it: left alone.
    pub busy: bool,
}

pub fn is_gamepad(d: &Device) -> bool { !d.name.starts_with("Hearth ") && d.codes(EV_KEY).contains(&BTN_SOUTH) && d.codes(0).contains(&EV_ABS) }

impl Pad {
    pub fn new(dev: Device) -> Pad {
        let info: HashMap<u16, AbsInfo> = dev.codes(EV_ABS).into_iter().filter_map(|c| Some((c, dev.abs(c).ok()?))).collect();
        let has = |c| info.contains_key(&c);
        Pad { vendor: dev.id().vendor, right_on_z: !has(ABS_RX) && !has(ABS_RX + 1) && has(ABS_Z) && has(ABS_RZ), dev, info, btn: HashMap::new(), axes: [0.0; 6], grabbed: false, busy: false }
    }
    fn axis(&self, code: u16) -> Option<usize> {
        match (code, self.right_on_z) { (0, _) => Some(0), (1, _) => Some(1), (3, false) | (2, true) => Some(2), (4, false) | (5, true) => Some(3), (2 | 10, false) | (10, true) => Some(4), (5 | 9, false) | (9, true) => Some(5), _ => None }
    }
    fn set_axis(&mut self, code: u16, v: i32) {
        if code == HAT0X || code == HAT0Y {
            let (less, more) = if code == HAT0X { ("left", "right") } else { ("up", "down") };
            self.btn.insert(less, v < 0);
            self.btn.insert(more, v > 0);
        }
        let Some(a) = self.axis(code) else { return };
        let (Some(i), v) = (self.info.get(&code), v as f64) else { return };
        let (lo, hi) = (i.min as f64, i.max as f64);
        self.axes[a] = if lo == hi { 0.0 } else if a < 4 { ((v - (hi + lo) / 2.0) / ((hi - lo) / 2.0)).clamp(-1.0, 1.0) } else { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) };
    }
    /// One event; the button that just went down, if it's that.
    pub fn handle(&mut self, e: &Event) -> Option<&'static str> {
        match e.kind {
            EV_KEY => { let b = name_of(e.code, self.vendor)?; self.btn.insert(b, e.value != 0); return Some(b).filter(|_| e.value == 1); }
            EV_ABS => self.set_axis(e.code, e.value),
            // The kernel threw some away (this program was held up): everything asked again, or a button could stay down.
            EV_SYN if e.code == 3 => {
                self.btn.clear();
                for c in self.dev.held() { if let Some(b) = name_of(c, self.vendor) { self.btn.insert(b, true); } }
                for c in self.info.keys().copied().collect::<Vec<_>>() { if let Ok(a) = self.dev.abs(c) { self.set_axis(c, a.value); } }
            }
            _ => {}
        }
        None
    }
    pub fn is_down(&self, b: &str) -> bool { self.btn.get(b) == Some(&true) }
    /// What's held, without Guide (that's Hearth's) and the triggers.
    pub fn held(&self) -> impl Iterator<Item = String> + '_ { self.btn.iter().filter(|(b, d)| **d && !["guide", "lt", "rt"].contains(b)).map(|(b, _)| b.to_string()) }
    pub fn stick(&self, i: usize) -> f64 { self.axes[i] }
    pub fn trigger(&self, i: usize) -> f64 { if self.is_down(["lt", "rt"][i]) { 1.0 } else { self.axes[4 + i] } }
    pub fn grab(&mut self, on: bool) {
        if on == self.grabbed { return; }
        if self.dev.grab(on).is_err() && on { self.busy = true; return; }
        self.grabbed = on;
        if on { self.busy = false; }
    }
}

/// A controller's motion sensors: turning speeds on RX, RY and RZ, in units a degree a second.
pub struct Motion { pub dev: Device, res: [f64; 3], pub rate: [f64; 3] }
impl Motion {
    pub fn is(d: &Device) -> bool { let a = d.codes(EV_ABS); d.is_accelerometer() && (ABS_RX..=ABS_RZ).all(|c| a.contains(&c)) }
    pub fn new(dev: Device) -> Motion {
        let res = [0, 1, 2].map(|i| dev.abs(ABS_RX + i).map(|a| a.resolution).ok().filter(|r| *r != 0).unwrap_or(1024) as f64);
        Motion { dev, res, rate: [0.0; 3] }
    }
    pub fn handle(&mut self, e: &Event) {
        if e.kind == EV_ABS && (ABS_RX..=ABS_RZ).contains(&e.code) { let i = (e.code - ABS_RX) as usize; self.rate[i] = e.value as f64 / self.res[i]; }
    }
}

/// Which device a node is now: node numbers are handed out again, the input device behind it and the node's inode aren't.
pub fn node_id(p: &Path) -> (Option<PathBuf>, Option<u64>) {
    use std::os::unix::fs::MetadataExt;
    (std::fs::canonicalize(Path::new("/sys/class/input").join(p.file_name().unwrap_or_default()).join("device")).ok(), std::fs::metadata(p).ok().map(|m| m.ino()))
}
