//! What the controller does, without any device code (so it can be tested): the same rules and timings as the Python
//! hearth-pad's Pad, for Mantel, --standalone and --game. test/test_pad.py plays the same presses into both.

use super::note;
use super::owners::*;
use crate::common::{monotonic, py_round, value::*};
use serde_json::{json, Value};

const RADIAL_ITEMS: i64 = 8;
pub const DEAD: f64 = 0.14;
const POINTER_SPEED: f64 = 1500.0;   // px/s at full tilt
const PRECISE: f64 = 0.3;
const SCROLL_SPEED: f64 = 16.0;      // wheel notches/s at full tilt
const ALT_HOLD: f64 = 0.9;           // s the window switcher stays open after the last LB/RB
const MENU_HOLD: f64 = 0.8;          // s ☰ held on its own: Build anything's editor
const HELP_TAP: f64 = 0.45;          // View shorter than this, and not used with another button, is a tap
const CLICK_SETTLE: f64 = 0.2;       // s the pointer holds still after a click goes down, so a tap clicks where it points
const KEYS_TTL_MAX: f64 = 120.0;     // s: the longest a keys {on, ttl} is believed without being said again
const OVERLAY_HOLD: f64 = 0.12;      // s MangoHud's keys are held: it looks at the keyboard once a frame
const LONG_AGO: f64 = -1e9;

pub const BUTTONS: [&str; 17] = ["a", "b", "x", "y", "lb", "rb", "lt", "rt", "view", "menu", "guide", "l3", "r3", "up", "down", "left", "right"];
const LEFT: usize = 0;
const RIGHT: usize = 1;
const MIDDLE: usize = 2;
const CLICKS: [&str; 3] = ["BTN_LEFT", "BTN_RIGHT", "BTN_MIDDLE"];

fn arrow(b: &str) -> Option<&'static str> {
    match b { "up" => Some("KEY_UP"), "down" => Some("KEY_DOWN"), "left" => Some("KEY_LEFT"), "right" => Some("KEY_RIGHT"), _ => None }
}
fn special(k: &str) -> Option<&'static str> {
    Some(match k {
        "space" => "KEY_SPACE", "bksp" => "KEY_BACKSPACE", "tab" => "KEY_TAB", "enter" => "KEY_ENTER", "esc" => "KEY_ESC", "up" => "KEY_UP",
        "down" => "KEY_DOWN", "left" => "KEY_LEFT", "right" => "KEY_RIGHT", "home" => "KEY_HOME", "end" => "KEY_END", _ => return None,
    })
}
fn modifiers(v: &Value) -> Vec<&'static str> {
    v.as_array().into_iter().flatten().filter_map(|m| match m.as_str()? {
        "ctrl" => Some("KEY_LEFTCTRL"), "alt" => Some("KEY_LEFTALT"), "shift" => Some("KEY_LEFTSHIFT"), _ => None,
    }).collect()
}

/// Stick → speed: nothing inside the dead zone, then a smooth ramp.
fn curve(v: f64) -> f64 {
    let m = v.abs();
    if m < DEAD { return 0.0; }
    let f = (m - DEAD) / (1.0 - DEAD);
    (f * f).copysign(v)
}

/// The keys of MangoHud's toggle_hud (its default Shift_R+F12), from MangoHud.conf as Hearth Overlay writes it.
fn mangohud_keys() -> Vec<&'static str> {
    let base = std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(|| crate::common::files::home().join(".config"));
    let t = std::fs::read(base.join("MangoHud/MangoHud.conf")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let want = t.lines().filter_map(|l| l.trim().split_once('=')).filter(|(k, v)| k.trim() == "toggle_hud" && !v.trim().is_empty())
        .map(|(_, v)| v.trim()).last().unwrap_or("Shift_R+F12");
    let key = |k: &str| match k {
        "Shift_R" => Some("KEY_RIGHTSHIFT"), "Shift_L" => Some("KEY_LEFTSHIFT"), "Control_R" => Some("KEY_RIGHTCTRL"), "Control_L" => Some("KEY_LEFTCTRL"),
        "Alt_L" => Some("KEY_LEFTALT"), "Alt_R" => Some("KEY_RIGHTALT"), "Super_L" => Some("KEY_LEFTMETA"),
        k if k.len() == 1 => k.chars().next().filter(char::is_ascii_alphanumeric).and_then(crate::common::keys::of_char).map(|k| k.0),
        k => ["KEY_F1", "KEY_F2", "KEY_F3", "KEY_F4", "KEY_F5", "KEY_F6", "KEY_F7", "KEY_F8", "KEY_F9", "KEY_F10", "KEY_F11", "KEY_F12"].into_iter().find(|f| f[4..] == *k),
    };
    want.split('+').map(|k| key(k.trim())).collect::<Option<Vec<_>>>().unwrap_or_else(|| vec!["KEY_RIGHTSHIFT", "KEY_F12"])
}

