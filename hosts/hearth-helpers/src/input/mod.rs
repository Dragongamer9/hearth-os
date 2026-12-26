//! hearth-input: Hearth Input, Hearth's own Steam Input. While a game with a controller layout is in front, the controller is a keyboard
//! and mouse. Hearth says what's in front over a socket; the Python file's description has the whole protocol.
//!
//! The controller is held and keys are down only as open files of this program: however it ends, the kernel gives the
//! controller back and lets every key go, and the keeper (switch.rs) starts the Python one, which Hearth finds on the same socket.

mod engine;
mod layout;
mod pads;

use crate::common::{busy, evdev::*, files, json::*, monotonic, os_error, py_round, run, value::*};
use crate::out;
use crate::pad::{devices::{plain_error, Uinput}, logic::Out as _};
use engine::Engine;
use layout::{Layout, Prefs, Tables};
use pads::{Motion, Pad};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

const USAGE: &str = include_str!("../input.txt");
const HEARTBEAT: f64 = 5.0;       // s without a word from Hearth before everything is let go
const GUIDE_SUSPEND: f64 = 1.5;   // s the controller stays released after Guide (Quick Access is opening)
const GUIDE_CHORD: f64 = 0.35;    // s Guide is held over a layout before it counts as Guide alone (X before then: the keyboard)
const TYPE_HOLD: f64 = 0.03;      // s each typed key stays down (games that look once a frame miss shorter presses)
const TYPE_GAP: f64 = 0.015;
const TYPE_MAX: usize = 2000;
const OUT_SETTLE: f64 = 0.3;      // s a new virtual keyboard gets before typing on it (gamescope has to find it first)
const MAX_LINE: usize = 256 * 1024;
const MAX_CLIENTS: usize = 6;

pub fn stays(a: &[String]) -> bool {
    let serve = a.first().is_none_or(|a| a == "serve");
    if serve { crate::switch::ends_with_its_starter(); }   // the session
    serve
}
fn log(t: &str) { eprintln!("{} {t}", crate::common::now_text()); }

fn runtime_dir() -> PathBuf {
    // SAFETY: only asks who we are.
    let d = PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() }));
    if d.is_dir() { d } else { files::runtime_dir().unwrap_or(d) }
}
fn socket_path() -> PathBuf { runtime_dir().join("hearth/input.sock") }

/// The virtual keyboard and mouse, and what the layout wants said on the screen.
struct Out { dev: Uinput, said: Rc<RefCell<Vec<String>>> }
impl engine::Out for Out {
    fn key(&mut self, code: &str, down: bool) { self.dev.key(code, down); }
    fn move_by(&mut self, dx: i32, dy: i32) { self.dev.move_by(dx, dy); }
    fn wheel(&mut self, v: i32, h: i32) { self.dev.wheel(v, h); }
    fn osd(&mut self, t: String) { self.said.borrow_mut().push(t); }
}

// ---------------------------------------------------------------------- when the controller is taken
/// What should be running right now: a layout (the controller is held) or none (let go).
#[derive(Default)]
struct Policy { game: Option<String>, front: bool, overlay: bool, layout: Option<Rc<Layout>>, raw: Option<Value>, prefs: Prefs, error: Option<String>, last_state: Option<f64>, suspend_until: f64, test: Option<(Rc<Layout>, f64)> }
impl Policy {
    fn state(&mut self, t: &Tables, m: &Value, now: f64) {
        self.last_state = Some(now);
        self.game = m["game"].as_str().filter(|g| !g.is_empty() && g.chars().count() <= 300).map(String::from);
        self.front = m["front"] == true;
        self.overlay = m["overlay"] == true;
        // Checked again only when it changes: the same layout goes on running.
        if self.raw.as_ref() != Some(&m["layout"]) {
            self.raw = Some(m["layout"].clone());
            (self.layout, self.error) = if m["layout"].is_null() { (None, None) } else { match layout::validate(t, &m["layout"]) { Ok(l) => (Some(Rc::new(l)), None), Err(e) => (None, Some(e)) } };
        }
        match layout::prefs(t, &m["prefs"]) { Ok(p) => self.prefs = p, Err(e) => { self.prefs = Prefs::default(); self.error = Some(e); } }
    }
    fn connected(&self, now: f64) -> bool { self.last_state.is_some_and(|t| now - t <= HEARTBEAT) }
    fn want(&mut self, now: f64) -> Option<Rc<Layout>> {
        if self.overlay || now < self.suspend_until { return None; }
        if let Some((l, until)) = &self.test { if now < *until { return Some(l.clone()); } self.test = None; }
        self.layout.clone().filter(|_| self.connected(now) && self.front && self.game.is_some())
    }
    fn guide(&mut self, now: f64) { self.suspend_until = now + GUIDE_SUSPEND; self.test = None; }
    /// When what's wanted can change by itself next.
    fn due(&self) -> f64 { [self.suspend_until, self.test.as_ref().map(|t| t.1).unwrap_or(0.0)].into_iter().filter(|t| *t > monotonic()).fold(f64::MAX, f64::min) }
}

