//! Controllers (boards "Playing", "Games" and "Handheld"): Hearth Pilot's own virtual Xbox controller (a uinput pad
//! the game sees as a normal one), saved moves that replay exactly with no AI ("Teach it a move" records your own
//! controller), and the person's controllers watched for View + Guide (talk), Guide + B (take over) and any touch
//! while it plays (you have it back at once). Controllers are the person's own to read (Hearth's udev rule gives the
//! signed-in user their joysticks); nothing is grabbed, so the game keeps seeing your pad too.

use serde_json::{json, Value};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
pub const BTN_A: u16 = 0x130;
pub const BTN_B: u16 = 0x131;
pub const BTN_X: u16 = 0x133;
pub const BTN_Y: u16 = 0x134;
pub const BTN_LB: u16 = 0x136;
pub const BTN_RB: u16 = 0x137;
pub const BTN_VIEW: u16 = 0x13a;
pub const BTN_MENU: u16 = 0x13b;
pub const BTN_GUIDE: u16 = 0x13c;
pub const BTN_LS: u16 = 0x13d;
pub const BTN_RS: u16 = 0x13e;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const ABS_Z: u16 = 2;
const ABS_RX: u16 = 3;
const ABS_RY: u16 = 4;
const ABS_RZ: u16 = 5;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;
const UI_DEV_CREATE: u64 = 0x5501;
const UI_DEV_DESTROY: u64 = 0x5502;
const UI_DEV_SETUP: u64 = 0x405c_5503;
const UI_ABS_SETUP: u64 = 0x401c_5504;
const UI_SET_EVBIT: u64 = 0x4004_5564;
const UI_SET_KEYBIT: u64 = 0x4004_5565;
const UI_SET_ABSBIT: u64 = 0x4004_5567;
pub const NAME: &str = "Hearth Pilot pad";

/// What the pad is doing at one moment (shown live on the board's "What it's pressing").
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct State {
    /// buttons held, by their code
    pub held: [bool; 16],
    /// left stick, -1 to 1
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub lt: f32,
    pub rt: f32,
    pub dx: i32,
    pub dy: i32,
}

const BUTTONS: [(u16, &str); 11] = [(BTN_A, "A"), (BTN_B, "B"), (BTN_X, "X"), (BTN_Y, "Y"), (BTN_LB, "LB"), (BTN_RB, "RB"), (BTN_VIEW, "View"), (BTN_MENU, "Menu"), (BTN_GUIDE, "Guide"), (BTN_LS, "LS"), (BTN_RS, "RS")];

fn slot(code: u16) -> Option<usize> {
    BUTTONS.iter().position(|(c, _)| *c == code)
}

impl State {
    pub fn is(&self, code: u16) -> bool {
        slot(code).map(|i| self.held[i]).unwrap_or(false)
    }
    pub fn set(&mut self, code: u16, on: bool) {
        if let Some(i) = slot(code) {
            self.held[i] = on;
        }
    }
    /// "Left stick right + A (jump)" style words for what's held.
    pub fn words(&self) -> String {
        let mut w = Vec::new();
        let dir = |x: f32, y: f32| match (x > 0.4, x < -0.4, y > 0.4, y < -0.4) {
            (true, _, _, true) => "up-right",
            (true, _, true, _) => "down-right",
            (_, true, _, true) => "up-left",
            (_, true, true, _) => "down-left",
            (true, ..) => "right",
            (_, true, ..) => "left",
            (_, _, true, _) => "down",
            (_, _, _, true) => "up",
            _ => "",
        };
        let l = dir(self.lx, self.ly);
        if !l.is_empty() {
            w.push(format!("Left stick {l}"));
        }
        let r = dir(self.rx, self.ry);
        if !r.is_empty() {
            w.push(format!("Right stick {r}"));
        }
        for (i, (_, n)) in BUTTONS.iter().enumerate() {
            if self.held[i] {
                w.push(n.to_string());
            }
        }
        if self.rt > 0.5 {
            w.push("RT".into());
        }
        if self.lt > 0.5 {
            w.push("LT".into());
        }
        if w.is_empty() { "Nothing held".into() } else { w.join(" + ") }
    }
}