/// Where the presses go: the virtual mouse and keyboard, or a test's list.
pub trait Out {
    fn move_by(&mut self, dx: i32, dy: i32);
    fn wheel(&mut self, v: i32, h: i32);
    fn press(&mut self, key: &'static str, down: bool);
    /// A line for whoever draws the menus.
    fn send(&mut self, v: Value);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Desk, Radial, Osk }

pub struct Pad {
    pub out: Box<dyn Out>,
    pub owners: Option<Owners>,       // None: never stand aside (Game Mode)
    game: bool,                       // --game: Game Mode's controller mouse, nothing else
    pub front: String,                // the window in front (its app id)
    title: String,
    fullscreen: bool,
    pub owner: String,                // that window when it has the controller
    pub owner_mouse: bool,            // Guide + R3: the pointer there anyway
    game_why: &'static str,
    game_checked: f64,
    pub done: bool,                   // --game: turned off with View + Menu
    pub mode: Mode,
    pub fs_pause: bool,
    pub user_off: bool,
    locked: bool,
    pub keys_ctx: bool,
    pub keys_why: String,
    firehold: bool,
    fh_stick: (Option<&'static str>, f64),
    keys_until: f64,
    pointer_at: f64,
    nav_at: f64,
    click_at: f64,
    last_input: f64,
    used_sent: Option<f64>,
    pub clicks: u32,
    pub moved: u64,
    pub rumble: Option<(f64, i64)>,   // asked for, done by the main loop (it has the controllers)
    sticks: [f64; 4],
    held: Vec<(&'static str, f64)>,   // button, since when
    clicking: [Vec<&'static str>; 3], // the buttons that hold each mouse button down
    keys_down: Vec<&'static str>,
    alt_until: f64,
    view_used: bool,
    view_at: Option<f64>,
    precise: bool,
    pub speed: f64,
    guide_from: Option<Mode>,
    menu_hold_sent: Option<f64>,
    overlay_up: Option<(f64, Vec<&'static str>)>,
    sel: i64,
    radial_n: i64,
    radial_deep: bool,
    radial_values: bool,
    radial_a: f64,
    radial_turn: f64,
    osk_split: bool,
    osk_axes: [f64; 4],
    osk_axes_at: f64,
    acc: [f64; 4],
}

impl Pad {
    pub fn new(out: Box<dyn Out>, game: bool, owners: Option<Owners>) -> Pad {
        Pad {
            out, owners, game, front: String::new(), title: String::new(), fullscreen: false, owner: String::new(), owner_mouse: false, game_why: "",
            game_checked: LONG_AGO, done: false, mode: Mode::Desk, fs_pause: false, user_off: false, locked: false, keys_ctx: false,
            keys_why: String::new(), firehold: false, fh_stick: (None, 0.0), keys_until: 0.0, pointer_at: LONG_AGO, nav_at: LONG_AGO,
            click_at: LONG_AGO, last_input: LONG_AGO, used_sent: None, clicks: 0, moved: 0, rumble: None, sticks: [0.0; 4], held: Vec::new(),
            clicking: Default::default(), keys_down: Vec::new(), alt_until: 0.0, view_used: false, view_at: None, precise: false, speed: 1.0,
            guide_from: None, menu_hold_sent: None, overlay_up: None, sel: -1, radial_n: RADIAL_ITEMS, radial_deep: false, radial_values: false,
            radial_a: 0.0, radial_turn: 0.0, osk_split: false, osk_axes: [0.0; 4], osk_axes_at: 0.0, acc: [0.0; 4],
        }
    }

    pub fn paused(&self) -> bool { self.fs_pause || self.user_off }
    /// The app in front has the controller: no pointer, clicks or keys from here. Not while a Hearth menu has the keys.
    pub fn owned(&self) -> bool { !self.owner.is_empty() && !self.owner_mouse && !self.keys_ctx }
    fn is_held(&self, b: &str) -> bool { self.held.iter().any(|h| h.0 == b) }

    /// When something must happen by itself next, so the main loop needn't look before (None: nothing).
    pub fn next_due(&self) -> Option<f64> {
        let mut t = Vec::new();
        if self.alt_until > 0.0 { t.push(self.alt_until); }
        if self.keys_ctx && self.keys_until > 0.0 { t.push(self.keys_until); }
        if let Some((at, _)) = &self.overlay_up { t.push(*at); }
        if self.owners.is_some() && !self.front.is_empty() { t.push(self.game_checked + 2.0); }
        if self.mode == Mode::Osk && self.osk_moved() { t.push(self.osk_axes_at + 0.03); }   // the stick's last bit back to the middle
        t.into_iter().reduce(f64::min)
    }

    fn osk_sticks(&self) -> [f64; 4] { let [lx, ly, ..] = self.sticks; if self.osk_split { self.sticks } else { [lx, ly, 0.0, 0.0] } }
    fn osk_moved(&self) -> bool { self.osk_sticks().iter().zip(&self.osk_axes).any(|(a, b)| (a - b).abs() > 0.04) }

    // ------------------------------------------------------------------ who has the controller
    pub fn set_front(&mut self, app: String, title: Option<String>, fullscreen: Option<bool>) {
        if app != self.front { self.owner_mouse = false; }
        self.front = app.clone();
        if let Some(t) = title { self.title = t; }
        if let Some(f) = fullscreen { self.fullscreen = f; }
        let stands = self.owners.is_some() && !self.game && !app.is_empty();
        let why = if stands { game_reason(&app, self.fullscreen) } else { "" };
        let said = if self.title.is_empty() { String::new() } else { format!(" [{}]", self.title.chars().take(60).collect::<String>()) };
        if why != self.game_why {
            self.game_why = why;
            if !why.is_empty() {
                note(&format!("controller: {} in front is {why}: Hearth's controller controls are off, the game has it (Guide: Hearth menu, Menu + R3: Hearth Overlay){said}", repr(&app)));
            }
            write_game_front(why, &app);
            self.out.send(json!({"t": "game", "on": !why.is_empty(), "app": if why.is_empty() { "" } else { app.as_str() }, "why": why}));
        }
        let owns = stands && (!why.is_empty() || self.owners.as_mut().is_some_and(|o| o.owns(&app, monotonic())));
        let owner = if owns { app.clone() } else { String::new() };
        if owner != self.owner {
            self.release_all();
            if !owner.is_empty() && why.is_empty() {
                note(&format!("controller: {} in front reads the controller itself: desktop controls off (Guide: Hearth menu, Guide + R3: pointer){said}", repr(&owner)));
            } else {
                note(&format!("controller: {} in front: desktop controls on", repr(if app.is_empty() { "the desktop" } else { &app })));
            }
            self.owner = owner;
            self.send_owner();
        }
    }
    /// Mods' games starting and ending change what the window in front is: looked at every 2 s.
    fn recheck_game(&mut self, now: f64) {
        if self.owners.is_none() || self.game || now - self.game_checked < 2.0 { return; }
        self.game_checked = now;
        if !self.front.is_empty() { self.set_front(self.front.clone(), None, None); }
    }
    fn send_owner(&mut self) { self.out.send(json!({"t": "owner", "app": self.owner, "mouse": self.owner_mouse})); }
    /// Guide + R3 over a controller app: the pointer there, on / off.
    fn pad_mouse(&mut self) {
        if self.owner.is_empty() { return; }
        self.release_all();
        self.owner_mouse = !self.owner_mouse;
        note(&format!("controller: pointer in {} {}", repr(&self.owner), if self.owner_mouse { "on (Guide + R3)" } else { "off: the app has the controller again" }));
        self.out.send(json!({"t": "toast", "text": format!("Controller mouse in this app: {}", if self.owner_mouse { "on (Guide + R3 to give it back)" } else { "off" })}));
        self.send_owner();
    }

    // ------------------------------------------------------------------ presses going out
    fn tap(&mut self, keys: &[&'static str]) {
        for k in keys { self.out.press(k, true); }
        for k in keys.iter().rev() { self.out.press(k, false); }
    }
    fn mouse(&mut self, b: usize, src: &'static str, down: bool, now: f64) {
        let s = &mut self.clicking[b];
        let was = !s.is_empty();
        if !down { s.retain(|x| *x != src); } else if !s.contains(&src) { s.push(src); }
        let is = !s.is_empty();
        if is == was { return; }
        if is {
            // The pointer holds still for a moment (tick), so press and release land on the same spot.
            self.click_at = now;
            self.clicks += 1;
            self.acc[0] = 0.0;
            self.acc[1] = 0.0;
        }
        self.out.press(CLICKS[b], is);
    }
    fn hold_key(&mut self, key: &'static str, down: bool) {
        if down == self.keys_down.contains(&key) { return; }
        if down { self.keys_down.push(key); } else { self.keys_down.retain(|k| *k != key); }
        self.out.press(key, down);
    }
    pub fn release_all(&mut self) {
        for b in [LEFT, RIGHT, MIDDLE] {
            if !self.clicking[b].is_empty() { self.clicking[b].clear(); self.out.press(CLICKS[b], false); }
        }
        for k in std::mem::take(&mut self.keys_down) { self.out.press(k, false); }
        if self.alt_until > 0.0 { self.alt_until = 0.0; self.out.press("KEY_LEFTALT", false); }
    }

    // ------------------------------------------------------------------ modes
    fn set_mode(&mut self, m: Mode) { if m != self.mode { self.release_all(); self.mode = m; } }
    fn want_osk(&mut self) { self.out.send(json!({"t": "osk", "open": true})); }
    fn open_osk(&mut self, split: bool) { self.set_mode(Mode::Osk); self.osk_split = split; self.osk_axes = [0.0; 4]; }
    fn close_osk(&mut self) { self.set_mode(Mode::Desk); self.osk_split = false; }
    fn open_radial(&mut self) {
        self.set_mode(Mode::Radial);
        self.sel = -1;
        self.radial_n = RADIAL_ITEMS;
        self.radial_a = 0.0;
        self.radial_turn = 0.0;
        self.out.send(json!({"t": "radial", "open": true, "sel": -1}));
    }
    fn close_radial(&mut self, pick: i64) { self.set_mode(Mode::Desk); self.out.send(json!({"t": "radial", "open": false, "pick": pick})); }
    fn radial_set(&mut self, sel: i64) { if sel != self.sel { self.sel = sel; self.out.send(json!({"t": "radial", "open": true, "sel": sel})); } }
    /// A menu or window that takes the keys is in front, or not. `ttl`: it ends by itself unless it's said again in time,
    /// so a lost "off" can never leave A stuck as Enter.
    fn set_keys(&mut self, on: bool, why: &Value, ttl: &Value, now: f64) {
        let ttl = number(ttl).unwrap_or(0.0);
        self.keys_until = if on && ttl > 0.0 { now + ttl.min(KEYS_TTL_MAX) } else { 0.0 };
        let why: String = text(why).chars().take(80).collect();
        if on != self.keys_ctx {
            self.release_all();
            self.keys_ctx = on;
            if on { self.nav_at = now; }   // a menu just opened: A picks its highlighted item until the pointer moves
            note(&format!("keys: {}{}", if on { "on (A is Enter, B Esc; RT / LT click; A clicks after the pointer moves)" } else { "off" },
                          if why.is_empty() { String::new() } else { format!(" [{why}]") }));
        }
        self.keys_why = if on { why } else { String::new() };
    }
    fn set_locked(&mut self, on: bool) {
        if on == self.locked { return; }
        self.release_all();
        if on { match self.mode { Mode::Radial => self.close_radial(-1), Mode::Osk => self.close_osk(), Mode::Desk => {} } }
        self.locked = on;
        note(if on { "locked: the controller is the lock screen's keys only" } else { "unlocked" });
    }
    /// Whether the controller is held from everything else now: while the screen is locked, and over a controller app while
    /// a Hearth menu, the keyboard or Guide + R3's pointer is up, so the app doesn't act on the same presses.
    pub fn wants_grab(&self) -> bool { self.locked || (!self.owner.is_empty() && (self.mode != Mode::Desk || self.owner_mouse)) }

    // ------------------------------------------------------------------ presses coming in
    pub fn button(&mut self, b: &'static str, down: bool, now: f64) {
        self.held.retain(|h| h.0 != b);
        if down {
            self.held.push((b, now));
            self.last_input = now;
            // Settings shows its controller look while the controller is what you use (at most once a second).
            if now - self.used_sent.unwrap_or(0.0) >= 1.0 { self.used_sent = Some(now); self.out.send(json!({"t": "used"})); }
        }
        if self.game { return self.game_button(b, down, now); }
        if self.locked { return self.locked_button(b, down); }
        if b == "r3" && down && self.is_held("menu") { return self.overlay_chord(now); }
        if b == "guide" {
            if !down { return; }
            self.guide_from = Some(self.mode);
            if self.firehold && self.mode != Mode::Radial { return self.out.send(json!({"t": "fhpad", "b": "guide", "down": true})); }
            return if self.mode == Mode::Radial { self.close_radial(-1) } else { self.open_radial() };
        }
        if b == "x" && down && self.is_held("guide") { return self.osk_chord(); }
        if b == "r3" && down && self.is_held("guide") && !self.owner.is_empty() {
            if self.mode == Mode::Radial { self.close_radial(-1); }
            self.guide_from = None;
            return self.pad_mouse();
        }
        if down && arrow(b).is_some() { self.nav_at = now; }
        if self.fh_keys() && self.mode == Mode::Desk { return self.out.send(json!({"t": "fhpad", "b": b, "down": down})); }
        match self.mode {
            Mode::Radial => return self.radial_button(b, down, now),
            Mode::Osk => return self.osk_button(b, down, now),
            Mode::Desk => {}
        }
        if self.paused() || self.owned() { return; }
        // Not while one of Mantel's menus has the keys over the app.
        if !self.keys_ctx || self.keys_why.starts_with("window: ") {
            match button_owner(&self.front, b) {
                Has::App if down => return,   // a release still ends what the helper began
                Has::Tabs => { if down { self.tabs(b); } return; }
                _ => {}
            }
        }
        if self.keys_ctx { self.keys_button(b, down, now) } else { self.desk_button(b, down, now) }
    }
    fn tabs(&mut self, b: &str) { self.tap(&["KEY_LEFTCTRL", if b == "rb" { "KEY_PAGEDOWN" } else { "KEY_PAGEUP" }]); }

    /// Firehold's Couch or the block editor has the keys: every button is its own.
    fn fh_keys(&self) -> bool { self.keys_ctx && (self.keys_why == "Firehold" || self.keys_why == "block editor") }
    /// The left stick moves its focus like the D-pad: a push, then again every 0.28 s while held.
    fn fh_stick_tick(&mut self, now: f64) {
        let [lx, ly, ..] = self.sticks;
        if lx.abs() <= 0.6 && ly.abs() <= 0.6 { self.fh_stick = (None, 0.0); return; }
        let d = if lx.abs() >= ly.abs() { if lx > 0.0 { "right" } else { "left" } } else if ly > 0.0 { "down" } else { "up" };
        if self.fh_stick.0 != Some(d) || now - self.fh_stick.1 >= 0.28 {
            self.out.send(json!({"t": "fhpad", "b": d, "down": true, "stick": true}));
            self.fh_stick = (Some(d), now);
        }
    }
    /// Menu (☰) + R3: Hearth Overlay shown or hidden (MangoHud's own keys; tick lets go).
    fn overlay_chord(&mut self, now: f64) {
        let keys = mangohud_keys();
        if self.overlay_up.as_ref().is_some_and(|o| o.1 != keys) { self.overlay_off(); }   // changed since: none stays down
        for k in &keys { self.out.press(k, true); }
        note(&format!("controller: Menu + R3, the overlay's keys {}", keys.join("+")));
        self.overlay_up = Some((now + OVERLAY_HOLD, keys));
    }
    fn overlay_off(&mut self) { if let Some((_, keys)) = self.overlay_up.take() { for k in keys.iter().rev() { self.out.press(k, false); } } }
    /// Guide + X: the on-screen keyboard. The menu Guide's press opened goes away again; the keyboard closes if it was open.
    fn osk_chord(&mut self) {
        let was_open = self.guide_from == Some(Mode::Osk) || self.mode == Mode::Osk;
        if self.mode == Mode::Radial { self.close_radial(-1); }
        self.out.send(json!({"t": "osk", "open": !was_open}));
        if was_open { self.close_osk(); }
        self.guide_from = None;
    }
    /// The lock screen: arrows, A Enter, B Esc, X Backspace, nothing else.
    fn locked_button(&mut self, b: &'static str, down: bool) {
        if let Some(k) = arrow(b) { return self.hold_key(k, down); }
        let k = match b { "a" => "KEY_ENTER", "b" => "KEY_ESC", "x" => "KEY_BACKSPACE", _ => return };
        if down { self.tap(&[k]); }
    }
    fn game_button(&mut self, b: &'static str, down: bool, now: f64) {
        if down && (b == "view" || b == "menu") && self.is_held("view") && self.is_held("menu") {
            self.release_all();
            self.done = true;
            return self.out.send(json!({"t": "mouse", "on": false}));
        }
        if self.paused() { return; }
        match b {
            "a" | "rt" => self.mouse(LEFT, b, down, now),
            "x" | "lt" => self.mouse(RIGHT, b, down, now),
            "l3" => self.mouse(MIDDLE, b, down, now),
            "b" if down => self.tap(&["KEY_ESC"]),
            "r3" if down => self.precise = !self.precise,
            _ => if let Some(k) = arrow(b) { self.hold_key(k, down) },
        }
    }
    fn radial_button(&mut self, b: &'static str, down: bool, now: f64) {
        let (n, deep) = (self.radial_n.max(1), self.radial_deep);
        // The ring with rings of its own decides what A, B, X, Y and LB / RB do. A held for 0.6 s is "hold".
        if deep && b == "a" {
            if down { self.radial_a = now; }
            else if self.sel >= 0 && self.radial_a != 0.0 {
                let held = now - self.radial_a >= 0.6;
                self.radial_a = 0.0;
                self.out.send(json!({"t": "radial", "open": true, "choose": self.sel, "hold": held}));
            }
            return;
        }
        if !down { return; }
        match b {
            "a" if self.sel >= 0 => self.close_radial(self.sel),
            "b" if deep => self.out.send(json!({"t": "radial", "open": true, "back": true})),
            "b" => self.close_radial(-1),
            "x" | "y" | "lb" | "rb" if deep => self.out.send(json!({"t": "radial", "open": true, "button": b, "sel": self.sel})),
            "left" | "right" if deep && self.radial_values => self.out.send(json!({"t": "radial", "open": true, "turn": if b == "right" { 1 } else { -1 }})),
            "up" | "right" | "down" | "left" => {
                let q = ["up", "right", "down", "left"].iter().position(|x| *x == b).unwrap_or(0) as i64;
                self.radial_set(q * n / 4 % n);
            }
            "lb" | "rb" => self.radial_set((self.sel.max(0) + if b == "rb" { 1 } else { -1 }).rem_euclid(n)),
            _ => {}
        }
    }
    fn osk_button(&mut self, b: &'static str, down: bool, now: f64) {
        if b == "rt" && !self.osk_split { return self.mouse(LEFT, b, down, now); }   // click a field, the keyboard stays
        if b != "guide" { self.out.send(json!({"t": "oskpad", "b": b, "down": down})); }
    }
    /// A menu or window with the keys. RT / LT / L3 still click, and A / X click once the right stick has moved the pointer
    /// (the D-pad gives them back to Enter and the Menu key). A release goes where its press went.
    fn keys_button(&mut self, b: &'static str, down: bool, now: f64) {
        match b {
            "rt" => return self.mouse(LEFT, b, down, now),
            "lt" => return self.mouse(RIGHT, b, down, now),
            "l3" => return self.mouse(MIDDLE, b, down, now),
            "a" | "x" => {
                let m = if b == "a" { LEFT } else { RIGHT };
                let pointing = self.pointer_at > self.nav_at;
                if (down && pointing) || (!down && self.clicking[m].contains(&b)) { return self.mouse(m, b, down, now); }
            }
            _ => {}
        }
        if let Some(k) = arrow(b) { return self.hold_key(k, down); }
        if !down { return; }
        let window = self.keys_why.starts_with("window: ");
        if window && (b == "lb" || b == "rb") && ["Resource Monitor", "Logitech G15"].iter().any(|t| self.keys_why.ends_with(t)) { return self.tabs(b); }
        if window && self.keys_why.ends_with("Hearth Settings") {
            // Hearth Settings' own shortcuts: Y search (with the keyboard to type it), X the page's X, LB / RB categories, ☰ close.
            match b {
                "y" => { self.tap(&["KEY_LEFTCTRL", "KEY_F"]); return self.want_osk(); }
                "x" => return self.tap(&["KEY_LEFTCTRL", "KEY_D"]),
                "lb" | "rb" => return self.tabs(b),
                "menu" => return self.tap(&["KEY_LEFTCTRL", "KEY_W"]),
                _ => {}
            }
        }
        match b {
            "a" => self.tap(&["KEY_ENTER"]),
            "b" => self.tap(&["KEY_ESC"]),
            "x" => self.tap(&["KEY_COMPOSE"]),
            "y" => self.want_osk(),
            "menu" => self.out.send(json!({"t": "launcher"})),
            _ => {}
        }
    }
    fn desk_button(&mut self, b: &'static str, down: bool, now: f64) {
        let view = self.is_held("view");
        match b {
            "a" | "rt" => return self.mouse(LEFT, b, down, now),
            "x" | "lt" => return self.mouse(RIGHT, b, down, now),
            "l3" => return self.mouse(MIDDLE, b, down, now),
            "view" => {
                if down { self.view_used = false; self.view_at = Some(now); }
                else if !self.view_used && now - self.view_at.unwrap_or(now) < HELP_TAP { self.out.send(json!({"t": "rooms"})); }
                return;
            }
            _ => {}
        }
        if let Some(k) = arrow(b) {
            if !view { return self.hold_key(k, down); }
            if down { self.view_used = true; self.tap(&["KEY_LEFTMETA", k]); }
            return;
        }
        if !down { return; }
        match b {
            "b" if view => { self.view_used = true; self.tap(&["KEY_LEFTMETA", "KEY_Q"]); }
            "b" => self.tap(&["KEY_ESC"]),
            "y" if view => { self.view_used = true; self.out.send(json!({"t": "overview"})); }
            "y" => self.want_osk(),
            "menu" => self.out.send(json!({"t": "launcher"})),
            "lb" | "rb" => {
                if self.alt_until == 0.0 { self.out.press("KEY_LEFTALT", true); }
                self.alt_until = now + ALT_HOLD;
                self.tap(if b == "rb" { &["KEY_TAB"] } else { &["KEY_LEFTSHIFT", "KEY_TAB"] });
            }
            "r3" => {
                self.precise = !self.precise;
                self.out.send(json!({"t": "toast", "text": format!("Precise pointer {}", if self.precise { "on" } else { "off" })}));
            }
            _ => {}
        }
    }

    pub fn axes(&mut self, a: [f64; 4]) { self.sticks = a; }

    pub fn tick(&mut self, now: f64, dt: f64) {
        self.recheck_game(now);
        // ☰ held on its own: Mantel opens Build anything's editor, once a press.
        if let [("menu", t0)] = self.held[..] {
            if !self.game && !self.locked && now - t0 >= MENU_HOLD && self.menu_hold_sent != Some(t0) {
                self.menu_hold_sent = Some(t0);
                self.out.send(json!({"t": "menuhold"}));
            }
        }
        if self.overlay_up.as_ref().is_some_and(|o| now >= o.0) { self.overlay_off(); }
        let [lx, ly, rx, ry] = self.sticks;
        if self.alt_until > 0.0 && now >= self.alt_until { self.alt_until = 0.0; self.out.press("KEY_LEFTALT", false); }
        if self.keys_ctx && self.keys_until > 0.0 && now >= self.keys_until {
            note(&format!("keys: off (the shell stopped saying a menu has the keys{})", if self.keys_why.is_empty() { String::new() } else { format!(" [{}]", self.keys_why) }));
            self.release_all();
            self.keys_ctx = false;
            self.keys_why.clear();
            self.keys_until = 0.0;
        }
        if self.fh_keys() && self.mode == Mode::Desk { return self.fh_stick_tick(now); }
        if self.mode == Mode::Radial {
            // Point either stick at an item; with levels the left one points and the right one turns Sound and Brightness.
            let n = self.radial_n.max(1);
            let sticks = if self.radial_deep { vec![(lx, ly)] } else { vec![(rx, ry), (lx, ly)] };
            if let Some((x, y)) = sticks.into_iter().find(|(x, y)| x.hypot(*y) > 0.55) {
                let turn = std::f64::consts::TAU;
                let ang = x.atan2(-y).rem_euclid(turn);   // 0 = up, clockwise
                self.radial_set(py_round(ang / (turn / n as f64)) % n);
            }
            if self.radial_deep && rx.abs() > 0.6 && now >= self.radial_turn {
                self.radial_turn = now + 0.15;
                self.out.send(json!({"t": "radial", "open": true, "turn": if rx > 0.0 { 1 } else { -1 }}));
            }
            return;
        }
        if self.mode == Mode::Osk {
            // The keyboard reads the left stick itself (both with split sticks): when it moves, at most every 30 ms.
            if self.osk_moved() && now - self.osk_axes_at >= 0.03 {
                let ax = self.osk_sticks();
                self.osk_axes = ax;
                self.osk_axes_at = now;
                let r = ax.map(|v| format!("{v:.3}").parse::<f64>().unwrap_or(v));
                self.out.send(json!({"t": "oskaxes", "lx": r[0], "ly": r[1], "rx": r[2], "ry": r[3]}));
            }
            if self.osk_split { return; }
        } else if self.paused() || self.owned() { return; }

        // The pointer (right stick). Not just after a click went down: held longer, it moves again and the click drags.
        let speed = POINTER_SPEED * self.speed * if self.precise { PRECISE } else { 1.0 } * dt;
        if now - self.click_at < CLICK_SETTLE && self.clicking.iter().any(|c| !c.is_empty()) {
            self.acc[0] = 0.0;
            self.acc[1] = 0.0;
        } else {
            self.acc[0] += curve(rx) * speed;
            self.acc[1] += curve(ry) * speed;
        }
        let (dx, dy) = (self.acc[0].trunc(), self.acc[1].trunc());
        self.acc[0] -= dx;
        self.acc[1] -= dy;
        if dx != 0.0 || dy != 0.0 {
            self.pointer_at = now;
            self.moved += (dx.abs() + dy.abs()) as u64;
            self.out.move_by(dx as i32, dy as i32);
        }
        // Scroll (left stick), not while the keyboard uses it.
        if self.mode == Mode::Desk {
            self.acc[2] += -curve(ly) * SCROLL_SPEED * 120.0 * dt;
            self.acc[3] += curve(lx) * SCROLL_SPEED * 120.0 * dt;
            let (v, h) = (self.acc[2].trunc(), self.acc[3].trunc());
            self.acc[2] -= v;
            self.acc[3] -= h;
            if v != 0.0 || h != 0.0 { self.out.wheel(v as i32, h as i32); }
        }
    }

    // ------------------------------------------------------------------ from the shell
    pub fn command(&mut self, m: &Value) {
        let Some(o) = m.as_object() else { return };
        let on = truthy(&m["on"]);
        let now = || number(&m["now"]).unwrap_or_else(monotonic);
        match m["cmd"].as_str().unwrap_or("") {
            "focus" => {
                self.set_front(text(&m["app"]), Some(text(&m["title"])), o.get("fullscreen").filter(|f| !f.is_null()).map(truthy));
                // The keys are said again with every focus change (they can't drift apart).
                if let Some(k) = o.get("keys") { self.set_keys(truthy(k), &m["why"], &m["ttl"], now()); }
            }
            "padmouse" => self.pad_mouse(),
            c @ ("claim" | "release") => {
                let who = if o.contains_key("who") { text(&m["who"]) } else { "shell".into() };
                let app = text(&m["app"]);
                let Some(ow) = self.owners.as_mut() else { return };
                if c == "claim" { ow.claim(&app, &who) } else { ow.unclaim(&app, &who) }
                self.set_front(self.front.clone(), None, None);
            }
            "pause" => {
                if on != self.fs_pause { note(match (on, self.game) { (false, _) => "resumed", (_, true) => "paused: Hearth is in front", _ => "paused: a fullscreen window is in front" }); }
                self.fs_pause = on;
                if self.paused() && self.mode == Mode::Desk { self.release_all(); }
                if !self.game && self.owners.is_some() { self.set_front(self.front.clone(), None, Some(on)); }
            }
            "locked" => self.set_locked(on),
            "firehold" => { self.firehold = on; note(&format!("firehold couch: {}", if on { "on (Guide goes to the Couch)" } else { "off" })); }
            "keys" => self.set_keys(on, &m["why"], &m["ttl"], now()),
            "osk" => if truthy(&m["open"]) { self.open_osk(truthy(&m["split"])) } else if self.mode == Mode::Osk { self.close_osk() },
            "emit" => {
                let mods = modifiers(&m["mods"]);
                for c in text(&m["text"]).chars().take(500) {
                    let mut k = mods.clone();
                    if c == '\n' { k.push("KEY_ENTER"); } else {
                        let Some((key, shift)) = crate::common::keys::of_char(c) else { continue };
                        if shift { k.push("KEY_LEFTSHIFT"); }
                        k.push(key);
                    }
                    self.tap(&k);
                }
            }
            "key" => {
                let name = text(&m["key"]);
                if name == "paste" { return self.tap(&["KEY_LEFTCTRL", "KEY_V"]); }
                let Some(k) = special(&name) else { return };
                let mut keys = modifiers(&m["mods"]);
                keys.push(k);
                let n = if truthy(&m["n"]) { number(&m["n"]).unwrap_or(1.0) as i64 } else { 1 };
                for _ in 0..n.clamp(1, 200) { self.tap(&keys); }
            }
            "rumble" => {
                let get = |k: &str, d: f64| o.get(k).map(number).unwrap_or(Some(d));
                if let (Some(s), Some(ms)) = (get("strength", 0.3), get("ms", 20.0)) { self.rumble = Some((s, ms as i64)); }
            }
            "mouse" => {
                self.user_off = o.contains_key("on") && !on;
                if self.user_off { self.release_all(); }
                self.out.send(json!({"t": "mouse", "on": !self.user_off}));
            }
            "speed" => if let Some(v) = o.get("value").map(number).unwrap_or(Some(1.0)).filter(|v| !v.is_nan()) { self.speed = v.clamp(0.2, 3.0); },
            "radial" => {
                if truthy(&m["open"]) { if self.mode != Mode::Radial { self.open_radial(); } }
                else if o.contains_key("open") && self.mode == Mode::Radial { self.close_radial(-1); }
                // The ring says how many places it has now, whether it has rings of its own, and what's pointed at.
                if let Some(n) = o.get("count").and_then(number) { self.radial_n = (n as i64).clamp(1, 24); }
                if let Some(v) = o.get("levels") { self.radial_deep = truthy(v); }
                if let Some(v) = o.get("values") { self.radial_values = truthy(v); }
                if let Some(v) = m["sel"].as_i64() { self.sel = v; }
            }
            _ => {}
        }
    }
}