// ---------------------------------------------------------------------- the service
struct Client { s: UnixStream, buf: Vec<u8>, subscribed: bool }
impl Client {
    /// False: it's gone. (One that doesn't read misses a line, never holds this up.)
    fn send(&mut self, v: &Value) -> bool { !matches!(self.s.write(format!("{}\n", dumps(v)).as_bytes()), Err(e) if !matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted)) }
}
enum Typed { Key(String, bool), X(String, String) }

struct Service {
    t: Rc<Tables>,
    out: Option<Out>,
    said: Rc<RefCell<Vec<String>>>,
    policy: Policy,
    pads: Vec<Pad>,
    motions: Vec<Motion>,                       // open only while turning may be used
    motion_paths: Vec<(PathBuf, String)>,
    motion_denied: HashSet<PathBuf>,
    ignored: HashSet<PathBuf>,
    nodes: HashMap<PathBuf, (Option<PathBuf>, Option<u64>)>,
    engine: Option<(Engine, Rc<Layout>)>,
    clients: Vec<Client>,
    pressed: HashSet<String>,
    last: f64,
    error: Option<String>,
    out_retry: f64,
    guide_wait: Option<f64>,                    // when Guide went down over a layout
    typing: std::collections::VecDeque<(f64, Typed)>,
    out_ready: f64,
}

static STOP: AtomicBool = AtomicBool::new(false);
static WAKE: AtomicI32 = AtomicI32::new(-1);
extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
    // SAFETY: write is safe in a signal handler.
    unsafe { libc::write(WAKE.load(Ordering::SeqCst), b"x".as_ptr() as *const libc::c_void, 1); }
}

impl Service {
    fn new(t: Tables) -> Service {
        Service {
            t: Rc::new(t), out: None, said: Default::default(), policy: Policy::default(), pads: Vec::new(), motions: Vec::new(), motion_paths: Vec::new(), motion_denied: HashSet::new(), ignored: HashSet::new(), nodes: HashMap::new(),
            engine: None, clients: Vec::new(), pressed: HashSet::new(), last: monotonic(), error: None, out_retry: 0.0, guide_wait: None, typing: Default::default(), out_ready: 0.0,
        }
    }

    // ------------------------------------------------------------------ devices
    fn scan(&mut self) {
        let paths = list();
        for p in &paths {
            if self.pads.iter().any(|x| x.dev.path == *p) { continue; }
            let id = pads::node_id(p);
            if self.nodes.get(p).is_some_and(|n| *n != id) {
                // Another device on a node looked at before (a controller where a keyboard was): looked at again.
                self.ignored.remove(p);
                self.motion_denied.remove(p);
                self.motion_paths.retain(|m| m.0 != *p);
                self.motions.retain(|m| m.dev.path != *p);
                self.nodes.remove(p);
            }
            if self.ignored.contains(p) || self.motion_paths.iter().any(|m| m.0 == *p) { continue; }
            let Ok(d) = Device::open(p) else { continue };
            if pads::is_gamepad(&d) {
                log(&format!("controller: {} ({})", d.name, p.display()));
                let mut x = Pad::new(d);
                if self.engine.is_some() { x.grab(true); }
                self.pads.push(x);
                continue;
            }
            if Motion::is(&d) { log(&format!("motion sensors: {} ({})", d.name, p.display())); self.motion_paths.push((p.clone(), d.name.clone())); } else { self.ignored.insert(p.clone()); }
            self.nodes.insert(p.clone(), id);
        }
        self.pads.retain(|x| paths.contains(&x.dev.path));
        self.motions.retain(|x| paths.contains(&x.dev.path));
        self.motion_paths.retain(|x| paths.contains(&x.0));
        self.motion_denied.retain(|x| paths.contains(x));
        self.ignored.retain(|x| paths.contains(x));
        self.nodes.retain(|x, _| paths.contains(x));
    }
    /// The motion sensors for gyro aiming, open only while a running layout can use them: the ones named after the controller in
    /// use, or Handheld Daemon's. Their place in the list.
    fn motion(&mut self) -> Option<usize> {
        if !self.engine.as_ref().is_some_and(|(e, l)| l.uses_gyro() || e.gyro_on) { self.motions.clear(); return None; }
        if self.motions.is_empty() {
            for (p, _) in &self.motion_paths {
                if self.motion_denied.contains(p) { continue; }
                match Device::open(p) { Ok(d) => self.motions.push(Motion::new(d)), Err(e) => { log(&format!("motion sensors {}: {}", p.display(), os_error(&e))); self.motion_denied.insert(p.clone()); } }
            }
        }
        let of_pad = |m: &Motion| self.pads.iter().any(|p| !p.busy && !p.dev.name.is_empty() && m.dev.name.starts_with(&p.dev.name));
        let hhd = |m: &Motion| m.dev.name.contains("Handheld Daemon") || m.dev.name.to_lowercase().contains("hhd");
        self.motions.iter().position(of_pad).or_else(|| self.motions.iter().position(hhd)).or(if self.motions.is_empty() { None } else { Some(0) })
    }