/// "A+right", "LB+left stick up-left", "RT", "dpad down" as a pad state.
pub fn read_chord(text: &str) -> Result<State, String> {
    let mut s = State::default();
    for part in text.split('+').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()) {
        let p = part.trim_start_matches("left stick ").trim_start_matches("stick ").to_string();
        match p.as_str() {
            "a" => s.set(BTN_A, true),
            "b" => s.set(BTN_B, true),
            "x" => s.set(BTN_X, true),
            "y" => s.set(BTN_Y, true),
            "lb" => s.set(BTN_LB, true),
            "rb" => s.set(BTN_RB, true),
            "view" | "back" | "select" => s.set(BTN_VIEW, true),
            "menu" | "start" => s.set(BTN_MENU, true),
            "ls" => s.set(BTN_LS, true),
            "rs" => s.set(BTN_RS, true),
            "lt" => s.lt = 1.0,
            "rt" => s.rt = 1.0,
            "right" => s.lx = 1.0,
            "left" => s.lx = -1.0,
            "up" => s.ly = -1.0,
            "down" => s.ly = 1.0,
            "up-right" => (s.lx, s.ly) = (0.7, -0.7),
            "up-left" => (s.lx, s.ly) = (-0.7, -0.7),
            "down-right" => (s.lx, s.ly) = (0.7, 0.7),
            "down-left" => (s.lx, s.ly) = (-0.7, 0.7),
            "dpad up" => s.dy = -1,
            "dpad down" => s.dy = 1,
            "dpad left" => s.dx = -1,
            "dpad right" => s.dx = 1,
            "right stick right" => s.rx = 1.0,
            "right stick left" => s.rx = -1.0,
            "right stick up" => s.ry = -1.0,
            "right stick down" => s.ry = 1.0,
            "guide" => return Err("Hearth Pilot doesn't press Guide (it opens Steam's menu)".into()),
            other => return Err(format!("\u{201c}{other}\u{201d} isn't a controller button")),
        }
    }
    Ok(s)
}

#[repr(C)]
struct Setup {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
    name: [u8; 80],
    ff_effects_max: u32,
}
#[repr(C)]
struct AbsSetup {
    code: u16,
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

/// The virtual controller. It goes away when this is dropped.
pub struct Pad {
    fd: i32,
    pub now: State,
}

fn event(kind: u16, code: u16, value: i32) -> [u8; 24] {
    let mut b = [0u8; 24];
    b[16..18].copy_from_slice(&kind.to_ne_bytes());
    b[18..20].copy_from_slice(&code.to_ne_bytes());
    b[20..24].copy_from_slice(&value.to_ne_bytes());
    b
}

impl Pad {
    pub fn open() -> Result<Pad, String> {
        let path = std::ffi::CString::new("/dev/uinput").map_err(|e| e.to_string())?;
        // SAFETY: plain system calls on a file this function opens and owns; every struct handed to the kernel is laid
        // out as the kernel's own and lives until the call returns.
        let fd = unsafe { libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_NONBLOCK) };
        if fd < 0 {
            return Err(format!("The virtual controller couldn't be made (/dev/uinput: {}).", std::io::Error::last_os_error()));
        }
        let ok = |r: i32| if r < 0 { Err(format!("The virtual controller couldn't be made: {}", std::io::Error::last_os_error())) } else { Ok(()) };
        let made = (|| -> Result<(), String> {
            // SAFETY: as above.
            unsafe {
                for e in [EV_KEY, EV_ABS, EV_SYN] {
                    ok(libc::ioctl(fd, UI_SET_EVBIT as _, e as libc::c_int))?;
                }
                for (k, _) in BUTTONS {
                    ok(libc::ioctl(fd, UI_SET_KEYBIT as _, k as libc::c_int))?;
                }
                for (a, lo, hi) in [(ABS_X, -32768, 32767), (ABS_Y, -32768, 32767), (ABS_RX, -32768, 32767), (ABS_RY, -32768, 32767), (ABS_Z, 0, 255), (ABS_RZ, 0, 255), (ABS_HAT0X, -1, 1), (ABS_HAT0Y, -1, 1)] {
                    ok(libc::ioctl(fd, UI_SET_ABSBIT as _, a as libc::c_int))?;
                    let s = AbsSetup { code: a, value: 0, minimum: lo, maximum: hi, fuzz: if hi > 255 { 16 } else { 0 }, flat: if hi > 255 { 128 } else { 0 }, resolution: 0 };
                    ok(libc::ioctl(fd, UI_ABS_SETUP as _, &s as *const AbsSetup))?;
                }
                // the Xbox 360 pad's own numbers, so games and Steam know its layout
                let mut s = Setup { bustype: 0x03, vendor: 0x045e, product: 0x028e, version: 0x0110, name: [0; 80], ff_effects_max: 0 };
                s.name[..NAME.len()].copy_from_slice(NAME.as_bytes());
                ok(libc::ioctl(fd, UI_DEV_SETUP as _, &s as *const Setup))?;
                ok(libc::ioctl(fd, UI_DEV_CREATE as _))
            }
        })();
        if let Err(e) = made {
            // SAFETY: closes the file opened above, once.
            unsafe { libc::close(fd) };
            return Err(e);
        }
        std::thread::sleep(Duration::from_millis(400));
        Ok(Pad { fd, now: State::default() })
    }

