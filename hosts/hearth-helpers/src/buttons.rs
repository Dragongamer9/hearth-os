//! hearth-buttons: the power and volume buttons, read from the kernel without taking them from anyone, for Mantel and Game
//! Mode, one JSON line each. The press that wakes the PC is ignored, so waking never puts it back to sleep.

use crate::common::{evdev::*, files, json, monotonic, round_to, run};
use crate::out;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::ffi::CString;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

const MUTE: u16 = 113;
const VOLUME_DOWN: u16 = 114;
const VOLUME_UP: u16 = 115;
const POWER: u16 = 116;
const WATCH: [u16; 4] = [POWER, VOLUME_UP, VOLUME_DOWN, MUTE];
const HOLD: f64 = 1.0;         // s held for a long press
const REPEAT: f64 = 0.12;      // s: the fastest volume repeat while held
const WAKE_GRACE: f64 = 2.5;   // s after waking that the power button is ignored
const HELPERS: [&str; 2] = ["hearth-buttons", "hearth-labwc-im"];

/// It ends with the Mantel (or Game Mode) that started it. Its keeper has to as well, so that's set here, before there are
/// two of them: main.rs asks this first.
pub fn stays(a: &[String]) -> bool {
    if a.first().is_some_and(|a| a == "sleep") { return false; }
    // SAFETY: asks the kernel for a signal when the parent ends.
    unsafe {
        let p = libc::getppid();
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
        if libc::getppid() != p { libc::_exit(0); }   // it ended just now
    }
    true
}

/// Time spent asleep since the start: one clock counts it, the other doesn't.
fn sleep_offset() -> f64 {
    // SAFETY: fills in a plain struct.
    let t = unsafe { let mut t: libc::timespec = std::mem::zeroed(); libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t); t };
    t.tv_sec as f64 + t.tv_nsec as f64 / 1e9 - monotonic()
}
/// Seconds since the PC last woke up, from Hearth's sleep hook (None: unknown, or it hasn't slept).
fn since_resume() -> Option<f64> {
    let first = |p: &str| files::read(p)?.split_whitespace().next()?.parse::<f64>().ok();
    let (at, now) = (first("/run/hearth-resumed")?, first("/proc/uptime")?);
    (now >= at).then_some(now - at)
}
/// A line in the journal as hearth-sleep (Send logs' Sleep section).
fn journal(m: &str) {
    let Ok(c) = CString::new(m) else { return };
    // SAFETY: finished C strings that live long enough (openlog keeps the name: it's a constant).
    unsafe {
        libc::openlog(c"hearth-sleep".as_ptr(), 0, libc::LOG_USER);
        libc::syslog(libc::LOG_NOTICE, c"%s".as_ptr(), c.as_ptr());
    }
}