    // ------------------------------------------------------------------ what runs
    fn apply(&mut self, now: f64) {
        let want = self.policy.want(now);
        match (&want, &mut self.engine) {
            (None, None) => return,
            (Some(w), Some((e, l))) if Rc::ptr_eq(w, l) => { if e.prefs != self.policy.prefs && self.policy.test.is_none() { e.set_prefs(self.policy.prefs); } return; }
            _ => {}
        }
        if let (Some((mut e, _)), Some(o)) = (self.engine.take(), self.out.as_mut()) { e.release_all(o); }
        let Some(want) = want else {
            for p in &mut self.pads { p.grab(false); }
            self.motions.clear();
            log("layout off");
            return;
        };
        if !self.ensure_out(now) { return; }
        for p in &mut self.pads { p.grab(true); }
        let mut e = Engine::new(self.t.clone(), want.clone(), self.policy.prefs);
        let live = || self.pads.iter().filter(|p| !p.busy);
        let trig = [0, 1].map(|i| live().map(|p| p.trigger(i)).fold(0.0, f64::max));
        let held = live().flat_map(Pad::held).collect();
        if let Some(o) = self.out.as_mut() { e.start(o, held, trig); }
        log(&format!("layout on: {}", want.main.name));
        self.engine = Some((e, want));
    }
    /// The virtual keyboard and mouse, made the first time they're needed. False: they can't be.
    fn ensure_out(&mut self, now: f64) -> bool {
        if self.out.is_some() { return true; }
        if now < self.out_retry { return false; }
        let codes: Vec<u16> = self.t.key_names().iter().filter_map(|k| crate::common::keys::code(k)).collect();
        match Uinput::named(["Hearth Input mouse", "Hearth Input keyboard"], &[0x110, 0x111, 0x112, 0x113, 0x114], &codes) {
            Ok(dev) => { self.out = Some(Out { dev, said: self.said.clone() }); self.error = None; self.out_ready = now + OUT_SETTLE; true }
            Err(e) => {
                let e = format!("Can't make the virtual keyboard and mouse ({})", plain_error(&e));
                log(&e);
                self.error = Some(e);
                self.out_retry = now + 10.0;
                false
            }
        }
    }
    fn to_hearth(&mut self, now: f64, what: &str, said: &str) {
        log(said);
        self.policy.guide(now);
        self.apply(now);
        self.broadcast(&json!({"t": what}));
    }