    fn write(&self, kind: u16, code: u16, value: i32) {
        let b = event(kind, code, value);
        // SAFETY: writes 24 bytes from a buffer that is 24 bytes long to a file this struct owns.
        unsafe {
            libc::write(self.fd, b.as_ptr() as *const libc::c_void, b.len());
        }
    }

    /// Holds exactly this (everything else let go).
    pub fn put(&mut self, s: &State) {
        for (i, (code, _)) in BUTTONS.iter().enumerate() {
            if self.now.held[i] != s.held[i] {
                self.write(EV_KEY, *code, s.held[i] as i32);
            }
        }
        let ax = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0) as i32;
        let tr = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as i32;
        for (code, v) in [(ABS_X, ax(s.lx)), (ABS_Y, ax(s.ly)), (ABS_RX, ax(s.rx)), (ABS_RY, ax(s.ry)), (ABS_Z, tr(s.lt)), (ABS_RZ, tr(s.rt)), (ABS_HAT0X, s.dx.clamp(-1, 1)), (ABS_HAT0Y, s.dy.clamp(-1, 1))] {
            self.write(EV_ABS, code, v);
        }
        self.write(EV_SYN, 0, 0);
        self.now = *s;
    }

    pub fn release(&mut self) {
        self.put(&State::default());
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        if self.fd >= 0 {
            self.release();
            // SAFETY: the file is this struct's own and is closed exactly once.
            unsafe {
                libc::ioctl(self.fd, UI_DEV_DESTROY as _);
                libc::close(self.fd);
            }
        }
    }
}

/// A saved move: what was held, and for how long, one frame after another.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Move {
    pub name: String,
    pub game: String,
    pub frames: Vec<(u64, State)>,
}

pub fn moves_file() -> std::path::PathBuf {
    crate::voice::home().join("moves.json")
}

fn state_json(s: &State) -> Value {
    let held: Vec<&str> = BUTTONS.iter().enumerate().filter(|(i, _)| s.held[*i]).map(|(_, (_, n))| *n).collect();
    json!({"held": held, "l": [s.lx, s.ly], "r": [s.rx, s.ry], "t": [s.lt, s.rt], "d": [s.dx, s.dy]})
}

fn state_from(v: &Value) -> State {
    let mut s = State::default();
    for n in v["held"].as_array().cloned().unwrap_or_default() {
        if let Some((c, _)) = BUTTONS.iter().find(|(_, b)| Some(*b) == n.as_str()) {
            s.set(*c, true);
        }
    }
    let f = |a: &str, i: usize| v[a][i].as_f64().unwrap_or(0.0) as f32;
    (s.lx, s.ly, s.rx, s.ry, s.lt, s.rt) = (f("l", 0), f("l", 1), f("r", 0), f("r", 1), f("t", 0), f("t", 1));
    (s.dx, s.dy) = (v["d"][0].as_i64().unwrap_or(0) as i32, v["d"][1].as_i64().unwrap_or(0) as i32);
    s
}

pub fn load_moves() -> Vec<Move> {
    let v = hearth_ui::settings_file::read_json(&moves_file());
    v["moves"].as_array().cloned().unwrap_or_default().iter().map(|m| Move {
        name: m["name"].as_str().unwrap_or("").into(),
        game: m["game"].as_str().unwrap_or("").into(),
        frames: m["frames"].as_array().cloned().unwrap_or_default().iter().map(|f| (f["ms"].as_u64().unwrap_or(16), state_from(f))).collect(),
    }).collect()
}