struct Buttons<'a> {
    say: &'a mut dyn FnMut(Value),
    offset: &'a dyn Fn() -> f64,
    resumed: &'a dyn Fn() -> Option<f64>,
    log: &'a dyn Fn(&str),
    last_offset: f64,
    power_down: Option<f64>,
    long_sent: bool,
    ignore_until: f64,
    woke_at: f64,
    ignored_down: bool,
    last_vol: HashMap<u16, f64>,
}
impl<'a> Buttons<'a> {
    fn new(say: &'a mut dyn FnMut(Value), offset: &'a dyn Fn() -> f64, resumed: &'a dyn Fn() -> Option<f64>, log: &'a dyn Fn(&str)) -> Self {
        Buttons { say, offset, resumed, log, last_offset: offset(), power_down: None, long_sent: false, ignore_until: 0.0, woke_at: 0.0, ignored_down: false, last_vol: HashMap::new() }
    }
    fn woke_up(&mut self, now: f64) {
        let o = (self.offset)();
        if o - self.last_offset > 1.0 { self.ignore_until = now + WAKE_GRACE; self.woke_at = now; self.power_down = None; }   // slept since the last look
        self.last_offset = o;
    }
    /// Seconds since waking up, when that's only just.
    fn just_woke(&self, now: f64) -> Option<f64> {
        if now < self.ignore_until { return Some((now - self.woke_at).max(0.0)); }
        (self.resumed)().filter(|s| (0.0..WAKE_GRACE).contains(s))
    }
    fn key(&mut self, code: u16, value: i32, now: f64) {
        self.woke_up(now);
        match code {
            POWER => self.power(value, now),
            VOLUME_UP | VOLUME_DOWN if value == 1 || (value == 2 && now - self.last_vol.get(&code).unwrap_or(&0.0) >= REPEAT) => {
                self.last_vol.insert(code, now);
                (self.say)(json!({"t": "vol", "d": if code == VOLUME_UP { 1 } else { -1 }}));
            }
            MUTE if value == 1 => (self.say)(json!({"t": "mute"})),
            _ => {}
        }
    }
    fn power(&mut self, value: i32, now: f64) {
        let woke = if value == 0 || value == 1 { self.just_woke(now) } else { None };
        if let Some(after) = woke {
            self.power_down = None;
            // Once a press: when it goes down, or when it's let go if it went down before we looked.
            if value == 1 || !self.ignored_down {
                let after = round_to(after, 1);
                (self.say)(json!({"t": "ignored", "after": after}));
                (self.log)(&format!("hearth-buttons: power button press ignored {} s after waking up (the press that woke it)", json::float(after)));
            }
            self.ignored_down = value == 1;
            return;
        }
        match value {
            0 if self.ignored_down => { self.ignored_down = false; self.power_down = None; }   // the end of a press that was ignored
            1 => { self.power_down = Some(now); self.long_sent = false; }
            0 => if self.power_down.take().is_some() && !self.long_sent { (self.say)(json!({"t": "power", "press": "short"})); },
            _ => {}
        }
    }
    fn tick(&mut self, now: f64) {
        self.woke_up(now);
        if !self.long_sent && self.power_down.is_some_and(|t| now - t >= HOLD) { self.long_sent = true; (self.say)(json!({"t": "power", "press": "long"})); }
    }
}

/// Which of Mantel's own helpers a process is.
fn helper_of(cmdline: &[u8]) -> Option<&'static str> {
    let a: Vec<String> = cmdline.split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
    let base = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
    let is = |p: &str| HELPERS.into_iter().find(|h| base(p) == *h);
    let first = a.first()?;
    if let Some(h) = is(first) { return Some(h); }
    if !base(first).starts_with("python") { return None; }
    a[1..].iter().find(|x| !x.starts_with('-')).and_then(|s| is(s))
}
/// Ends this person's helpers that an earlier Mantel left running: the ones whose starter is gone (handed to init or systemd).
fn end_left_behind() {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: only asks who we are.
    let (uid, me, keeper) = unsafe { (libc::getuid(), libc::getpid(), libc::getppid()) };
    let mut ended = Vec::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_string_lossy().parse::<i32>().ok().filter(|p| *p != me && *p != keeper) else { continue };
        if !std::fs::metadata(e.path()).is_ok_and(|m| m.uid() == uid) { continue; }
        let Some(name) = std::fs::read(e.path().join("cmdline")).ok().and_then(|c| helper_of(&c)) else { continue };
        let Some(parent) = files::read(e.path().join("stat")).and_then(|s| s.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse::<i32>().ok()) else { continue };
        if parent != 1 && files::read(format!("/proc/{parent}/comm")).as_deref() != Some("systemd") { continue; }
        // SAFETY: only sends a signal.
        if unsafe { libc::kill(pid, libc::SIGTERM) } == 0 { ended.push(format!("{name} ({pid})")); }
    }
    if !ended.is_empty() { eprintln!("hearth-buttons: ended helpers an earlier Mantel left running: {}", ended.join(", ")); }
}

/// Power or volume keys, and not a controller.
fn wanted(keys: &[u16]) -> bool { WATCH.iter().any(|k| keys.contains(k)) && !keys.iter().any(|k| (0x130..0x140).contains(k)) }