    // ------------------------------------------------------------------ typing for the on-screen keyboard
    fn after_typing(&self, or: f64) -> f64 { self.typing.back().map(|t| t.0 + TYPE_GAP).unwrap_or(or) }
    /// The keys down together, then up again a moment later, after what's queued.
    fn queue(&mut self, keys: &[String], now: f64) {
        let t = now.max(self.out_ready).max(self.after_typing(now));
        for k in keys { self.typing.push_back((t, Typed::Key(k.clone(), true))); }
        for k in keys.iter().rev() { self.typing.push_back((t + TYPE_HOLD, Typed::Key(k.clone(), false))); }
    }
    fn queue_x(&mut self, t: String, display: &str, now: f64) { let at = self.after_typing(now); self.typing.push_back((at, Typed::X(t, display.into()))); }
    fn no_keyboard(&self, what: &str) -> Value {
        let e = self.error.clone().unwrap_or_else(|| "no virtual keyboard".into());
        log(&format!("{what}: no virtual keyboard ({e})"));
        json!({"ok": false, "error": e})
    }
    fn type_text(&mut self, m: &Value, now: f64) -> Value {
        let no = |e: String| json!({"ok": false, "error": e});
        let Some(t) = m["text"].as_str().filter(|t| !t.is_empty() && t.chars().count() <= TYPE_MAX) else { return no(format!("text: 1 to {TYPE_MAX} characters")) };
        let Some(mods) = mods(&m["mods"], &["ctrl", "alt"]) else { return no("mods: ctrl, alt".into()) };
        let layout = m["layout"].as_str().map(String::from).unwrap_or_else(|| std::env::var("XKB_DEFAULT_LAYOUT").unwrap_or_else(|_| "us".into()));
        let display = m["display"].as_str().filter(|d| layout::is_display(d) && run::which("xdotool").is_some()).map(String::from);
        let count = t.chars().count();
        if !self.ensure_out(now) { return self.no_keyboard(&format!("typing {count} characters")); }
        let codes: Vec<String> = mods.iter().filter_map(|x| layout::modifier(x)).map(String::from).collect();
        let (mut skipped, mut other, mut n_keys, mut n_x) = (String::new(), String::new(), 0, 0);
        for c in t.chars() {
            if let Some(k) = self.t.char_keys(c, &layout) {
                if !other.is_empty() { self.queue_x(std::mem::take(&mut other), display.as_deref().unwrap_or(""), now); }
                self.queue(&[codes.clone(), k].concat(), now);
                n_keys += 1;
            } else if display.is_some() && mods.is_empty() { other.push(c); n_x += 1; }   // through the X server: xdotool remaps a spare key for it
            else { skipped.push(c); }
        }
        if !other.is_empty() { self.queue_x(other, display.as_deref().unwrap_or(""), now); }
        let name = self.t.layout(&layout).0;
        let via = match (n_keys > 0, n_x > 0) { (true, true) => "keyboard+xdotool", (true, false) => "keyboard", (false, true) => "xdotool", _ => "none" };
        let shown = display.filter(|_| n_x > 0);
        // Counts only, never what was typed (it can be a password or a chat message).
        log(&format!("typed {count} characters: {n_keys} on the virtual keyboard (layout {name}{}), {n_x} through xdotool{}, {} skipped",
            if mods.is_empty() { String::new() } else { format!(" + {}", mods.join("+")) }, shown.as_ref().map(|d| format!(" on {d}")).unwrap_or_default(), skipped.chars().count()));
        json!({"ok": true, "layout": name, "skipped": skipped, "via": via, "keys": n_keys, "xdotool": n_x, "display": shown})
    }
    fn type_key(&mut self, m: &Value, now: f64) -> Value {
        let ctrl = json!(["ctrl"]);
        let (name, given) = if m["key"] == "paste" { ("v", &ctrl) } else { (m["key"].as_str().unwrap_or(""), &m["mods"]) };
        let one = Some(name).filter(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_alphanumeric()).map(|n| format!("KEY_{}", n.to_uppercase()));
        let Some(code) = layout::special(name).map(String::from).or(one) else { return json!({"ok": false, "error": "unknown key"}) };
        let Some(mods) = mods(given, &["ctrl", "alt", "shift", "altgr"]) else { return json!({"ok": false, "error": "mods: ctrl, alt, shift"}) };
        let n = m["n"].as_i64().unwrap_or(1).clamp(1, 200);
        if !self.ensure_out(now) { return self.no_keyboard(&format!("key {name}")); }
        let mut keys: Vec<String> = mods.iter().filter_map(|x| layout::modifier(x)).map(String::from).collect();
        keys.push(code);
        for _ in 0..n { self.queue(&keys, now); }
        log(&format!("key {}{name} x{n} on the virtual keyboard", mods.iter().map(|m| format!("{m}+")).collect::<String>()));
        json!({"ok": true, "via": "keyboard"})
    }
    fn type_tick(&mut self, now: f64) {
        while self.typing.front().is_some_and(|t| t.0 <= now) {
            match self.typing.pop_front() {
                Some((_, Typed::Key(k, down))) => if let Some(o) = self.out.as_mut() { o.dev.key(&k, down); },
                Some((_, Typed::X(t, d))) => {
                    let r = busy::not_ours(|| run::run_with(&["xdotool", "type", "--delay", "12", "--", &t], 10.0, None, &[("DISPLAY", &d)]));
                    match r {
                        Ok(r) if !r.ok() => log(&format!("typing {} characters through xdotool on {d} failed (exit {}): {}", t.chars().count(), r.code, r.err.trim().chars().take(200).collect::<String>())),
                        Err(e) => log(&format!("typing through xdotool: {e}")),
                        _ => {}
                    }
                    // What's queued after it waits until it's done.
                    let now = monotonic();
                    for t in &mut self.typing { t.0 = t.0.max(now); }
                    return;
                }
                None => return,
            }
        }
    }