pub fn save_move(m: &Move) -> Result<(), String> {
    let f = moves_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let one = json!({"name": m.name, "game": m.game, "frames": m.frames.iter().map(|(ms, s)| { let mut v = state_json(s); v["ms"] = json!(ms); v }).collect::<Vec<_>>()});
    hearth_ui::settings_file::update_json(&f, |map| {
        let mut all: Vec<Value> = map.get("moves").and_then(Value::as_array).cloned().unwrap_or_default();
        all.retain(|x| !(x["name"] == one["name"] && x["game"] == one["game"]));
        all.push(one);
        map.insert("moves".into(), Value::Array(all));
    })
    .map(|_| ())
    .map_err(|e| format!("The move couldn't be saved: {e}"))
}

/// Plays a move `times` times, exactly, unless `stop` is set.
pub fn replay(pad: &mut Pad, m: &Move, times: u32, stop: &AtomicBool, live: &dyn Fn(&State)) {
    for _ in 0..times.max(1) {
        for (ms, s) in &m.frames {
            if stop.load(Ordering::SeqCst) {
                pad.release();
                return;
            }
            pad.put(s);
            live(s);
            std::thread::sleep(Duration::from_millis((*ms).clamp(1, 5000)));
        }
    }
    pad.release();
    live(&State::default());
}

/// The person's real controllers: event files of joysticks that aren't Hearth Pilot's own pad.
pub fn controllers() -> Vec<std::path::PathBuf> {
    let text = std::fs::read_to_string("/proc/bus/input/devices").unwrap_or_default();
    let mut out = Vec::new();
    for block in text.split("\n\n") {
        if block.contains(NAME) {
            continue;
        }
        let handlers = block.lines().find(|l| l.starts_with("H: Handlers=")).unwrap_or("");
        if !handlers.split_whitespace().any(|h| h.starts_with("js")) {
            continue;
        }
        if let Some(ev) = handlers.split_whitespace().find(|h| h.starts_with("event")) {
            out.push(std::path::PathBuf::from(format!("/dev/input/{ev}")));
        }
    }
    out
}

/// What the person's controllers do: a button (code, down) or any stick move (code 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    Button(u16, bool),
    Stick(u16, i32),
}

/// Reads one raw input event (24 bytes) into a touch, if it's a button or an axis.
pub fn touch_of(b: &[u8; 24]) -> Option<Touch> {
    let kind = u16::from_ne_bytes([b[16], b[17]]);
    let code = u16::from_ne_bytes([b[18], b[19]]);
    let value = i32::from_ne_bytes([b[20], b[21], b[22], b[23]]);
    match kind {
        EV_KEY if value != 2 => Some(Touch::Button(code, value == 1)),
        EV_ABS => Some(Touch::Stick(code, value)),
        _ => None,
    }
}

/// Watches every real controller (new ones too, every few seconds) and hands each touch to `on`, with which
/// controller it came from. Runs until `quit` is set.
pub fn watch(quit: Arc<AtomicBool>, on: Arc<dyn Fn(usize, Touch) + Send + Sync>) {
    std::thread::Builder::new()
        .name("pilot-pads".into())
        .spawn(move || {
            let mut open: Vec<std::path::PathBuf> = Vec::new();
            while !quit.load(Ordering::SeqCst) {
                for (n, p) in controllers().into_iter().enumerate() {
                    if open.contains(&p) {
                        continue;
                    }
                    let Ok(mut f) = std::fs::File::open(&p) else { continue };
                    open.push(p.clone());
                    let (on, quit) = (on.clone(), quit.clone());
                    let _ = std::thread::Builder::new().name("pilot-pad".into()).spawn(move || {
                        let mut b = [0u8; 24];
                        while !quit.load(Ordering::SeqCst) && f.read_exact(&mut b).is_ok() {
                            if let Some(t) = touch_of(&b) {
                                on(n, t);
                            }
                        }
                    });
                }
                open.retain(|p| p.exists());
                std::thread::sleep(Duration::from_secs(3));
            }
        })
        .ok();
}

/// Turns raw touches into the person's own moves while recording ("Teach it a move"): button and stick changes, with
/// the time between them.
pub struct Recorder {
    pub started: Instant,
    last: Instant,
    now: State,
    pub frames: Vec<(u64, State)>,
}

impl Default for Recorder {
    fn default() -> Self {
        Recorder { started: Instant::now(), last: Instant::now(), now: State::default(), frames: Vec::new() }
    }
}

