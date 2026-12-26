//! hearth-pad: the whole desktop with a controller (the Python file's own description says every control and message).
//! Mantel's (no argument), --standalone and Game Mode's mouse (--game). KDE's, GNOME's and COSMIC's ways are retired and stay
//! in the Python one, which doesn't hand over for them.
//!
//! Nothing may stay pressed: the virtual mouse and keyboard and every held controller are open files of this program, so the
//! kernel lets go of them the moment it ends, however it ends; the keeper (switch.rs) then starts the Python one.

pub mod devices;
pub mod logic;
mod owners;
pub mod sock;

use crate::common::{evdev::wait, files, json::dumps, monotonic, value::repr};
use devices::*;
use logic::*;
use owners::Owners;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::os::fd::AsRawFd;
use std::path::PathBuf;

fn emit(v: &Value) { crate::out!("{}", dumps(v)); }

/// A line in ~/.local/share/nimbus/pad.log (kept across sessions, in bug reports): what the helper sees and does.
fn note(text: &str) {
    use std::io::Write;
    let log = files::data_dir().join("pad.log");
    let _ = std::fs::create_dir_all(files::data_dir());
    if std::fs::metadata(&log).is_ok_and(|m| m.len() > 200_000) { let _ = std::fs::rename(&log, log.with_file_name("pad.log.old")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
        let _ = writeln!(f, "{} {text}", crate::common::now_text());
    }
}

/// Settings › Controller's pointer speed, where no shell sends it (--standalone): read again when the file changes.
struct SpeedWatch { file: PathBuf, next: f64, seen: Option<(i64, i64, u64)> }
impl SpeedWatch {
    fn poll(&mut self, now: f64) -> Option<f64> {
        use std::os::unix::fs::MetadataExt;
        if now < self.next { return None; }
        self.next = now + 2.0;
        let m = std::fs::metadata(&self.file).ok().map(|m| (m.mtime(), m.mtime_nsec(), m.len()));
        if m == self.seen { return None; }
        self.seen = m;
        let v: Value = serde_json::from_slice(&std::fs::read(&self.file).ok()?).ok()?;
        v["pointerSpeed"].as_f64().map(|s| s.clamp(0.2, 3.0))
    }
}

/// A short rumble on every controller that can (the on-screen keyboard's key presses). Told to stop too: some pads
/// (Handheld Daemon's virtual one) rumble on past the length they were given.
fn rumble(pads: &mut [Controller], strength: f64, ms: i64, now: f64) {
    let (s, ms) = (strength.clamp(0.0, 1.0), ms.clamp(5, 200));
    for c in pads {
        if !c.dev.codes(0).contains(&crate::common::evdev::EV_FF) { continue; }
        if let Some(old) = c.effect.take() { let _ = c.dev.forget(old); }
        let Ok(id) = c.dev.rumble((0x7fff as f64 * s * 0.5) as u16, (0xffff as f64 * s) as u16, ms as u16) else { continue };
        c.effect = Some(id);
        let _ = c.dev.play(id, true);
        c.rumble_off = Some((now + (ms + 40) as f64 / 1000.0, id));
    }
}

pub fn run(args: &[String]) -> i32 {
    #[cfg(feature = "test-hooks")]
    if std::env::var_os("HEARTH_PAD_REPLAY").is_some() { return replay(); }
    let has = |a: &str| args.iter().any(|x| x == a);
    if ["--plasma", "--osk", "--gnome", "--cosmic"].iter().any(|a| has(a)) {
        eprintln!("hearth-pad: {} is only in the Python hearth-pad", args.join(" "));
        return 2;
    }
    let (game, standalone) = (has("--game"), has("--standalone"));
    let sim_dir = std::env::var_os("HEARTH_PAD_SIM").filter(|d| !d.is_empty()).map(PathBuf::from);
    let mut sim = None;
    let out: Box<dyn Out> = if let Some(d) = &sim_dir {
        let _ = std::fs::create_dir_all(d);
        sim = Some(SimIn::new(d));
        note(&format!("started (simulated controller in {})", d.display()));
        Box::new(SimOut { log: d.join("out.log") })
    } else {
        match Uinput::new() {
            Ok(u) => { note(&format!("started; input devices: {}", describe())); Box::new(u) }
            Err(e) => {
                let e = plain_error(&e);
                note(&format!("no access to /dev/uinput: {e}"));
                emit(&json!({"t": "error", "text": format!("Controller support needs access to /dev/uinput ({e}).")}));
                return 3;
            }
        }
    };
    let owners = (!game).then(|| Owners::new(&files::shell_dir().join("controller-apps.json"), None));
    let mut pad = Pad::new(out, game, owners);
    let mut sock = None;
    if !game && !standalone {
        match sock::OwnerLink::new(&owners::runtime_hearth().join("pad.sock")) {
            Ok(s) => sock = Some(s),
            Err(e) => note(&format!("controller apps socket: {e} (the list and .desktop files still work)")),
        }
    }
    if !game && sim.is_none() { owners::write_game_front("", ""); }   // no game in front until Mantel says what is
    if let Some(o) = pad.owners.as_mut() {
        let (listed, desktop) = o.counts(monotonic());
        note(&format!("controller apps: {listed} listed, {desktop} by .desktop files"));
    }
    if game { note("Game Mode controller mouse"); }
    if standalone { note("standalone: nobody draws the menus, the controller is a mouse and keyboard"); }
    let mut speed = standalone.then(|| SpeedWatch { file: files::data_dir().join("desktop.json"), next: 0.0, seen: None });

    let mut pads = Controllers::default();
    let mut pressed: HashSet<&'static str> = HashSet::new();
    let (mut last, mut next_scan, mut scanned) = (monotonic(), 0.0, false);
    let (mut events, mut stats_since) = (0u64, monotonic());
    let mut next_check = 0.0;
    emit(&json!({"t": "ready"}));
    let stdin = 0;
    // SAFETY: a flag on our own input.
    if !standalone { unsafe { let f = libc::fcntl(stdin, libc::F_GETFL); libc::fcntl(stdin, libc::F_SETFL, f | libc::O_NONBLOCK); } }
    let mut inbuf: Vec<u8> = Vec::new();
    loop {
        let now = monotonic();
        if now >= next_scan && sim.is_none() {
            let (changed, came) = pads.look();
            if changed {
                let names: Vec<String> = pads.all.iter().map(|c| format!("{} {}", c.dev.path.display(), repr(&c.dev.name))).collect();
                note(&format!("controllers: {}", if names.is_empty() { "none".into() } else { names.join(", ") }));
            }
            // Rooms: only one that comes on while Hearth runs, not the ones there at the start.
            if came && scanned { emit(&json!({"t": "padon"})); }
            scanned = true;
            next_scan = now + if pads.all.is_empty() { 1.0 } else { 3.0 };
        }
        if let Some(s) = sim.as_mut() { events += s.poll(); }
        if let Some(v) = speed.as_mut().and_then(|s| s.poll(now)).filter(|v| (v - pad.speed).abs() > 1e-6) {
            pad.speed = v;
            note(&format!("pointer speed {v:.1}x (Settings > Controller)"));
        }
        // Held from everything else only while a Hearth menu or the lock screen has it; never while the app does.
        let want = pad.wants_grab();
        for c in pads.all.iter_mut().filter(|c| c.grabbed != want) {
            let _ = c.dev.grab(want);   // someone else holds it: not tried again
            c.grabbed = want;
        }
        for c in &mut pads.all {
            if let Some((_, id)) = c.rumble_off.filter(|r| now >= r.0) { let _ = c.dev.play(id, false); c.rumble_off = None; }
        }
        // 125 times a second only while something is held or a stick is off centre; else asleep until something comes.
        let moving = !pressed.is_empty() || sim.is_some() || pads.all.iter().any(Controller::away_from_rest);
        let due = [Some(next_scan), pad.next_due(), speed.as_ref().map(|s| s.next)].into_iter().flatten()
            .chain(pads.all.iter().filter_map(|c| c.rumble_off.map(|r| r.0))).fold(f64::MAX, f64::min);
        let pause = if moving { 0.008 } else { (due - monotonic()).clamp(0.001, 3.0) };
        let mut fds: Vec<i32> = pads.all.iter().map(|c| c.dev.as_raw_fd()).collect();
        if let Some(s) = &sock { fds.extend(s.fds()); }
        if !standalone { fds.push(stdin); }
        let ready = wait(&fds, Some(pause));

        if let Some(s) = sock.as_mut() { for fd in ready.iter().filter(|fd| s.fds().contains(fd)).copied().collect::<Vec<_>>() { s.read(fd, &mut pad); } }
        if !standalone && ready.contains(&stdin) {
            let mut b = [0u8; 4096];
            // SAFETY: reads at most the buffer's size into it.
            let n = unsafe { libc::read(stdin, b.as_mut_ptr() as *mut libc::c_void, b.len()) };
            if n == 0 { return 0; }   // the shell went away
            if n > 0 { inbuf.extend_from_slice(&b[..n as usize]); }
            else if !matches!(std::io::Error::last_os_error().raw_os_error(), Some(libc::EAGAIN | libc::EINTR)) { return 0; }
            while let Some(i) = inbuf.iter().position(|c| *c == b'\n') {
                let line: Vec<u8> = inbuf.drain(..=i).collect();
                if let Ok(m) = serde_json::from_slice::<Value>(&line) { pad.command(&m); }
            }
        }
        pads.all.retain_mut(|c| {
            if !ready.contains(&c.dev.as_raw_fd()) { return true; }
            match c.dev.read() {
                Ok(evs) => { events += evs.len() as u64; for e in &evs { c.handle(e); } true }
                Err(e) => matches!(e.raw_os_error(), Some(libc::EAGAIN | libc::EINTR)),   // else unplugged: what it held is let go
            }
        });
        let now = monotonic();
        if moving && now >= next_check {
            next_check = now + 0.5;
            for c in pads.all.iter_mut().filter(|c| c.away_from_rest() && !ready.contains(&c.dev.as_raw_fd())) { c.let_go_of_what_isnt_held(); }
        }
        if let Some((s, ms)) = pad.rumble.take() { rumble(&mut pads.all, s, ms, now); }
        let (state, taps) = button_state(pads.all.iter_mut().map(Controller::pressed).chain(sim.iter_mut().map(|s| &mut s.pressed)));
        for b in BUTTONS {
            if state.contains(b) != pressed.contains(b) { pad.button(b, state.contains(b), now); }
            else if taps.contains(b) && !state.contains(b) { pad.button(b, true, now); pad.button(b, false, now); }
        }
        pressed = state;
        let mut axes = [0.0f64; 4];
        for a in pads.all.iter().map(|c| &c.axes).chain(sim.iter().map(|s| &s.axes)) { for (to, v) in axes.iter_mut().zip(a) { *to += v; } }
        pad.axes(axes.map(|v: f64| v.clamp(-1.0, 1.0)));
        pad.tick(now, (now - last).min(0.05));
        last = now;
        if now - stats_since >= 30.0 {
            // Why "the mouse doesn't move" shows in the logs.
            if events > 0 {
                note(&format!("last 30 s: {events} controller events, pointer moved {} px, {} clicks{}{}{}{}{}", pad.moved, pad.clicks,
                    if pad.fs_pause { ", paused (a fullscreen window)" } else { "" }, if pad.user_off { ", turned off" } else { "" },
                    if pad.owned() { format!(", {} has the controller", repr(&pad.owner)) } else { String::new() },
                    if pad.keys_ctx { format!(", keys ({})", if pad.keys_why.is_empty() { "a menu" } else { &pad.keys_why }) } else { String::new() },
                    match pad.mode { Mode::Desk => "", Mode::Radial => ", radial mode", Mode::Osk => ", osk mode" }));
            }
            (events, pad.moved, pad.clicks, stats_since) = (0, 0, 0, now);
        }
        if pad.done { return 0; }
    }
}

/// test_pad.py (CI's own build only): the same steps the Python Pad was given, a line each; what came out, a line each.
#[cfg(feature = "test-hooks")]
fn replay() -> i32 {
    use std::cell::RefCell;
    use std::rc::Rc;
    struct Rec(Rc<RefCell<Vec<Value>>>);
    impl Out for Rec {
        fn move_by(&mut self, dx: i32, dy: i32) { self.0.borrow_mut().push(json!(["move", dx, dy])); }
        fn wheel(&mut self, v: i32, h: i32) { self.0.borrow_mut().push(json!(["wheel", v, h])); }
        fn press(&mut self, k: &'static str, d: bool) { self.0.borrow_mut().push(json!(["press", k, d])); }
        fn send(&mut self, v: Value) { self.0.borrow_mut().push(json!(["send", v])); }
    }
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut pad = Pad::new(Box::new(Rec(log.clone())), false, None);
    for l in std::io::stdin().lines().map_while(Result::ok) {
        let Ok(m) = serde_json::from_str::<Value>(&l) else { continue };
        let f = |v: &Value| v.as_f64().unwrap_or(0.0);
        if let Some(n) = m.get("new") {
            let dirs = n["dirs"].as_array().map(|d| d.iter().filter_map(Value::as_str).map(PathBuf::from).collect());
            let owners = n["list"].as_str().map(|p| Owners::new(&PathBuf::from(p), dirs));
            pad = Pad::new(Box::new(Rec(log.clone())), n["game"] == true, owners);
        } else if let Some(b) = m.get("button") {
            if let Some(name) = BUTTONS.iter().find(|x| b[0] == **x) { pad.button(*name, b[1] == true, f(&b[2])); }
        } else if let Some(a) = m.get("axes") { pad.axes([f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3])]); }
        else if let Some(t) = m.get("tick") { pad.tick(f(&t[0]), f(&t[1])); }
        else if let Some(c) = m.get("command") { pad.command(c); }
        if let Some((s, ms)) = pad.rumble.take() { log.borrow_mut().push(json!(["rumble", s, ms])); }
        crate::out!("{}", dumps(&json!({"out": log.borrow_mut().drain(..).collect::<Vec<_>>(), "grab": pad.wants_grab(), "done": pad.done, "owner": pad.owner})));
    }
    0
}