    // ------------------------------------------------------------------ the socket
    fn broadcast(&mut self, v: &Value) { self.clients.retain_mut(|c| !c.subscribed || c.send(v)); }
    /// What the layout wanted said, to Hearth.
    fn say(&mut self) { for t in std::mem::take(&mut *self.said.borrow_mut()) { self.broadcast(&json!({"t": "osd", "text": t})); } }

    /// What a client sent. It's taken out of the list meanwhile, and put back unless it's gone.
    fn read_client(&mut self, fd: RawFd, now: f64) {
        let Some(i) = self.clients.iter().position(|c| c.s.as_raw_fd() == fd) else { return };
        let mut b = vec![0u8; 65536];
        match self.clients[i].s.read(&mut b) {
            Ok(n) if n > 0 => self.clients[i].buf.extend_from_slice(&b[..n]),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted) => return,
            _ => { self.clients.remove(i); return; }
        }
        loop {
            // Its place can change while a command is answered (another one that's gone is taken out).
            let Some(i) = self.clients.iter().position(|c| c.s.as_raw_fd() == fd) else { return };
            let c = &mut self.clients[i];
            let Some(n) = c.buf.iter().position(|b| *b == b'\n') else { if c.buf.len() > MAX_LINE { self.clients.remove(i); } return };
            let line: Vec<u8> = c.buf.drain(..=n).collect();
            let m = serde_json::from_slice::<Value>(&line).ok().filter(Value::is_object);
            if m.as_ref().is_some_and(|m| m["cmd"] == "state") { c.subscribed = true; }
            let r = match &m { None => Some(json!({"ok": false, "error": "not JSON"})), Some(m) => self.command(m, now) };
            self.say();
            let Some(r) = r else { continue };
            if let Some(i) = self.clients.iter().position(|c| c.s.as_raw_fd() == fd) { if !self.clients[i].send(&r) { self.clients.remove(i); return; } }
        }
    }
    fn command(&mut self, m: &Value, now: f64) -> Option<Value> {
        Some(match m["cmd"].as_str().unwrap_or("") {
            "state" => { let t = self.t.clone(); self.policy.state(&t, m, now); self.apply(now); return None; }
            "overlay" => { self.policy.overlay = m["on"] == true; self.apply(now); json!({"ok": true, "grabbed": self.engine.is_some()}) }
            "test" if truthy(&m["stop"]) => { self.policy.test = None; self.apply(now); json!({"ok": true}) }
            "test" => match layout::validate(&self.t, &m["layout"]) {
                Err(e) => json!({"ok": false, "error": e}),
                Ok(l) => {
                    let s = m.get("seconds").and_then(number).map(|s| s as i64).unwrap_or(20).clamp(1, 60) as f64;
                    self.policy.test = Some((Rc::new(l), now + s));
                    self.apply(now);
                    json!({"ok": true, "seconds": self.policy.test.as_ref().map(|t| py_round(t.1 - now)).unwrap_or(0)})
                }
            },
            "status" => self.status(now),
            "type" => self.type_text(m, now),
            "key" => self.type_key(m, now),
            _ => json!({"ok": false, "error": "unknown command"}),
        })
    }
    fn status(&self, now: f64) -> Value {
        let p = &self.policy;
        let names: Vec<&String> = self.motion_paths.iter().filter(|m| !self.motion_denied.contains(&m.0)).map(|m| &m.1).collect();
        let gyro = names.iter().find(|n| self.pads.iter().any(|x| n.starts_with(&x.dev.name))).or(names.first());
        let devices: Vec<Value> = self.pads.iter().map(|x| json!({"name": x.dev.name, "grabbed": x.grabbed, "busy": x.busy})).collect();
        json!({"ok": true, "active": self.engine.is_some(), "layout": self.engine.as_ref().map(|e| &e.1.main.name), "game": p.game, "front": p.front, "overlay": p.overlay,
               "test": p.test.as_ref().map(|t| py_round(t.1 - now).max(0)).unwrap_or(0), "connected": p.connected(now), "devices": devices,
               "gyro": {"available": gyro.is_some(), "device": gyro, "on": self.engine.as_ref().is_some_and(|e| e.0.gyro_active())}, "error": p.error.as_ref().or(self.error.as_ref())})
    }

    // ------------------------------------------------------------------ the loop
    /// Guide over a layout: everything is let go and the controller stays held while Guide is, so X can still come: the on-screen
    /// keyboard, and the game sees neither. Guide alone (let go, or held a moment) is Guide as always.
    fn guide_step(&mut self, now: f64, guide: bool, chord: bool) {
        let Some((e, _)) = self.engine.as_mut() else { self.guide_wait = None; return };
        if guide && self.guide_wait.is_none() { self.guide_wait = Some(now); if let Some(o) = self.out.as_mut() { e.release_all(o); } }
        let Some(since) = self.guide_wait else { return };
        if chord { self.guide_wait = None; return self.to_hearth(now, "osk", "Guide + X: controller back to Hearth for the on-screen keyboard"); }
        if !self.pads.iter().any(|p| p.grabbed && !p.busy && p.is_down("guide")) || now - since >= GUIDE_CHORD { self.guide_wait = None; self.to_hearth(now, "guide", "Guide pressed: controller back to Hearth"); }
    }
    /// This moment's controllers into the running layout.
    fn feed(&mut self, now: f64, motion: Option<usize>) {
        let live = || self.pads.iter().filter(|p| p.grabbed && !p.busy);
        let dt = (now - self.last).min(0.05);
        self.last = now;
        let (Some((e, _)), Some(o)) = (self.engine.as_mut(), self.out.as_mut()) else { self.pressed.clear(); return };
        let state: HashSet<String> = live().flat_map(Pad::held).collect();
        if self.guide_wait.is_none() {   // (while Guide is held the buttons are only kept track of)
            let mut ch: Vec<&String> = state.symmetric_difference(&self.pressed).collect();
            ch.sort();
            for b in ch { e.button(o, b, state.contains(b), now); }
            let mut a = [0.0; 6];
            for i in 0..4 { a[i] = live().map(|p| p.stick(i)).sum::<f64>().clamp(-1.0, 1.0); }
            for i in 0..2 { a[4 + i] = live().map(|p| p.trigger(i)).fold(0.0, f64::max); }
            e.set_axes(o, now, a);
            if let Some(m) = motion.and_then(|i| self.motions.get(i)) { e.gyro(m.rate); }
            e.tick(o, now, dt);
        }
        self.pressed = state;
    }
    fn serve(&mut self, srv: &UnixListener, wake: RawFd) {
        let mut next_scan = 0.0;
        while !STOP.load(Ordering::SeqCst) {
            let now = monotonic();
            if now >= next_scan { self.scan(); next_scan = now + 3.0; }
            self.apply(now);
            let motion = self.motion();
            let mut fds: Vec<RawFd> = vec![wake, srv.as_raw_fd()];
            fds.extend(self.pads.iter().map(|p| p.dev.as_raw_fd()).chain(self.clients.iter().map(|c| c.s.as_raw_fd())));
            let turning = motion.map(|i| self.motions[i].dev.as_raw_fd());
            fds.extend(turning);
            // 125 times a second only while a layout runs or something is being typed; else asleep until something comes.
            let pause = if self.engine.is_some() || !self.typing.is_empty() { 0.008 } else { (next_scan.min(self.policy.due()) - monotonic()).clamp(0.001, 3.0) };
            let ready = wait(&fds, Some(pause));
            let now = monotonic();
            if ready.contains(&srv.as_raw_fd()) { self.accept(srv); }
            for fd in self.clients.iter().map(|c| c.s.as_raw_fd()).filter(|fd| ready.contains(fd)).collect::<Vec<_>>() { self.read_client(fd, now); }
            if turning.is_some_and(|fd| ready.contains(&fd)) {
                self.motions.retain_mut(|m| { if Some(m.dev.as_raw_fd()) != turning { return true; } match m.dev.read() { Ok(evs) => { for e in &evs { m.handle(e); } true } Err(e) => still_there(&e) } });
            }
            let (mut guide, mut chord, waiting) = (false, false, self.guide_wait.is_some());
            self.pads.retain_mut(|p| {
                if !ready.contains(&p.dev.as_raw_fd()) { return true; }
                match p.dev.read() {
                    Ok(evs) => {
                        for e in &evs { match p.handle(e).filter(|_| p.grabbed) { Some("guide") => guide = true, Some("x") if guide || waiting => chord = true, _ => {} } }
                        true
                    }
                    Err(e) => still_there(&e),   // unplugged: what it held is let go below
                }
            });
            self.guide_step(now, guide, chord);
            self.type_tick(now);
            self.feed(now, motion);
            self.say();
        }
    }
    fn accept(&mut self, srv: &UnixListener) {
        let Ok((s, _)) = srv.accept() else { return };
        // SAFETY: only asks who we are.
        if crate::pad::sock::peer(&s) == Some(unsafe { libc::getuid() }) && self.clients.len() < MAX_CLIENTS && s.set_nonblocking(true).is_ok() { self.clients.push(Client { s, buf: Vec::new(), subscribed: false }); }
    }
}
fn still_there(e: &std::io::Error) -> bool { matches!(e.raw_os_error(), Some(libc::EAGAIN | libc::EINTR)) }
/// The modifiers asked for, when they're all allowed ones.
fn mods(v: &Value, allowed: &[&str]) -> Option<Vec<String>> {
    if !truthy(v) { return Some(Vec::new()); }
    v.as_array()?.iter().map(|m| m.as_str().filter(|m| allowed.contains(m)).map(String::from)).collect()
}