impl Recorder {
    pub fn take(&mut self, t: Touch) {
        let mut s = self.now;
        let norm = |v: i32| (v as f32 / 32767.0).clamp(-1.0, 1.0);
        match t {
            Touch::Button(c, down) => s.set(c, down),
            Touch::Stick(ABS_X, v) => s.lx = norm(v),
            Touch::Stick(ABS_Y, v) => s.ly = norm(v),
            Touch::Stick(ABS_RX, v) => s.rx = norm(v),
            Touch::Stick(ABS_RY, v) => s.ry = norm(v),
            Touch::Stick(ABS_Z, v) => s.lt = v as f32 / 255.0,
            Touch::Stick(ABS_RZ, v) => s.rt = v as f32 / 255.0,
            Touch::Stick(ABS_HAT0X, v) => s.dx = v.signum(),
            Touch::Stick(ABS_HAT0Y, v) => s.dy = v.signum(),
            _ => return,
        }
        // small stick wobbles aren't a move
        let moved = (s.lx - self.now.lx).abs() > 0.08 || (s.ly - self.now.ly).abs() > 0.08 || (s.rx - self.now.rx).abs() > 0.08 || (s.ry - self.now.ry).abs() > 0.08;
        if s.held != self.now.held || moved || s.dx != self.now.dx || s.dy != self.now.dy || (s.lt - self.now.lt).abs() > 0.2 || (s.rt - self.now.rt).abs() > 0.2 {
            let ms = self.last.elapsed().as_millis() as u64;
            if let Some(last) = self.frames.last_mut() {
                last.0 = ms.max(1);
            }
            self.frames.push((16, s));
            self.last = Instant::now();
            self.now = s;
        }
    }
}

/// A touch that means the person is playing (not a resting stick's small drift).
pub fn is_real_touch(t: Touch) -> bool {
    match t {
        Touch::Button(_, down) => down,
        Touch::Stick(ABS_Z | ABS_RZ, v) => v > 100,
        Touch::Stick(ABS_HAT0X | ABS_HAT0Y, v) => v != 0,
        Touch::Stick(_, v) => v.abs() > 12000,
    }
}

/// The chords the bar listens for on the person's own controller.
pub fn is_talk_chord(s: &State) -> bool {
    s.is(BTN_VIEW) && s.is(BTN_GUIDE)
}
pub fn is_take_over(s: &State) -> bool {
    s.is(BTN_GUIDE) && s.is(BTN_B)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_read_and_read_back_in_words() {
        let s = read_chord("right + A").unwrap();
        assert_eq!(s.words(), "Left stick right + A");
        assert!(read_chord("guide").is_err());
        assert!(read_chord("jump").unwrap_err().contains("isn't a controller button"));
        assert_eq!(State::default().words(), "Nothing held");
    }

    #[test]
    fn raw_events_become_touches() {
        let b = event(EV_KEY, BTN_A, 1);
        assert_eq!(touch_of(&b), Some(Touch::Button(BTN_A, true)));
        assert_eq!(touch_of(&event(EV_KEY, BTN_A, 2)), None, "a repeat isn't a new press");
        assert_eq!(touch_of(&event(EV_SYN, 0, 0)), None);
    }

    #[test]
    fn a_taught_move_keeps_its_timing_and_skips_wobbles() {
        let mut r = Recorder::default();
        r.take(Touch::Stick(ABS_X, 100));
        assert!(r.frames.is_empty(), "a wobble isn't a move");
        r.take(Touch::Button(BTN_A, true));
        std::thread::sleep(Duration::from_millis(30));
        r.take(Touch::Button(BTN_A, false));
        assert_eq!(r.frames.len(), 2);
        assert!(r.frames[0].0 >= 25);
        assert!(r.frames[0].1.is(BTN_A) && !r.frames[1].1.is(BTN_A));
        assert_eq!(state_from(&state_json(&r.frames[0].1)), r.frames[0].1);
    }

    #[test]
    fn resting_sticks_dont_take_over() {
        assert!(!is_real_touch(Touch::Stick(ABS_X, 900)));
        assert!(is_real_touch(Touch::Stick(ABS_X, -30000)));
        assert!(is_real_touch(Touch::Button(BTN_B, true)) && !is_real_touch(Touch::Button(BTN_B, false)));
        assert!(!is_real_touch(Touch::Stick(ABS_RZ, 20)));
    }

    #[test]
    fn the_chords() {
        let mut s = State::default();
        s.set(BTN_VIEW, true);
        s.set(BTN_GUIDE, true);
        assert!(is_talk_chord(&s) && !is_take_over(&s));
    }
}