/// One of the devices Hearth's rule lets you read (a few keys: no full keyboard, no controller)? Only those are a problem when
/// they can't be opened. True when it can't be told.
fn meant_to_be_readable(p: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(m) = std::fs::metadata(p) else { return true };
    let Some(t) = files::read(format!("/run/udev/data/c{}:{}", libc::major(m.rdev()), libc::minor(m.rdev()))) else { return true };
    let is = |k: &str| t.lines().any(|l| l.strip_prefix("E:").and_then(|l| l.split_once('=')) == Some((k, "1")));
    is("ID_INPUT_KEY") && !is("ID_INPUT_KEYBOARD") && !is("ID_INPUT_JOYSTICK")
}

#[derive(Default)]
struct Watched { devs: BTreeMap<PathBuf, (Device, bool)>, problems: BTreeMap<PathBuf, &'static str>, skipped: HashMap<PathBuf, (u64, u64, i64, i64)>, said: Option<Value> }
impl Watched {
    fn look(&mut self) {
        use std::os::unix::fs::MetadataExt;
        // As python3-evdev lists them: only the ones this person may read and write. (The rest are never listed as problems.)
        let mut paths = list();
        paths.sort();
        self.skipped.retain(|p, _| paths.contains(p));
        for p in &paths {
            if self.devs.contains_key(p) { continue; }
            let node = std::fs::metadata(p).ok().map(|m| (m.ino(), m.rdev(), m.ctime(), m.ctime_nsec()));
            if node.is_some() && self.skipped.get(p) == node.as_ref() { continue; }
            match Device::open(p) {
                Ok(d) => {
                    self.problems.remove(p);
                    let k = d.codes(EV_KEY);
                    if wanted(&k) { self.devs.insert(p.clone(), (d, k.contains(&POWER))); } else if let Some(n) = node { self.skipped.insert(p.clone(), n); }
                }
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && meant_to_be_readable(p) => { self.problems.insert(p.clone(), "no permission"); }
                Err(_) => {}
            }
        }
        self.devs.retain(|p, _| p.exists());
        let mut names: Vec<&str> = self.devs.values().map(|d| d.0.name.as_str()).collect();
        names.sort();
        let problems: Vec<String> = self.problems.iter().map(|(p, w)| format!("{}: {w}", p.display())).collect();
        let v = json!({"t": "devices", "list": names, "problems": problems, "power": self.devs.values().any(|d| d.1)});
        if self.said.as_ref() != Some(&v) { out!("{}", json::dumps(&v)); self.said = Some(v); }
    }
}

/// `hearth-buttons sleep WHO`: sleep, noted in the journal, unless the PC has only just woken up.
fn sleep(who: &str) -> i32 {
    if let Some(s) = since_resume().filter(|s| (0.0..WAKE_GRACE).contains(s)) {
        journal(&format!("{who}: sleep ignored, the device woke up {} s ago (the press that woke it)", json::float(round_to(s, 1))));
        return 3;
    }
    journal(&format!("{who} → sleep"));
    let e = run::exec(&["systemctl", "suspend"], &[], false);
    journal(&format!("{who}: systemctl suspend failed: {}", crate::common::os_error(&e)));
    1
}

pub fn run(a: &[String]) -> i32 {
    if a.first().is_some_and(|a| a == "sleep") {
        let who = a[1..].join(" ");
        return sleep(if who.is_empty() { "someone" } else { &who });
    }
    // SAFETY: only asks who started us.
    let started_by = || unsafe { libc::getppid() };
    let parent = started_by();
    end_left_behind();
    let mut say = |v: Value| out!("{}", json::dumps(&v));
    let mut b = Buttons::new(&mut say, &sleep_offset, &since_resume, &journal);
    let mut w = Watched::default();
    let mut last_look: Option<f64> = None;
    loop {
        if started_by() != parent { return 0; }   // what started it is gone
        let now = monotonic();
        if last_look.map_or(true, |t| now - t > 5.0) { w.look(); last_look = Some(now); }
        let fds: Vec<i32> = w.devs.values().map(|d| d.0.as_raw_fd()).collect();
        // Ten times a second only while the power button is held; else asleep until a key or the next look.
        let pause = if b.power_down.is_some() { 0.1 } else { (5.0 - (monotonic() - last_look.unwrap_or(now))).max(0.1) };
        let ready = wait(&fds, Some(pause));
        w.devs.retain(|_, (d, _)| {
            if !ready.contains(&d.as_raw_fd()) { return true; }
            match d.read() {
                Ok(evs) => { for e in evs.iter().filter(|e| e.kind == EV_KEY && WATCH.contains(&e.code)) { b.key(e.code, e.value, monotonic()); } true }
                Err(e) => matches!(e.raw_os_error(), Some(libc::EAGAIN | libc::EINTR)),
            }
        });
        b.tick(monotonic());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// Presses (code, value, at; code 0: a look), with when it had slept and the hook's answer: what was said.
    fn play(steps: &[(u16, i32, f64)], slept_by: f64, resumed: Option<f64>) -> Vec<Value> {
        let (said, now) = (RefCell::new(Vec::new()), Cell::new(0.0));
        let mut say = |v| said.borrow_mut().push(v);
        let off = || if now.get() >= slept_by { 60.0 } else { 0.0 };
        let res = || resumed;
        let mut b = Buttons::new(&mut say, &off, &res, &|_| {});
        for (c, v, t) in steps { now.set(*t); if *c == 0 { b.tick(*t); } else { b.key(*c, *v, *t); } }
        drop(b);
        said.into_inner()
    }
    #[test]
    fn presses() {
        assert_eq!(play(&[(POWER, 1, 1.0), (POWER, 0, 1.2)], 1e9, None), [json!({"t": "power", "press": "short"})]);
        assert_eq!(play(&[(POWER, 1, 1.0), (0, 0, 2.0), (0, 0, 2.1), (POWER, 0, 2.2)], 1e9, None), [json!({"t": "power", "press": "long"})]);
        assert_eq!(play(&[(VOLUME_UP, 1, 1.0), (VOLUME_UP, 2, 1.05), (VOLUME_UP, 2, 1.13), (VOLUME_DOWN, 1, 2.0), (MUTE, 1, 3.0)], 1e9, None),
                   [json!({"t": "vol", "d": 1}), json!({"t": "vol", "d": 1}), json!({"t": "vol", "d": -1}), json!({"t": "mute"})]);
    }
    #[test]
    fn the_press_that_wakes_it_is_ignored() {
        let ignored = [json!({"t": "ignored", "after": 0.0})];
        assert_eq!(play(&[(0, 0, 1.0), (POWER, 1, 5.0), (POWER, 0, 5.1)], 5.0, None), ignored);
        assert_eq!(play(&[(POWER, 1, 5.0), (POWER, 0, 8.0)], 5.0, None), ignored, "let go after the grace: still that press");
        assert_eq!(play(&[(POWER, 0, 5.0)], 1e9, Some(0.4)), [json!({"t": "ignored", "after": 0.4})]);
        assert_eq!(play(&[(POWER, 1, 5.0), (POWER, 0, 5.1), (POWER, 1, 9.0), (POWER, 0, 9.1)], 5.0, None).last(), Some(&json!({"t": "power", "press": "short"})));
    }
    #[test]
    fn helpers_are_known_by_their_command() {
        assert_eq!(helper_of(b"/usr/bin/python3\0-B\0/x/hearth-buttons\0"), Some("hearth-buttons"));
        assert_eq!(helper_of(b"/x/shell/hearth-buttons\0"), Some("hearth-buttons"));
        assert_eq!(helper_of(b"/x/hearth-labwc-im\0"), Some("hearth-labwc-im"));
        assert_eq!(helper_of(b"grep\0hearth-buttons\0"), None);
        assert_eq!(helper_of(b"python3\0"), None);
    }
}