fn ask(cmd: &Value, seconds: f64) -> std::io::Result<Value> {
    let mut s = UnixStream::connect(socket_path())?;
    s.set_read_timeout(Some(std::time::Duration::from_secs_f64(seconds)))?;
    s.write_all(format!("{}\n", dumps(cmd)).as_bytes())?;
    let (mut all, mut b) = (Vec::new(), [0u8; 4096]);
    while !all.contains(&b'\n') { let n = s.read(&mut b)?; if n == 0 { break; } all.extend_from_slice(&b[..n]); }
    let line = all.split(|b| *b == b'\n').next().unwrap_or(b"");
    if line.is_empty() { return Ok(json!({})); }
    serde_json::from_slice(line).map_err(std::io::Error::other)
}
/// The socket, this person's only. None: another one answers on it.
fn listen() -> std::io::Result<Option<UnixListener>> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let (path, dir) = (socket_path(), runtime_dir().join("hearth"));
    if std::fs::symlink_metadata(&dir).is_err() { std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir)?; }
    let m = std::fs::symlink_metadata(&dir)?;
    // SAFETY: only asks who we are.
    if !m.is_dir() || m.uid() != unsafe { libc::getuid() } { return Err(std::io::Error::other(format!("{} isn't a folder of this user's", dir.display()))); }
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    if std::fs::symlink_metadata(&path).is_ok() { if ask(&json!({"cmd": "status"}), 0.5).is_ok() { return Ok(None); } std::fs::remove_file(&path)?; }
    // SAFETY: only this program's own file mode, put back at once.
    let old = unsafe { libc::umask(0o177) };
    let s = UnixListener::bind(&path);
    unsafe { libc::umask(old) };
    let s = s?;
    s.set_nonblocking(true)?;
    Ok(Some(s))
}

fn serve() -> i32 {
    if let Err(e) = std::fs::OpenOptions::new().write(true).open("/dev/uinput") { log(&format!("no access to /dev/uinput ({})", os_error(&e))); return 3; }
    let tables = match Tables::load(&files::shell_dir()) { Ok(t) => t, Err(e) => { log(&e); return 1; } };
    let srv = match listen() { Ok(Some(s)) => s, Ok(None) => { log("already running"); return 4; } Err(e) => { log(&os_error(&e)); return 1; } };
    let mut pipe = [-1; 2];
    // SAFETY: a pipe of our own, and a handler that only does what's safe in one.
    unsafe {
        libc::pipe2(pipe.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK);
        WAKE.store(pipe[1], Ordering::SeqCst);
        for s in [libc::SIGTERM, libc::SIGHUP] { libc::signal(s, stop as *const () as libc::sighandler_t); }
    }
    log(&format!("ready at {}", socket_path().display()));
    let mut s = Service::new(tables);
    s.serve(&srv, pipe[0]);
    if let (Some((mut e, _)), Some(o)) = (s.engine.take(), s.out.as_mut()) { e.release_all(o); }
    for p in &mut s.pads { p.grab(false); }
    let _ = std::fs::remove_file(socket_path());
    0
}

pub fn run(a: &[String]) -> i32 {
    #[cfg(feature = "test-hooks")]
    if std::env::var_os("HEARTH_INPUT_REPLAY").is_some() { return replay(); }
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] | ["serve", ..] => serve(),
        ["status", ..] => match ask(&json!({"cmd": "status"}), 1.0) {
            Ok(v) => { out!("{}", dumps(&v)); 0 }
            Err(e) => { out!("error: Hearth Input isn't running ({})", os_error(&e)); 1 }
        },
        ["validate", f, ..] => {
            let r = std::fs::read(Path::new(f)).map_err(|e| format!("{}: {}", os_error(&e), repr(f))).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string()))
                .and_then(|v| layout::validate(&Tables::load(&files::shell_dir())?, &v));
            match r { Ok(l) => { out!("{}", dumps(&l.dump())); 0 } Err(e) => { out!("error: {e}"); 1 } }
        }
        _ => { out!("{}", USAGE.split("\n\n").nth(1).unwrap_or("")); 1 }
    }
}

/// test_input.py (CI's own build only): the same steps the Python Engine was given; what came out, a line each.
#[cfg(feature = "test-hooks")]
fn replay() -> i32 {
    struct Rec(Vec<Value>);
    impl engine::Out for Rec {
        fn key(&mut self, k: &str, d: bool) { self.0.push(json!(["key", k, d])); }
        fn move_by(&mut self, x: i32, y: i32) { self.0.push(json!(["move", x, y])); }
        fn wheel(&mut self, v: i32, h: i32) { self.0.push(json!(["wheel", v, h])); }
        fn osd(&mut self, t: String) { self.0.push(json!(["osd", t])); }
    }
    let t = Rc::new(Tables::load(&files::shell_dir()).expect("tables"));
    let (mut e, mut o) = (None, Rec(Vec::new()));
    for l in std::io::stdin().lines().map_while(Result::ok) {
        let Ok(m) = serde_json::from_str::<Value>(&l) else { continue };
        let f = |v: &Value| v.as_f64().unwrap_or(0.0);
        let six = |v: &Value| [0, 1, 2, 3, 4, 5].map(|i| f(&v[i]));
        let p = |v: &Value| Prefs { sensitivity: f(&v["sensitivity"]), gyro: v["gyro"] == true };
        if let Some(n) = m.get("new") {
            match layout::validate(&t, &n["layout"]) { Ok(l) => e = Some(Engine::new(t.clone(), Rc::new(l), p(&n["prefs"]))), Err(e) => { out!("{}", dumps(&json!({"error": e}))); continue; } }
        }
        let Some(e) = e.as_mut() else { continue };
        if let Some(b) = m.get("button") { e.button(&mut o, b[0].as_str().unwrap_or(""), b[1] == true, f(&b[2])); }
        if let Some(a) = m.get("axes") { e.set_axes(&mut o, f(&a[0]), six(&a[1])); }
        if let Some(a) = m.get("gyro") { e.gyro([f(&a[0]), f(&a[1]), f(&a[2])]); }
        if let Some(a) = m.get("tick") { e.tick(&mut o, f(&a[0]), f(&a[1])); }
        if m.get("release_all").is_some() { e.release_all(&mut o); }
        if let Some(a) = m.get("start") { e.start(&mut o, a[0].as_array().into_iter().flatten().map(text).collect(), [f(&a[1]), f(&a[2])]); }
        if let Some(a) = m.get("set_prefs") { e.set_prefs(p(a)); }
        out!("{}", dumps(&json!({"out": std::mem::take(&mut o.0), "gyro": e.gyro_active()})));
    }
    0
}
